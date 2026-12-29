//! SQLite contract store backed by the application's shared database.

use sc_error::Error as StorageError;
use sc_runtime_db_sqlite::{
    SharedDb, SharedReadPoolConfig, SqliteObservability, SqliteObservabilityEvent,
};
use schema::StoreTarget;
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};
#[cfg(test)]
use std::path::PathBuf;
use std::sync::Arc;

#[doc(inline)]
pub use schema::{OpenConfig, StoreCode, StoreError};

#[derive(Debug, Clone)]
pub struct Store {
    db: SharedDb,
    #[cfg(test)]
    path: PathBuf,
}

struct LogSqlite;
impl SqliteObservability for LogSqlite {
    fn emit(&self, event: SqliteObservabilityEvent) -> Result<(), StorageError> {
        tracing::warn!(action = event.action, outcome = event.outcome.as_str(), message = %event.message, code = ?event.error_code, "sqlite storage event");
        Ok(())
    }
}

/// Opens the application SQLite database and applies its migrations.
pub async fn open(config: &OpenConfig) -> Result<Store, StoreError> {
    Store::connect(config).await
}
/// Checks that the contract table is readable.
pub async fn probe(store: &Store) -> Result<(), StoreError> {
    store
        .db
        .read_snapshot_async(std::time::Duration::from_secs(1), |snapshot| {
            snapshot
                .query("SELECT 1 FROM contract_types LIMIT 1", &[])
                .map(|_| ())
        })
        .await
        .map_err(|error| {
            let fields = error.fields();
            tracing::warn!(code = fields.code.wire(), error = %fields.message, recovery = ?fields.hints, adapter_code = ?fields.details.iter().find(|(key, _)| *key == "adapter_code"), cause = ?std::error::Error::source(&error), "sqlite readiness probe failure");
            StoreError::from(error)
        })
}

impl Store {
    /// Shares the application database with the scheduler.
    pub fn database(&self) -> SharedDb {
        self.db.clone()
    }
    async fn connect(config: &OpenConfig) -> Result<Self, StoreError> {
        let StoreTarget::SqlitePath(path) = &config.target else {
            return Err(StoreError::new(
                StoreCode::Connection,
                "sqlite OpenConfig must be a filesystem path, not a database URL",
            ));
        };
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|error| {
                StoreError::new(
                    StoreCode::Connection,
                    format!(
                        "failed to create sqlite parent directory {}: {error}",
                        parent.display()
                    ),
                )
            })?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let mut connection = SqliteConnection::connect_with(&options)
            .await
            .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?;
        // Use SQLx's direct connection path so the store-open future is Send.
        sqlx::migrate!("./migrations")
            .run_direct(None, &mut connection, false)
            .await
            .map_err(|error| StoreError::new(StoreCode::Migration, error.to_string()))?;
        connection
            .close()
            .await
            .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?;

        let database_path = path.clone();
        let db = tokio::task::spawn_blocking(move || {
            SharedDb::new(
                database_path,
                Arc::new(LogSqlite),
                SharedReadPoolConfig::default(),
            )
        })
        .await
        .map_err(|error| StoreError::new(StoreCode::Connection, error.to_string()))?
        .map_err(StoreError::from)?;
        Ok(Self {
            db,
            #[cfg(test)]
            path: path.clone(),
        })
    }
    #[cfg(test)]
    async fn journal_mode(&self) -> Result<String, StoreError> {
        let db = rusqlite::Connection::open(&self.path)
            .map_err(|e| StoreError::new(StoreCode::Query, e.to_string()))?;
        db.query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .map_err(|e| StoreError::new(StoreCode::Query, e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db_url(dir: &std::path::Path) -> String {
        dir.join("trus.db").to_string_lossy().into_owned()
    }

    async fn empty() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = open(&OpenConfig::sqlite(db_url(dir.path())))
            .await
            .expect("open");
        (dir, store)
    }

    #[tokio::test]
    async fn empty_database_migrates_and_uses_wal() {
        let (_dir, store) = empty().await;
        let mode = store.journal_mode().await.expect("journal");
        assert_eq!(mode, "wal");
        let connection = rusqlite::Connection::open(&store.path).expect("probe test database");
        connection
            .execute("DROP TABLE widgets", [])
            .expect("remove the legacy table");
        probe(&store)
            .await
            .expect("read contract table without legacy table");
    }

    #[test]
    fn producer_errors_keep_constraint_and_timeout_classification() {
        for (cause, expected) in [
            (
                sc_storage::codes::constraint("original operation failed"),
                StoreCode::Conflict,
            ),
            (
                sc_storage::codes::timeout("original operation failed"),
                StoreCode::Unavailable,
            ),
            (
                sc_storage::codes::write_conflict("original operation failed"),
                StoreCode::Unavailable,
            ),
        ] {
            assert_eq!(StoreError::from(cause).code, expected);
        }
    }

    #[tokio::test]
    async fn open_failure_preserves_storage_classification() {
        let dir = tempfile::tempdir().expect("temp dir");
        let blocker = dir.path().join("not-a-directory");
        std::fs::write(&blocker, b"x").expect("blocker");
        let path = blocker.join("trus.db");
        let cause = SharedDb::new(&path, Arc::new(LogSqlite), SharedReadPoolConfig::default())
            .expect_err("producer rejects blocked parent");
        assert_eq!(cause.code(), sc_storage::codes::INVALID);
        let err = open(&OpenConfig::sqlite(path.to_string_lossy().into_owned()))
            .await
            .expect_err("open");
        assert_eq!(err.code, StoreCode::Connection);
        assert!(
            err.message
                .contains("failed to create sqlite parent directory")
        );
        assert!(err.to_string().starts_with("Connection:"));
        assert!(!err.code.is_retryable());
    }
}

mod contract;
