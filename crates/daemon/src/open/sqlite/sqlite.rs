/// Application configuration for the SQLite layout.
#[derive(Debug, Deserialize)]
pub struct AppConfig {
    /// SQLite file. A relative path is joined to the instance root.
    pub database: PathBuf,
    /// Plain logging values. Defaults: console and file on; logs under `<instance>/logs/`.
    #[serde(default)]
    pub logging: crate::observability::LoggingConfig,
    /// Endpoint fields passed through to the daemon builder.
    #[serde(flatten)]
    pub daemon: DaemonConfig,
    /// Reserved cron configuration for the scheduler integration.
    #[serde(default)]
    pub cron: serde_json::Value,
    /// Optional web approver identity from operator configuration.
    pub approver_name: Option<String>,
    /// Argon2id PHC password hash from operator configuration.
    pub approver_password_hash: Option<String>,
}

/// Resolves the SQLite path. A relative path joins the instance root.
///
/// # Errors
///
/// Returns the transport error when the instance root cannot be resolved.
pub fn database_path(config: &AppConfig, app: &AppName) -> Result<PathBuf, TransportError> {
    if config.database.is_absolute() {
        return Ok(config.database.clone());
    }
    Ok(instance_root(config, app)?.join(&config.database))
}

/// Opens the SQLite store.
///
/// # Errors
///
/// Returns the daemon stores error when the file cannot be opened.
pub async fn open_stores(path: PathBuf) -> Result<service::Stores, sc_runtime::RuntimeError> {
    service::Stores::open(path).await.map_err(map_store_open)
}
