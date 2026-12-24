//! Store configuration, membership, and the type-release storage contract.

use std::path::PathBuf;

mod membership;

pub use membership::{EngineMembership, Membership, MembershipError};

/// Name of the database schema documentation folder.
pub const STORE_NAME: &str = "widgets";

/// How to open one engine's database.
///
/// The target keeps a SQLite filesystem path distinct from a Postgres URL and
/// a MySQL URL. A path cannot be passed to Postgres or MySQL without choosing
/// that engine's constructor, and a database URL cannot be passed to SQLite
/// without [`OpenConfig::sqlite`].
///
/// * [`StoreTarget::SqlitePath`] is a filesystem path (for example `trus.db`).
///   This template does not parse a `sqlite:` URL.
/// * [`StoreTarget::PostgresUrl`] is a `postgres://` or `postgresql://` URL.
/// * [`StoreTarget::MysqlUrl`] is a `mysql://` URL.
///
/// Pool size, TLS, and other engine options belong in that URL's query until
/// a second field is justified.
///
/// The struct is [`non_exhaustive`]. Crates other than this one construct it
/// with [`OpenConfig::sqlite`], [`OpenConfig::postgres`], or [`OpenConfig::mysql`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct OpenConfig {
    /// Connection target. The variant is the engine shape.
    pub target: StoreTarget,
}

/// Filesystem path or database URL for one engine.
///
/// SQLite, Postgres, and MySQL do not share one string shape.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StoreTarget {
    /// Filesystem path. Not a database URL.
    SqlitePath(PathBuf),
    /// `postgres://` or `postgresql://` database URL.
    PostgresUrl(String),
    /// `mysql://` database URL.
    MysqlUrl(String),
}

impl std::fmt::Debug for StoreTarget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SqlitePath(path) => formatter.debug_tuple("SqlitePath").field(path).finish(),
            Self::PostgresUrl(url) => formatter
                .debug_tuple("PostgresUrl")
                .field(&redact_url_credentials(url))
                .finish(),
            Self::MysqlUrl(url) => formatter
                .debug_tuple("MysqlUrl")
                .field(&redact_url_credentials(url))
                .finish(),
        }
    }
}

impl OpenConfig {
    /// SQLite config for a filesystem `path`.
    #[must_use]
    pub fn sqlite(path: impl Into<PathBuf>) -> Self {
        Self {
            target: StoreTarget::SqlitePath(path.into()),
        }
    }

    /// Postgres config for a database `url`.
    ///
    /// The store rejects a value that is not `postgres://` or `postgresql://`
    /// when it opens.
    #[must_use]
    pub fn postgres(url: impl Into<String>) -> Self {
        Self {
            target: StoreTarget::PostgresUrl(url.into()),
        }
    }

    /// MySQL config for a database `url`.
    ///
    /// The store rejects a value that is not `mysql://` when it opens.
    #[must_use]
    pub fn mysql(url: impl Into<String>) -> Self {
        Self {
            target: StoreTarget::MysqlUrl(url.into()),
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
/// use schema::{StoreCode, StoreError};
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

impl From<sc_storage::StorageError> for StoreError {
    fn from(error: sc_storage::StorageError) -> Self {
        map_storage_error(error)
    }
}

fn map_storage_error(error: sc_storage::StorageError) -> StoreError {
    use sc_storage::StorageErrorKind as Kind;

    let code = match error.kind() {
        Kind::Constraint => StoreCode::Conflict,
        Kind::Conflict if error.retryable() => StoreCode::Unavailable,
        Kind::Conflict => StoreCode::Conflict,
        Kind::Timeout | Kind::Closed | Kind::Unavailable => StoreCode::Unavailable,
        _ => StoreCode::Query,
    };
    StoreError::new(code, error.to_string())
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

#[cfg(test)]
mod target_debug_tests {
    use super::{OpenConfig, StoreTarget};

    #[test]
    fn target_debug_and_diagnostic_text_redact_passwords_but_keep_raw_config() {
        let password = "target-password-canary";
        let url = format!("postgres://operator:{password}@db.example/contracts");
        let config = OpenConfig::postgres(url.clone());

        let debug = format!("{config:?}");
        let diagnostic = format!("{:?}", config.target);
        assert!(!debug.contains(password), "{debug}");
        assert!(!diagnostic.contains(password), "{diagnostic}");
        assert!(debug.contains("operator:***@"), "{debug}");
        assert!(diagnostic.contains("operator:***@"), "{diagnostic}");
        assert!(matches!(&config.target, StoreTarget::PostgresUrl(raw) if raw == &url));
    }
}

/// Type-release contract.
pub mod contract;

/// Test doubles for the type-release contract.
#[cfg(feature = "test-support")]
pub mod contract_test_support;
