//! Application-owned assembly shared by production main and composition tests.
use std::path::Path;
use std::{
    future::Future,
    io::Write,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use sc_error::Error;
use sc_runtime::{DaemonBuilder, NeedRoutes, Ready};
use std::error::Error as _;
use tokio_util::sync::CancellationToken;
use utoipa_axum::router::OpenApiRouter;

pub use crate::auth::ApproverConfig;

#[derive(Clone, Copy)]
struct RuntimeClock;

impl api_types::contract::Clock for RuntimeClock {
    fn now_seconds(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs())
    }
}

/// A startup failure with its stable code, cause, and recovery kept separate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupError {
    /// Stable machine-readable code.
    pub code: &'static str,
    /// Human-readable cause.
    pub cause: String,
    /// Action that can resolve the failure.
    pub recovery: String,
    secondary: Option<String>,
}

impl StartupError {
    fn new(code: &'static str, cause: impl std::fmt::Display, recovery: &str) -> Self {
        Self {
            code,
            cause: cause.to_string(),
            recovery: recovery.to_owned(),
            secondary: None,
        }
    }

    fn add_secondary(&mut self, error: impl std::fmt::Display) {
        let error = error.to_string();
        match &mut self.secondary {
            Some(existing) => {
                existing.push_str("; ");
                existing.push_str(&error);
            }
            None => self.secondary = Some(error),
        }
    }
}

impl std::fmt::Display for StartupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            api_types::agent_line(self.code, &self.cause, &self.recovery)
        )?;
        if let Some(secondary) = &self.secondary {
            write!(f, "; {secondary}")?;
        }
        Ok(())
    }
}

impl std::error::Error for StartupError {}

sc_error::error_codes! {
    classes { INVALID_INPUT = "The request or input is invalid; correct it before retrying." }
    enum DaemonConfigError;
    CONTRACTS(detail) wire "DAEMON.CONTRACTS"
        => INVALID_INPUT, Error, "{detail}", "check the approver password hash";
}

fn startup_message(error: &Error) -> String {
    let mut message = error.message().into_owned();
    let keys: &[_] = match error.code().wire() {
        "RUNTIME.INSTANCE_FAILED" => &["operation", "path"],
        "TRANSPORT.INVALID_ENDPOINT" => &["source"],
        _ => return message,
    };
    for (key, field) in error.fields().details {
        if keys.contains(&key)
            && let sc_error::Field::Text(text) = field
            && !text.is_empty()
        {
            message.push(' ');
            message.push_str(&text);
        }
    }
    message
}

fn runtime_error(error: &Error) -> StartupError {
    let mut cause = startup_message(error);
    let mut recovery = error.fields().hints.join(" ");
    let mut source = error.source();
    let mut local_recovery = false;
    while let Some(current) = source {
        if let Some(store) = current.downcast_ref::<service::StoreOpenError>() {
            cause.push_str(&format!(": {}: {}", store.code, store.cause));
            recovery = store.recovery.into();
        } else if let Some(shared) = current.downcast_ref::<Error>() {
            cause.push_str(&format!(
                ": {}: {}",
                shared.code().wire(),
                startup_message(shared)
            ));
            let hints = shared.fields().hints;
            if !local_recovery && !hints.is_empty() {
                recovery = hints.join(" ");
            }
            local_recovery |= matches!(shared.code().wire(), "DAEMON.CONTRACTS" | "CRON.STARTUP");
        } else {
            let detail = current.to_string();
            if !cause.contains(&detail) {
                cause.push_str(&format!(": {detail}"));
            }
        }
        source = current.source();
    }
    StartupError::new(error.code().wire(), cause, &recovery)
}

/// Runs the application until its runtime shuts down.
///
/// # Errors
/// Returns the structured runtime failure.
pub async fn run(
    config: &crate::AppConfig,
    transport_name: &sc_transport::AppName,
    observability: &crate::observability::Observability,
    shutdown: CancellationToken,
    on_bound: impl FnOnce(sc_transport::Endpoint) + Send + 'static,
) -> Result<(), StartupError> {
    let path =
        crate::database_path(config, transport_name).map_err(|error| runtime_error(&error))?;
    let approver_config = config
        .approver_name
        .clone()
        .zip(config.approver_password_hash.clone())
        .map(|(name, password_hash)| ApproverConfig {
            name,
            password_hash,
        });
    #[cfg(feature = "cron")]
    let cron_config = config.cron.clone();
    #[cfg(feature = "cron")]
    let cron_logger = observability.logger();
    #[cfg(feature = "cron")]
    let cron_cancel = shutdown.child_token();
    #[cfg(feature = "cron")]
    let (worker_tx, worker_rx) = tokio::sync::oneshot::channel::<(
        CancellationToken,
        tokio::task::JoinHandle<Option<String>>,
    )>();
    #[cfg(feature = "cron")]
    let mut cron_failure = None;
    let builder = wire(
        sc_runtime::Daemon::builder(transport_name, &config.daemon)
            .logger(observability.logger())
            .shutdown_on(shutdown)
            .stores(move || async move {
                let stores = crate::open_stores(path).await?;
                #[cfg(feature = "cron")]
                let cron = crate::cron::open(&cron_config, stores.sqlite_database(), cron_logger)?;
                let state = RuntimeStores::new_with_contracts(
                    stores,
                    Arc::new(RuntimeClock),
                    approver_config,
                    #[cfg(feature = "cron")]
                    Some(cron.clone()),
                )?;
                #[cfg(feature = "cron")]
                {
                    let cancel = cron_cancel;
                    let worker_cancel = cancel.clone();
                    let worker = tokio::spawn(async move { cron.run(worker_cancel).await });
                    let join = tokio::spawn(join_cron_after_cancel(cancel.clone(), worker));
                    let _ = worker_tx.send((cancel, join));
                }
                Ok(state)
            }),
    );
    #[cfg(feature = "cron")]
    {
        let result = builder
            .run_with_cleanup_and_bound(on_bound, || async {
                if let Ok((cancel, worker)) = worker_rx.await {
                    cancel.cancel();
                    cron_failure = match worker.await {
                        Ok(failure) => failure,
                        Err(error) => Some(format!("cron join task failed: {error}")),
                    };
                }
            })
            .await;
        finish_cron(result.map_err(|error| runtime_error(&error)), cron_failure)
    }
    #[cfg(not(feature = "cron"))]
    {
        builder
            .run_with_cleanup_and_bound(on_bound, || async {})
            .await
            .map_err(|error| runtime_error(&error))
    }
}

#[cfg(feature = "cron")]
async fn join_cron_after_cancel(
    cancel: CancellationToken,
    worker: tokio::task::JoinHandle<Result<(), sc_error::Error>>,
) -> Option<String> {
    cancel.cancelled().await;
    // Match sc-runtime: 30 seconds of drain plus its 1-second backstop.
    const WORKER_JOIN_BOUND: std::time::Duration = std::time::Duration::from_secs(31);
    let mut worker = tokio_util::task::AbortOnDropHandle::new(worker);
    match tokio::time::timeout(WORKER_JOIN_BOUND, &mut worker).await {
        Ok(Ok(Ok(()))) => None,
        Ok(Ok(Err(error))) => Some(error.to_string()),
        Ok(Err(error)) => Some(format!("cron worker failed: {error}")),
        Err(_) => {
            worker.abort();
            let _ = worker.await;
            Some(format!(
                "cron worker did not stop within {WORKER_JOIN_BOUND:?}"
            ))
        }
    }
}

#[cfg(feature = "cron")]
fn finish_cron(
    primary: Result<(), StartupError>,
    worker: Option<String>,
) -> Result<(), StartupError> {
    let Some(cause) = worker else { return primary };
    let worker = StartupError::new(
        "CRON.WORKER_FAILED",
        cause,
        "inspect the cron worker failure and restart the daemon",
    );
    Err(match primary {
        Ok(()) => worker,
        Err(mut primary) => {
            primary.add_secondary(worker);
            primary
        }
    })
}

/// Loads the project configuration and resolves the optional web UI directory.
///
/// # Errors
/// Returns an agent-formatted startup error.
pub async fn start(
    endpoint_flag: Option<String>,
    shutdown: CancellationToken,
    on_bound: impl FnOnce(sc_transport::Endpoint) + Send + 'static,
) -> Result<(), StartupError> {
    let mut config = load_config(Path::new("config"), std::env::vars_os().collect())?;
    config.daemon.endpoint_flag = endpoint_flag;
    let _packaged_ui = resolve_ui_dir(&mut config, Path::new("config"))?;
    let transport_name =
        sc_transport::AppName::new(crate::APP_NAME).map_err(|error| runtime_error(&error))?;
    let log_root = config.logging.log_root.clone().map_or_else(
        || crate::instance_root(&config, &transport_name).map_err(|error| runtime_error(&error)),
        Ok,
    )?;
    let logging_error = |error| {
        StartupError::new(
            "DAEMON.OBSERVABILITY",
            error,
            "fix logging configuration or sink paths and retry",
        )
    };
    let observability =
        crate::observability::Observability::init(crate::APP_NAME, &config.logging, log_root)
            .map_err(logging_error)?;
    let result = async {
        let _attachment = observability.attach_store_logs().map_err(logging_error)?;
        run(&config, &transport_name, &observability, shutdown, on_bound).await
    }
    .await;
    finish_startup(result, observability.shutdown())
}

fn finish_startup(
    result: Result<(), StartupError>,
    shutdown: Result<(), crate::observability::ObservabilityError>,
) -> Result<(), StartupError> {
    let shutdown = shutdown.map_err(|error| {
        StartupError::new(
            "DAEMON.OBSERVABILITY_SHUTDOWN",
            error,
            "inspect sink health and retry shutdown",
        )
    });
    match (result, shutdown) {
        (Err(mut primary), Err(secondary)) => {
            primary.add_secondary(secondary);
            Err(primary)
        }
        (Err(primary), Ok(())) => Err(primary),
        (Ok(()), shutdown) => shutdown,
    }
}

fn load_config(
    config_dir: &Path,
    environment: Vec<(std::ffi::OsString, std::ffi::OsString)>,
) -> Result<crate::AppConfig, StartupError> {
    let app = sc_config::AppName::new(crate::APP_NAME).map_err(|error| runtime_error(&error))?;
    let approver_name = environment
        .iter()
        .find(|(key, _)| key == "TRUS_APPROVER_NAME")
        .map(|(_, value)| value.to_string_lossy().into_owned());
    let approver_password_hash = environment
        .iter()
        .find(|(key, _)| key == "TRUS_APPROVER_PASSWORD_HASH")
        .map(|(_, value)| value.to_string_lossy().into_owned());
    let default_file = config_dir.join("default.json");
    let layers = sc_config::Layers::new();
    let layers = if default_file
        .symlink_metadata()
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
    {
        let mut defaults: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(PACKAGED_DEFAULT)
                .map_err(|error| StartupError::new("CFG.PARSE", error, "reinstall trus-daemon"))?;
        defaults.remove("ui_dir");
        layers.push(sc_config::ValueSource::new(
            sc_config::Source::default("packaged"),
            defaults.into(),
        ))
    } else {
        layers.push(sc_config::FileSource::new(default_file))
    };
    let mut config: crate::AppConfig = layers
        .push(sc_config::FileSource::new(config_dir.join("local.json")).optional())
        .push(sc_config::EnvSource::new(app.env_prefix(), environment))
        .load()
        .map_err(|error| runtime_error(&error))?;
    if let Some(name) = approver_name {
        config.approver_name = Some(name);
    }
    if let Some(password_hash) = approver_password_hash {
        config.approver_password_hash = Some(password_hash);
    }
    Ok(config)
}

const PACKAGED_DEFAULT: &str = include_str!("../config/packaged-default.json");

struct PackagedUi(std::path::PathBuf);

impl PackagedUi {
    fn extract() -> std::io::Result<Self> {
        let path = std::env::temp_dir()
            .canonicalize()?
            .join(format!("trus-ui-{:032x}", rand::random::<u128>()));
        let mut directory = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut directory, 0o700);
        directory.create(&path)?;
        let ui = Self(path);
        include_dir::include_dir!("$CARGO_MANIFEST_DIR/release-ui").extract(&ui.0)?;
        Ok(ui)
    }
}

impl Drop for PackagedUi {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn resolve_ui_dir(
    config: &mut crate::AppConfig,
    config_dir: &Path,
) -> Result<Option<PackagedUi>, StartupError> {
    let Some(path) = config.daemon.ui_dir.as_mut() else {
        let ui = PackagedUi::extract().map_err(|error| {
            StartupError::new(
                "DAEMON.UI_EXTRACT",
                error,
                "check the temporary directory and restart",
            )
        })?;
        config.daemon.ui_dir = Some(ui.0.clone());
        return Ok(Some(ui));
    };
    let env_key = format!(
        "{}UI_DIR",
        sc_config::AppName::new(crate::APP_NAME)
            .expect("generated app name is valid")
            .env_prefix()
    );
    resolve_ui_path(
        path,
        config_dir,
        std::env::var_os(env_key).is_some(),
        std::env::current_dir,
    )?;
    if !path.join("index.html").is_file() {
        return Err(StartupError::new(
            "RUNTIME.UI_DIR_INVALID",
            path.display(),
            "set ui_dir to a directory containing index.html",
        ));
    }
    Ok(None)
}

fn resolve_ui_path(
    path: &mut std::path::PathBuf,
    config_file_parent: &Path,
    from_env: bool,
    current_dir: impl FnOnce() -> std::io::Result<std::path::PathBuf>,
) -> Result<(), StartupError> {
    if path.is_absolute() {
        return Ok(());
    }
    if from_env {
        return Err(StartupError::new(
            "RUNTIME.UI_DIR_RELATIVE",
            "ui_dir from environment is relative",
            "set an absolute ui_dir path",
        ));
    }
    let root = current_dir().map_err(|error| {
        StartupError::new(
            "RUNTIME.CURRENT_DIR_FAILED",
            error,
            "run from the project directory that contains config/default.json",
        )
    })?;
    *path = root.join(config_file_parent).join(&*path);
    Ok(())
}

/// Adds the application's HTTP routes and optional MCP service to the runtime.
pub fn wire<F, Fut>(
    builder: DaemonBuilder<NeedRoutes, RuntimeStores, F>,
) -> DaemonBuilder<Ready, RuntimeStores, F, fn(RuntimeStores) -> OpenApiRouter>
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = Result<RuntimeStores, Error>> + Send + 'static,
{
    let routes = RuntimeStores::routes as fn(RuntimeStores) -> OpenApiRouter;
    #[cfg(feature = "mcp")]
    {
        let builder = builder.routes(routes);
        builder.mcp(crate::mcp::runtime_service)
    }
    #[cfg(not(feature = "mcp"))]
    {
        builder.routes(routes)
    }
}

/// The stores and registered presentations shared by the running application.
#[derive(Clone)]
pub struct RuntimeStores {
    stores: service::Stores,
    http: OpenApiRouter,
    #[cfg(feature = "mcp")]
    pub(crate) tools: rmcp::handler::server::router::tool::ToolRouter<crate::Server>,
}

impl RuntimeStores {
    /// Registers the operations once against the opened application stores.
    ///
    /// # Errors
    /// Returns the startup error if the operation names collide.
    pub fn new(
        stores: service::Stores,
        #[cfg(feature = "cron")] cron: Option<crate::cron::Scheduler>,
    ) -> Result<Self, Error> {
        Self::new_with_contracts(
            stores,
            Arc::new(RuntimeClock),
            None,
            #[cfg(feature = "cron")]
            cron,
        )
    }

    /// Wires the contract application and web sessions around the opened stores.
    pub fn new_with_contracts(
        stores: service::Stores,
        clock: Arc<dyn api_types::contract::Clock>,
        approver: Option<ApproverConfig>,
        #[cfg(feature = "cron")] cron: Option<crate::cron::Scheduler>,
    ) -> Result<Self, Error> {
        let built = crate::ops::build(
            #[cfg(feature = "cron")]
            cron,
        )?;
        let application = service::Contracts::new(stores.contract_store(), clock.clone());
        let web = crate::auth::WebSessions::new(approver, clock)
            .map_err(|error| contracts(error.message))?;
        let http = built
            .http
            .merge(crate::routes::contract_routes(application.clone(), web))
            .merge(crate::routes::history_routes(application));
        Ok(Self {
            stores,
            http,
            #[cfg(feature = "mcp")]
            tools: built.tools,
        })
    }

    fn routes(self) -> OpenApiRouter {
        crate::routes::router(self.stores, self.http)
    }
}

fn readiness_line(endpoint: &sc_transport::Endpoint) -> String {
    match endpoint {
        sc_transport::Endpoint::Tcp(addr) => format!("listening on http://{addr}"),
        other => format!("listening on {other}"),
    }
}

/// Prints readiness after the runtime has bound its listener.
pub fn report_bound(endpoint: sc_transport::Endpoint) {
    let _ = writeln!(std::io::stdout(), "{}", readiness_line(&endpoint));
    let _ = std::io::stdout().flush();
}

#[cfg(test)]
mod readiness_tests {
    use super::readiness_line;
    use sc_transport::Endpoint;

    #[test]
    fn reports_bound_tcp_address_and_unix_socket() {
        let address = "127.0.0.1:1234".parse().unwrap();
        assert_eq!(
            readiness_line(&Endpoint::Tcp(address)),
            "listening on http://127.0.0.1:1234"
        );
        assert_eq!(
            readiness_line(&Endpoint::Uds("daemon.sock".into())),
            "listening on uds:daemon.sock"
        );
    }
}

#[cfg(test)]
mod startup_tests {
    use super::resolve_ui_path;

    #[test]
    fn structured_runtime_and_transport_errors_keep_exact_library_recovery() {
        let source = crate::map_store_open(service::StoreOpenError {
            code: "STORE.OPEN",
            cause: "permission denied".into(),
            recovery: "repair the database path",
        });
        let error = sc_runtime::codes::stores_failed().with_source(source);
        let diagnostic = super::runtime_error(&error);
        assert_eq!(diagnostic.code, "RUNTIME.STORES_FAILED");
        assert!(diagnostic.cause.ends_with("STORE.OPEN: permission denied"));
        assert_eq!(diagnostic.cause.matches("permission denied").count(), 1);
        assert_eq!(diagnostic.recovery, "repair the database path");

        let error = "invalid-endpoint"
            .parse::<sc_transport::Endpoint>()
            .expect_err("endpoint rejected");
        assert_eq!(
            super::runtime_error(&error).to_string(),
            "TRANSPORT.INVALID_ENDPOINT Invalid endpoint: endpoint must start with uds: or tcp: invalid-endpoint — Use uds:<path> or tcp:<socket-addr>."
        );
    }

    #[test]
    fn startup_details_are_limited_to_known_context_and_do_not_repeat() {
        let error = sc_runtime::codes::instance_failed()
            .with_field("operation", "create instance root")
            .with_field("path", "/fixture/state")
            .with_field("secret", "omit me")
            .with_source(std::io::Error::other("permission denied"));
        assert_eq!(
            super::runtime_error(&error).cause,
            "the instance root could not be prepared create instance root /fixture/state: permission denied"
        );
        let cause = serde_json::from_str::<String>("42").unwrap_err();
        let diagnostic = cause.to_string();
        let config = sc_config::codes::deserialize(format!("{cause}; files: config/local.json"))
            .with_source(cause);
        assert_eq!(
            super::runtime_error(&config)
                .cause
                .matches(&diagnostic)
                .count(),
            1
        );
    }

    #[tokio::test]
    async fn invalid_approver_configuration_keeps_its_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let stores = crate::open_stores(dir.path().join("trus.db"))
            .await
            .unwrap();
        let error = super::RuntimeStores::new_with_contracts(
            stores,
            std::sync::Arc::new(super::RuntimeClock),
            Some(super::ApproverConfig {
                name: "fixture".into(),
                password_hash: "bad".into(),
            }),
            #[cfg(feature = "cron")]
            None,
        )
        .err()
        .expect("reject malformed approver hash");
        let startup = super::runtime_error(&sc_runtime::codes::stores_failed().with_source(error));
        assert_eq!(startup.code, "RUNTIME.STORES_FAILED");
        assert!(
            startup
                .cause
                .contains("DAEMON.CONTRACTS: approval sessions are unavailable")
        );
        assert_eq!(startup.recovery, "check the approver password hash");
    }

    #[cfg(feature = "cron")]
    #[tokio::test]
    async fn invalid_cron_configuration_keeps_its_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let stores = crate::open_stores(dir.path().join("trus.db"))
            .await
            .unwrap();
        let logger = std::sync::Arc::new(
            sc_command::observability::NoopCanonicalLog::named_or_default(crate::APP_NAME),
        );
        let error = crate::cron::open(
            &serde_json::json!({"max_schedule_rows": "bad"}),
            stores.sqlite_database(),
            logger,
        )
        .err()
        .expect("reject malformed cron configuration");
        let startup = super::runtime_error(&sc_runtime::codes::stores_failed().with_source(error));
        assert_eq!(startup.code, "RUNTIME.STORES_FAILED");
        assert!(
            startup
                .cause
                .contains("CRON.STARTUP: opening the cron scheduler failed")
        );
        assert!(startup.cause.contains("invalid type"));
        assert_eq!(
            startup.recovery,
            "check the cron configuration and SQLite database, then restart the daemon"
        );
    }

    #[test]
    fn empty_transport_subjects_keep_library_diagnostics() {
        let cases = [
            (
                sc_transport::AppName::new("").unwrap_err(),
                "APP.INVALID_NAME : name is empty; use 1..=64 bytes of ASCII letters, digits, '-' or '_' — Use 1 to 64 bytes of ASCII letters, digits, '-', and '_'.",
            ),
            (
                "".parse::<sc_transport::Endpoint>().unwrap_err(),
                "TRANSPORT.INVALID_ENDPOINT Invalid endpoint: endpoint text is empty — Use uds:<path> or tcp:<socket-addr>.",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(super::runtime_error(&error).to_string(), expected);
        }
    }

    #[test]
    fn startup_error_preserves_cron_and_observability_failures() {
        let mut primary = super::StartupError::new("RUNTIME.LOCK_HELD", "lock held", "retry");
        primary.secondary = Some("CRON.WORKER_FAILED worker failure — inspect cron".into());
        let shutdown = crate::observability::ObservabilityError("sink failure".into());
        let error = super::finish_startup(Err(primary), Err(shutdown)).expect_err("startup failed");
        assert_eq!(error.code, "RUNTIME.LOCK_HELD");
        assert_eq!(error.cause, "lock held");
        assert_eq!(error.recovery, "retry");
        let secondary = error
            .secondary
            .as_deref()
            .expect("secondary failures retained");
        assert!(
            secondary.contains("CRON.WORKER_FAILED worker failure"),
            "{secondary}"
        );
        assert!(
            secondary.contains("DAEMON.OBSERVABILITY_SHUTDOWN sink failure"),
            "{secondary}"
        );
    }

    #[test]
    fn observability_shutdown_failure_remains_visible_with_or_without_primary() {
        let shutdown = || crate::observability::ObservabilityError("sink failure".into());
        let primary = super::StartupError::new("RUNTIME.LOCK_HELD", "lock held", "retry");
        let combined = super::finish_startup(Err(primary), Err(shutdown())).unwrap_err();
        assert_eq!(combined.code, "RUNTIME.LOCK_HELD");
        assert!(
            combined
                .secondary
                .unwrap()
                .contains("DAEMON.OBSERVABILITY_SHUTDOWN")
        );
        let primary_only = super::StartupError::new("RUNTIME.BIND_FAILED", "occupied", "retry");
        assert_eq!(
            super::finish_startup(Err(primary_only.clone()), Ok(())),
            Err(primary_only)
        );
        let only = super::finish_startup(Ok(()), Err(shutdown())).unwrap_err();
        assert_eq!(only.code, "DAEMON.OBSERVABILITY_SHUTDOWN");
        assert_eq!(only.cause, "sink failure");
        assert_eq!(only.recovery, "inspect sink health and retry shutdown");
        assert_eq!(super::finish_startup(Ok(()), Ok(())), Ok(()));
    }

    #[cfg(feature = "cron")]
    #[tokio::test]
    async fn shutdown_after_bound_cancels_and_joins_cron_before_run_returns() {
        struct SqliteLog;
        impl sc_runtime_db_sqlite::SqliteObservability for SqliteLog {
            fn emit(
                &self,
                _: sc_runtime_db_sqlite::SqliteObservabilityEvent,
            ) -> Result<(), sc_error::Error> {
                Ok(())
            }
        }

        let database = sc_runtime_db_sqlite::SharedDb::open_in_memory_with_observability(
            std::sync::Arc::new(SqliteLog),
        )
        .expect("application database");
        let cron = crate::cron::open(
            &serde_json::Value::Null,
            database,
            std::sync::Arc::new(
                sc_command::observability::NoopCanonicalLog::named_or_default(crate::APP_NAME),
            ),
        )
        .expect("cron scheduler");
        let shutdown = tokio_util::sync::CancellationToken::new();
        let cancel = shutdown.child_token();
        let worker_cancel = cancel.clone();
        let worker = tokio::spawn(async move {
            let result = cron.run(worker_cancel.clone()).await;
            assert!(worker_cancel.is_cancelled(), "cron exits on cancellation");
            result
        });
        let join = tokio::spawn(super::join_cron_after_cancel(cancel.clone(), worker));
        let root = tempfile::tempdir().unwrap();
        let app = sc_transport::AppName::new(crate::APP_NAME).unwrap();
        let mut config = sc_runtime::DaemonConfig::default();
        config.endpoint_flag = Some("tcp:127.0.0.1:0".into());
        config.transport.instance_root = Some(root.path().to_owned());
        let (bound, ready) = tokio::sync::oneshot::channel();
        let run = sc_runtime::Daemon::builder(&app, &config)
            .stores(|| async { Ok(()) })
            .routes(|()| utoipa_axum::router::OpenApiRouter::new())
            .shutdown_on(shutdown.clone())
            .run_with_cleanup_and_bound(
                move |_| bound.send(()).expect("bound receipt"),
                || async {
                    assert!(cancel.is_cancelled(), "cron cancelled before cleanup");
                    assert_eq!(join.await.expect("cron joined before run returns"), None);
                },
            );
        tokio::time::timeout(crate::hang_guard::HANG_GUARD, async {
            let cancellation = async {
                ready.await.expect("real daemon bound");
                shutdown.cancel();
            };
            let (result, ()) = tokio::join!(run, cancellation);
            result.expect("runtime shutdown and cron cleanup");
        })
        .await
        .expect("daemon and cron stop");
    }

    #[cfg(feature = "cron")]
    #[tokio::test(start_paused = true)]
    async fn cron_join_deadline_runs_during_daemon_drain() {
        use std::future::Future;
        use std::task::Poll;

        let shutdown = tokio_util::sync::CancellationToken::new();
        let cancel = shutdown.child_token();
        let (entered, started) = tokio::sync::oneshot::channel();
        let (lifetime, mut dropped) = tokio::sync::oneshot::channel::<()>();
        let worker = tokio::spawn(async move {
            let _lifetime = lifetime;
            entered.send(()).expect("worker started");
            std::future::pending::<Result<(), sc_error::Error>>().await
        });
        started.await.expect("controlled worker start");
        let join = super::join_cron_after_cancel(cancel, worker);
        tokio::pin!(join);
        shutdown.cancel();
        std::future::poll_fn(|cx| {
            assert!(join.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
        tokio::time::advance(std::time::Duration::from_secs(31)).await;
        let failure = join.await.expect("non-cooperative worker is reported");
        assert_eq!(failure, "cron worker did not stop within 31s");
        assert!(matches!(
            dropped.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Closed)
        ));
    }

    #[test]
    fn ui_dir_relative_resolves_against_config_file() {
        let mut ui = std::path::PathBuf::from("../ui/dist");
        resolve_ui_path(
            &mut ui,
            std::path::Path::new("/app/config"),
            false,
            std::env::current_dir,
        )
        .expect("resolve");
        assert_eq!(ui, std::path::Path::new("/app/config/../ui/dist"));
    }

    #[test]
    fn ui_dir_relative_from_env_is_refused() {
        let mut ui = std::path::PathBuf::from("ui/dist");
        let error = resolve_ui_path(
            &mut ui,
            std::path::Path::new("/app/config"),
            true,
            std::env::current_dir,
        )
        .expect_err("relative environment path refused");
        assert_eq!(error.code, "RUNTIME.UI_DIR_RELATIVE");
        assert!(error.to_string().starts_with("RUNTIME.UI_DIR_RELATIVE "));
        assert_eq!(ui, std::path::Path::new("ui/dist"));
    }

    #[test]
    fn ui_dir_current_directory_failure_has_its_own_code() {
        let mut ui = std::path::PathBuf::from("ui/dist");
        let error = resolve_ui_path(&mut ui, std::path::Path::new("config"), false, || {
            Err(std::io::Error::other("current directory unavailable"))
        })
        .expect_err("current directory unavailable");
        assert_eq!(error.code, "RUNTIME.CURRENT_DIR_FAILED");
        assert!(error.to_string().starts_with("RUNTIME.CURRENT_DIR_FAILED "));
        assert_eq!(ui, std::path::Path::new("ui/dist"));
    }

    #[test]
    fn absolute_ui_dir_does_not_need_current_directory() {
        let root = tempfile::tempdir().expect("temporary directory");
        let mut ui = root.path().join("dist");
        let expected = ui.clone();
        resolve_ui_path(&mut ui, std::path::Path::new("config"), true, || {
            panic!("absolute path must not query current directory")
        })
        .expect("absolute path accepted");
        assert_eq!(ui, expected);
    }

    #[test]
    fn configuration_layers_preserve_defaults_local_file_and_explicit_environment() {
        let root = tempfile::tempdir().expect("config directory");
        let mut config: serde_json::Value =
            serde_json::from_str(include_str!("../../../config/default.json")).expect("config");
        config["endpoint"] = serde_json::json!("tcp:127.0.0.1:41001");
        std::fs::write(root.path().join("default.json"), config.to_string()).expect("defaults");
        assert_eq!(
            super::load_config(root.path(), Vec::new())
                .unwrap()
                .daemon
                .transport
                .endpoint
                .as_deref(),
            Some("tcp:127.0.0.1:41001")
        );
        std::fs::write(
            root.path().join("local.json"),
            r#"{"endpoint":"tcp:127.0.0.1:41002"}"#,
        )
        .expect("local config");
        assert_eq!(
            super::load_config(root.path(), Vec::new())
                .unwrap()
                .daemon
                .transport
                .endpoint
                .as_deref(),
            Some("tcp:127.0.0.1:41002")
        );
        let prefix = sc_config::AppName::new(crate::APP_NAME)
            .unwrap()
            .env_prefix();
        let config = super::load_config(
            root.path(),
            vec![(
                format!("{prefix}ENDPOINT").into(),
                "tcp:127.0.0.1:41003".into(),
            )],
        )
        .unwrap();
        assert_eq!(
            config.daemon.transport.endpoint.as_deref(),
            Some("tcp:127.0.0.1:41003")
        );
        let config = super::load_config(
            root.path(),
            vec![
                ("TRUS_APPROVER_NAME".into(), "fixture-approver".into()),
                (
                    "TRUS_APPROVER_PASSWORD_HASH".into(),
                    "$argon2id$fixture".into(),
                ),
            ],
        )
        .unwrap();
        assert_eq!(config.approver_name.as_deref(), Some("fixture-approver"));
        assert_eq!(
            config.approver_password_hash.as_deref(),
            Some("$argon2id$fixture")
        );
    }

    #[cfg(feature = "cron")]
    #[tokio::test(start_paused = true)]
    async fn unresponsive_cron_worker_is_aborted_and_reported() {
        let cancel = tokio_util::sync::CancellationToken::new();
        let (entered, started) = tokio::sync::oneshot::channel();
        let (lifetime, mut dropped) = tokio::sync::oneshot::channel::<()>();
        let worker = tokio::spawn(async move {
            let _lifetime = lifetime;
            entered.send(()).expect("worker started");
            std::future::pending::<Result<(), sc_error::Error>>().await
        });
        started.await.expect("controlled worker start");
        cancel.cancel();
        let failure = super::join_cron_after_cancel(cancel, worker).await;
        let error = super::finish_cron(Ok(()), failure).expect_err("worker deadline reported");
        assert_eq!(error.code, "CRON.WORKER_FAILED");
        assert!(
            error
                .to_string()
                .starts_with("CRON.WORKER_FAILED cron worker did not stop within 31s")
        );
        assert!(
            matches!(
                dropped.try_recv(),
                Err(tokio::sync::oneshot::error::TryRecvError::Closed)
            ),
            "worker resources are released before cleanup returns"
        );
    }

    #[cfg(feature = "cron")]
    #[test]
    fn cron_failure_appends_to_existing_secondary_failure() {
        let mut primary = super::StartupError::new("RUNTIME.BIND_FAILED", "occupied", "retry");
        primary.secondary = Some("earlier failure".into());
        let error = super::finish_cron(Err(primary), Some("worker failed".into()))
            .expect_err("primary remains a failure");
        assert_eq!(error.code, "RUNTIME.BIND_FAILED");
        assert_eq!(
            error.secondary.as_deref(),
            Some(
                "earlier failure; CRON.WORKER_FAILED worker failed — inspect the cron worker failure and restart the daemon"
            )
        );
    }

    #[cfg(feature = "cron")]
    #[test]
    fn cron_failure_preserves_the_primary_and_has_recovery() {
        let primary =
            super::StartupError::new("RUNTIME.BIND_FAILED", "occupied", "choose another endpoint");
        let worker = "CRON.WORKER_FAILED worker failed — inspect the cron worker failure and restart the daemon";
        let combined =
            super::finish_cron(Err(primary.clone()), Some("worker failed".into())).unwrap_err();
        assert_eq!(combined.code, primary.code);
        assert_eq!(combined.cause, primary.cause);
        assert_eq!(combined.recovery, primary.recovery);
        assert_eq!(combined.to_string(), format!("{primary}; {worker}"));
        let worker_error = super::finish_cron(Ok(()), Some("worker failed".into())).unwrap_err();
        assert_eq!(worker_error.code, "CRON.WORKER_FAILED");
        assert_eq!(worker_error.to_string(), worker);
        assert_eq!(super::finish_cron(Err(primary.clone()), None), Err(primary));
        assert_eq!(super::finish_cron(Ok(()), None), Ok(()));
    }
}
