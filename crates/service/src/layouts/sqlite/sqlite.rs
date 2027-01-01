include!("../common.rs");
include!("../store_map.rs");

use std::path::PathBuf;

/// SQLite stores shared by the daemon's contract and scheduler adapters.
#[derive(Debug, Clone)]
pub struct Stores {
    sqlite: store_sqlite::Store,
}

impl Stores {
    /// Shares the database with the scheduler.
    pub fn sqlite_database(&self) -> sc_runtime_db_sqlite::SharedDb {
        self.sqlite.database()
    }

    /// Clones the contract adapter from this opened database.
    pub fn contract_store(
        &self,
    ) -> impl schema::contract::ContractStore + schema::contract::ContractActivityRead + Clone + use<>
    {
        self.sqlite.clone()
    }

    /// Opens the configured SQLite file.
    /// # Errors
    /// Returns the database open failure.
    pub async fn open(path: PathBuf) -> Result<Self, StoreOpenError> {
        let config = schema::OpenConfig::sqlite(path);
        let sqlite = store_sqlite::open(&config).await.map_err(open_error)?;
        Ok(Self { sqlite })
    }

    async fn check_connectivity(&self) -> Result<(), sc_error::Error> {
        store_sqlite::probe(&self.sqlite).await.map_err(store_query)
    }
}
