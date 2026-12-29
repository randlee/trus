//! Store configuration, membership, and the type-release storage contract.

use std::path::PathBuf;

mod membership;

pub use membership::{EngineMembership, Membership, MembershipError};

/// Name of the database schema documentation folder.
pub const STORE_NAME: &str = "trus";

/// SQLite database configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct OpenConfig {
    /// Filesystem connection target.
    pub target: StoreTarget,
}

/// Filesystem path for the SQLite database.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StoreTarget {
    /// Filesystem path, not a database URL.
    SqlitePath(PathBuf),
}

impl OpenConfig {
    /// SQLite config for a filesystem `path`.
    #[must_use]
    pub fn sqlite(path: impl Into<PathBuf>) -> Self {
        Self {
            target: StoreTarget::SqlitePath(path.into()),
        }
    }
}

/// Which store operation failed.
///
/// The set is closed for this phase and marked [`non_exhaustive`] so a later
/// engine crate can add a variant without breaking matches in this crate's
/// callers. Match with a wildcard outside this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StoreCode {
    /// Opening the database or a pooled connection failed.
    Connection,
    /// Reading or writing rows failed, including a batch or payload over the limit.
    Query,
    /// Applying migrations failed.
    Migration,
    /// The named table is not stored by this engine.
    NotFound,
    /// A constraint rejected the write.
    Conflict,
    /// The pool or engine was temporarily unavailable. This variant is retryable.
    Unavailable,
    /// `membership.toml` failed to parse or broke the engine, table, or column rule.
    Membership,
}

impl StoreCode {
    /// What the caller should do next.
    #[must_use]
    pub fn remediation(self) -> &'static str {
        match self {
            Self::Connection => {
                "check the database path or URL, credentials, permissions, and free disk"
            }
            Self::Query => {
                "fix the table, the payload, or the batch size; do not retry the same request"
            }
            Self::Migration => {
                "repair the migration files; do not retry a failed migration unchanged"
            }
            Self::NotFound => {
                "use a table this engine stores; one-sided tables are named by membership"
            }
            Self::Conflict => {
                "change the row so it meets the table constraints; do not retry the same write"
            }
            Self::Unavailable => {
                "retry after a short wait; the pool or engine was temporarily unavailable"
            }
            Self::Membership => {
                "edit membership.toml: engine keys are sqlite, postgres, or mysql; tables are bare names; columns are table.column"
            }
        }
    }

    /// Whether the same call can succeed later without a change to its inputs.
    #[must_use]
    pub fn is_retryable(self) -> bool {
        matches!(self, Self::Unavailable)
    }
}

/// Failure returned by an engine store.
///
/// The engine maps its driver error into [`StoreCode`] and `message` before
/// it returns. `message` is that driver text, so the caller can act on the
/// code and still read the cause. This type does not wrap the driver value:
/// the schema crate must not name sqlx or rusqlite, so
/// [`Error::source`](std::error::Error::source) is absent.
///
/// # Examples
///
/// ```
/// use trus_schema::{StoreCode, StoreError};
///
/// let err = StoreError::new(StoreCode::Unavailable, "sqlite pool acquire timed out");
/// assert!(err.code.is_retryable());
/// assert!(!err.code.remediation().is_empty());
/// assert!(std::error::Error::source(&err).is_none());
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct StoreError {
    /// Kind of failure.
    pub code: StoreCode,
    /// Engine message, with the driver error already rendered into text.
    pub message: String,
}

impl StoreError {
    /// Builds an error whose driver cause is already rendered into `message`.
    #[must_use]
    pub fn new(code: StoreCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<sc_error::Error> for StoreError {
    fn from(error: sc_error::Error) -> Self {
        use sc_storage::StorageError as Kind;
        let code = match Kind::of(&error) {
            Some(Kind::Constraint { .. }) => StoreCode::Conflict,
            Some(
                Kind::WriteConflict { .. }
                | Kind::Timeout { .. }
                | Kind::Closed { .. }
                | Kind::StoreUnavailable { .. },
            ) => StoreCode::Unavailable,
            _ => StoreCode::Query,
        };
        let fields = error.fields();
        let adapter = fields
            .details
            .iter()
            .find_map(|(key, value)| match (key, value) {
                (&"adapter_code", sc_error::Field::Text(value)) => Some(value.as_str()),
                _ => None,
            })
            .unwrap_or(error.code().wire());
        Self::new(
            code,
            format!("{adapter}: {}. {}", fields.message, fields.hints.join(" ")),
        )
    }
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for StoreError {}

fn valid_identifier(name: &str) -> bool {
    !name.is_empty() && !name.contains('.')
}

/// Replaces URL passwords so a driver message cannot echo credentials.
#[must_use]
pub fn redact_url_credentials(message: &str) -> String {
    let mut rest = message;
    let mut out = String::new();
    while let Some(scheme) = rest.find("://") {
        let split = scheme + 3;
        out.push_str(&rest[..split]);
        rest = &rest[split..];
        let end = rest
            .find(['/', ' ', '\n', '\r', '\t'])
            .unwrap_or(rest.len());
        out.push_str(&redact_authority(&rest[..end]));
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn redact_authority(authority: &str) -> String {
    let Some(at) = authority.rfind('@') else {
        return authority.to_owned();
    };
    let userinfo = &authority[..at];
    let Some(colon) = userinfo.find(':') else {
        return authority.to_owned();
    };
    let mut redacted = String::with_capacity(authority.len());
    redacted.push_str(&userinfo[..colon]);
    redacted.push_str(":***@");
    redacted.push_str(&authority[at + 1..]);
    redacted
}

/// Type-release contract.
pub mod contract;

/// Test doubles for the type-release contract.
#[cfg(feature = "test-support")]
pub mod contract_test_support;
