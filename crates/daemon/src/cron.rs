//! Application-owned composition for the shared SQLite cron table.

use std::sync::Arc;

use api_types::{
    CronAdd, CronId, CronInvokeError, CronJob, CronList, CronOutput, CronSchedule, CronScheduleId,
};
use sc_cron::{Cron, CronApp, LogLevel, NewSchedule, Schedule};
use sc_error::Error;
use sc_invoke::{Env, Invoker, Invokers, Job, JobKind, codes as invoke};
use sc_runtime_db_sqlite::SharedDb;
use serde::Deserialize;
use serde_json::Value;

const SCHEDULES_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS sc_cron_schedules (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, body TEXT NOT NULL);";

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Config {
    max_schedule_rows: Option<u64>,
    log_level: LogLevel,
    environment: EnvironmentConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_schedule_rows: Some(10),
            log_level: LogLevel::All,
            environment: EnvironmentConfig::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct EnvironmentConfig {
    allow_process: Vec<String>,
}

impl Default for EnvironmentConfig {
    fn default() -> Self {
        Self {
            allow_process: vec!["PATH".to_owned(), "HOME".to_owned()],
        }
    }
}

struct App {
    allowed_environment: Vec<String>,
}

#[async_trait::async_trait]
impl CronApp for App {
    fn env(&self, _schedule: &Schedule) -> Result<Env, Error> {
        self.allowed_environment
            .iter()
            .filter_map(|name| std::env::var_os(name).map(|value| (name, value)))
            .map(|(name, value)| {
                value
                    .into_string()
                    .map(|value| (name.clone(), value))
                    .map_err(|_| {
                        invoke::invalid_spec(format!(
                            "configured environment variable {name} is not Unicode"
                        ))
                    })
            })
            .collect()
    }
}

/// Opens the schedule table on the application's SQLite database and builds the invoker registry.
///
/// # Errors
///
/// Returns the configuration, schema, or invoker registration error.
pub fn open(
    value: &Value,
    database: SharedDb,
    logger: sc_command::observability::SharedCanonicalLog,
) -> Result<Scheduler, Error> {
    let config = if value.is_null() {
        Config::default()
    } else {
        serde_json::from_value::<Config>(value.clone()).map_err(startup_failure)?
    };
    database
        .apply_schema(SCHEDULES_SCHEMA)
        .map_err(startup_failure)?;

    let mut invokers = Invokers::new();
    for invoker in [
        Box::new(sc_invoke::ProcessInvoker) as Box<dyn Invoker>,
        Box::new(sc_invoke::PythonInvoker),
        Box::new(monty_invoke::MontyInvoker::new(
            monty_types::ResourceLimits::default(),
        )),
    ] {
        invokers.register(invoker).map_err(startup_failure)?;
    }
    let mut cron = Cron::new(
        database,
        Arc::new(invokers),
        Arc::new(App {
            allowed_environment: config.environment.allow_process,
        }),
    )
    .with_log(logger, config.log_level);
    if let Some(limit) = config.max_schedule_rows.and_then(std::num::NonZeroU64::new) {
        cron = cron.with_max_schedules(limit);
    }
    Ok(cron)
}

fn startup_failure(error: impl std::error::Error + Send + Sync + 'static) -> Error {
    startup().with_source(error)
}

/// The scheduler on the application's shared SQLite database.
pub type Scheduler = Cron<SharedDb>;

pub(crate) async fn add(cron: Scheduler, request: CronAdd) -> Result<CronScheduleId, Error> {
    let job = request.job;
    let kind = JobKind::new(&job.kind)
        .map_err(|error| api_types::input_error(&error.message()).with_source(error))?;
    let id = cron
        .add(NewSchedule {
            name: request.name,
            cron: request.cron,
            job: Job {
                kind,
                spec: job.spec,
                timeout: job.timeout,
            },
            input: request.input,
        })
        .await
        .map_err(map_error)?;
    Ok(CronScheduleId { id: id.get() })
}

pub(crate) async fn list(cron: Scheduler, _: CronList) -> Result<Vec<CronSchedule>, Error> {
    Ok(cron
        .list()
        .await
        .map_err(map_error)?
        .into_iter()
        .map(schedule)
        .collect())
}

pub(crate) async fn remove(cron: Scheduler, request: CronId) -> Result<(), Error> {
    cron.remove(&request.id.into()).await.map_err(map_error)
}

pub(crate) async fn enable(cron: Scheduler, request: CronId) -> Result<(), Error> {
    cron.set_enabled(&request.id.into(), true)
        .await
        .map_err(map_error)
}

pub(crate) async fn disable(cron: Scheduler, request: CronId) -> Result<(), Error> {
    cron.set_enabled(&request.id.into(), false)
        .await
        .map_err(map_error)
}

pub(crate) async fn trigger(cron: Scheduler, request: CronId) -> Result<CronOutput, Error> {
    cron.trigger(&request.id.into())
        .await
        .map(CronOutput)
        .map_err(map_error)
}

fn schedule(value: Schedule) -> CronSchedule {
    let job = value.job;
    CronSchedule {
        id: value.id.get(),
        name: value.name,
        cron: value.cron.as_str().to_owned(),
        job: CronJob {
            kind: job.kind.into(),
            spec: job.spec,
            timeout: job.timeout,
        },
        input: value.input,
        enabled: value.enabled,
        next_due_at: value.next_due_at.to_string(),
        last_run_at: value.last_run_at.map(|timestamp| timestamp.to_string()),
        last_error: value.last_error.as_ref().and_then(schedule_error),
    }
}

fn schedule_error(error: &Value) -> Option<CronInvokeError> {
    let message = error.get("message")?.as_str()?;
    let kind = if let Some(code) = error.get("code").and_then(Value::as_str) {
        match code {
            "INVOKE.KILLED" => "exited".into(),
            code => code
                .strip_prefix("INVOKE.")
                .unwrap_or(code)
                .to_ascii_lowercase(),
        }
    } else {
        // Older schedules stored the externally tagged InvokeError kind.
        let legacy = error.get("kind")?;
        let (variant, detail) = match legacy.as_str() {
            Some(variant) => (variant, &Value::Null),
            None => legacy
                .as_object()?
                .iter()
                .next()
                .map(|(name, detail)| (name.as_str(), detail))?,
        };
        let kind = match variant {
            "InvalidSpec" => "invalid_spec".into(),
            "UnknownKind" => "unknown_kind".into(),
            "DuplicateKind" => "duplicate_kind".into(),
            "SpawnFailed" => "spawn_failed".into(),
            "BadOutput" => "bad_output".into(),
            "TimedOut" => "timed_out".into(),
            other => other.to_ascii_lowercase(),
        };
        let label = match variant {
            "Exited" => format!("Exited {{ code: {:?} }}", detail["code"].as_i64()),
            "BadOutput" => format!("BadOutput {{ item: {} }}", detail["item"].as_u64()?),
            _ => variant.into(),
        };
        return Some(CronInvokeError {
            kind,
            message: format!("{label}: {message}"),
        });
    };
    let message = match (error["code"].as_str(), error["details"]["code"].as_i64()) {
        (Some("INVOKE.EXITED"), Some(exit)) => exit_message(exit, message),
        (Some(code), None) if message.is_empty() => code.into(),
        _ => message.into(),
    };
    Some(CronInvokeError { kind, message })
}

fn exit_message(exit: i64, message: &str) -> String {
    let reason = if message.is_empty() {
        "no stderr"
    } else {
        message
    };
    format!("INVOKE.EXITED (exit code {exit}): {reason}")
}

sc_error::error_codes! {
    classes {
        INVALID_INPUT = "The request or input is invalid; correct it before retrying.",
        INTERNAL = "An unexpected internal failure, including a panic caught at an adapter boundary.",
    }
    pub(crate) enum CronAdapterError;
    INVALID_JOB(detail) wire "CRON.INVALID_JOB"
        => INVALID_INPUT, Error, "{detail}", "Use a registered job kind and a valid job spec.";
    JOB_FAILED(detail) wire "CRON.JOB_FAILED"
        => INTERNAL, Error, "{detail}", "Inspect the job failure before retrying.";
    STARTUP wire "CRON.STARTUP" => INVALID_INPUT, Error, "opening the cron scheduler failed",
        "check the cron configuration and SQLite database, then restart the daemon";
    STORAGE(detail) wire "CRON.STORAGE"
        => INTERNAL, Error, "{detail}", "Inspect the scheduler database.";
}

fn map_error(error: Error) -> Error {
    match error.code().wire() {
        "CRON.INVALID_CRON" | "CRON.NOT_FOUND" | "CRON.LIMIT_REACHED" => error,
        "INVOKE.INVALID_SPEC" | "INVOKE.UNKNOWN_KIND" => invalid_job(error.message()),
        code if code.starts_with("INVOKE.") => {
            if let Some(sc_invoke::InvokeError::Exited { code, stderr }) =
                sc_invoke::InvokeError::of(&error)
            {
                return job_failed(exit_message(code, stderr))
                    .with_source(invoke::exited(code, stderr));
            }
            let message = error.message();
            job_failed(if message.is_empty() { code } else { &message })
                .with_source(Error::from_code(error.code(), &message))
        }
        _ => storage(error.message()),
    }
}

#[cfg(test)]
mod tests {
    use super::{add, list, open, trigger};
    use api_types::{CronAdd, CronId, CronList};
    use sc_command::observability::{CanonicalLog, SharedCanonicalLog};
    use sc_cron::CronApp;
    use sc_error::Error;
    use sc_invoke::codes as invoke;
    use sc_observability_types::{LogEvent, ServiceName, v2};
    use sc_runtime_db_sqlite::{SharedDb, SqliteObservability, SqliteObservabilityEvent};
    use serde_json::{Value, json};
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;

    struct FailingInvoker(Error);

    #[async_trait::async_trait]
    impl sc_invoke::Invoker for FailingInvoker {
        fn kind(&self) -> sc_invoke::JobKind {
            sc_invoke::JobKind::new("controlled").expect("fixed kind")
        }
        fn validate(&self, _: &Value) -> Result<(), Error> {
            if self.0.is(invoke::INVALID_SPEC) {
                return Err(self.0.clone());
            }
            Ok(())
        }
        async fn invoke(
            &self,
            _: &sc_invoke::Job,
            _: &Value,
            _: &sc_invoke::Env,
            _: tokio_util::sync::CancellationToken,
        ) -> Result<sc_invoke::Output, Error> {
            Err(self.0.clone())
        }
    }

    async fn post_json(
        router: axum::Router,
        name: sc_command::OpName,
        body: Value,
    ) -> (u16, Value) {
        let request =
            axum::http::Request::post(sc_command::op_path(name.as_str()).expect("operation path"))
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string()))
                .expect("request");
        let response = router.oneshot(request).await.expect("response");
        let status = response.status().as_u16();
        let body = axum::body::to_bytes(response.into_body(), 8192)
            .await
            .expect("body");
        (
            status,
            serde_json::from_slice(&body).expect("JSON envelope"),
        )
    }

    #[tokio::test]
    async fn invalid_job_kind_keeps_safe_source_context() {
        let mut request = schedule_body("fixture");
        request.job.kind = "Bad Kind".into();
        let error = add(open_with_config(default_cron_config()), request)
            .await
            .unwrap_err();
        assert_eq!(error.code().wire(), "INPUT.INVALID");
        assert_eq!(
            error.message(),
            "invalid job spec: kind must be 1..=32 lowercase letters, digits or hyphens"
        );
        let doc: Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(doc["cause"][0]["code"], "INVOKE.INVALID_SPEC");
        assert_eq!(doc["cause"][0]["details"], json!({}));
    }

    #[tokio::test]
    async fn http_errors_distinguish_invalid_jobs_from_failed_runs() {
        let check = async {
            use sc_invoke::Invokers;
            let mut failures = Vec::new();
            for failure in [
                invoke::invalid_spec("original failure detail"),
                invoke::unknown_kind("missing"),
                invoke::exited(7, ""),
                invoke::killed("original failure detail"),
                invoke::timed_out("original failure detail"),
                invoke::cancelled("original failure detail"),
                invoke::panicked("original failure detail"),
                invoke::spawn_failed("original failure detail"),
                invoke::bad_output(3, "original failure detail"),
            ] {
                let database = SharedDb::open_in_memory_with_observability(Arc::new(NullSqliteLog))
                    .expect("database");
                database
                    .apply_schema(super::SCHEDULES_SCHEMA)
                    .expect("schedule schema");
                let mut invokers = Invokers::new();
                invokers
                    .register(Box::new(FailingInvoker(failure.clone())))
                    .expect("controlled invoker");
                let cron = sc_cron::Cron::new(
                    database,
                    Arc::new(invokers),
                    Arc::new(super::App {
                        allowed_environment: Vec::new(),
                    }),
                );
                let mut ops = sc_command::Ops::new();
                crate::ops::register_cron(&mut ops, crate::ops::Binding::Live(cron));
                let (router, _) = ops
                    .build()
                    .expect("cron registrations")
                    .http
                    .split_for_parts();
                let validation =
                    failure.is(invoke::INVALID_SPEC) || failure.is(invoke::UNKNOWN_KIND);
                let job_kind = if failure.is(invoke::UNKNOWN_KIND) {
                    "missing"
                } else {
                    "controlled"
                };
                let body = json!({
                    "name": "controlled",
                    "cron": "0 * * * * *",
                    "job": {
                        "kind": job_kind,
                        "spec": null,
                        "timeout": {"secs": 1800, "nanos": 0}
                    },
                    "input": null
                });
                let (add_status, added) =
                    post_json(router.clone(), api_types::CRON_ADD, body).await;
                let (status, envelope) = if validation {
                    (add_status, added)
                } else {
                    assert_eq!(add_status, 200);
                    assert_eq!(added["ok"], true, "{added}");
                    post_json(
                        router,
                        api_types::CRON_TRIGGER,
                        json!({"id": added["data"]["id"]}),
                    )
                    .await
                };
                let expected_status = if validation { 400 } else { 500 };
                let expected_kind = if validation {
                    "INVALID_INPUT"
                } else {
                    "INTERNAL"
                };
                let expected_code = if validation {
                    "CRON.INVALID_JOB"
                } else {
                    "CRON.JOB_FAILED"
                };
                if failure.is(invoke::EXITED) {
                    assert_eq!(envelope["error"]["cause"][0]["code"], "INVOKE.EXITED");
                    assert_eq!(envelope["error"]["cause"][0]["details"]["code"], 7);
                    assert!(
                        envelope["error"]["message"]
                            .as_str()
                            .unwrap()
                            .contains("exit code 7")
                    );
                }
                let expected_message = if failure.is(invoke::EXITED) {
                    "INVOKE.EXITED (exit code 7): no stderr".into()
                } else {
                    failure.message().into_owned()
                };
                if !validation {
                    assert_eq!(envelope["error"]["cause"][0]["code"], failure.code().wire());
                }
                if status != expected_status
                    || envelope["ok"] != false
                    || envelope["error"]["schema"] != "sc-error/1"
                    || envelope["error"]["class"] != expected_kind
                    || envelope["error"]["code"] != expected_code
                    || envelope["error"]["message"] != expected_message
                {
                    failures.push(format!("{failure:?}: expected {expected_kind}/{expected_code}/{expected_message}, got {envelope}"));
                }
            }
            assert!(failures.is_empty(), "{}", failures.join("\n"));
        };
        tokio::time::timeout(crate::hang_guard::HANG_GUARD, check)
            .await
            .expect("failure-only guard: HTTP classification test hung");
    }

    const ENV_TEST_CHILD: &str = "SC_CRON_ENV_TEST_CHILD";

    #[derive(Debug)]
    struct EventLog {
        service: ServiceName,
        events: Mutex<Vec<LogEvent>>,
    }

    impl EventLog {
        fn new() -> Self {
            Self {
                service: ServiceName::new("generated-daemon").expect("valid service name"),
                events: Mutex::new(Vec::new()),
            }
        }

        fn events(&self) -> Vec<LogEvent> {
            self.events
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        }
    }

    impl CanonicalLog for EventLog {
        fn service_name(&self) -> &ServiceName {
            &self.service
        }

        fn emit(&self, event: LogEvent) -> Result<(), v2::EventError> {
            self.events
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(event);
            Ok(())
        }
    }

    struct NullSqliteLog;

    impl SqliteObservability for NullSqliteLog {
        fn emit(&self, _event: SqliteObservabilityEvent) -> Result<(), Error> {
            Ok(())
        }
    }

    async fn run_job(cron: &sc_cron::Cron<SharedDb>, kind: &str, spec: Value) -> Value {
        let added = add(
            cron.clone(),
            serde_json::from_value(json!({
                "name": kind,
                "cron": "0 * * * * *",
                "job": {"kind": kind, "spec": spec, "timeout": {"secs": 1800, "nanos": 0}},
                "input": {"source": "generated-daemon"}
            }))
            .expect("typed job"),
        )
        .await
        .expect("generated cron add");
        let triggered = trigger(cron.clone(), CronId { id: added.id })
            .await
            .expect("generated cron trigger");
        serde_json::to_value(triggered).expect("trigger result")
    }

    fn schedule_body(name: &str) -> CronAdd {
        serde_json::from_value(json!({
            "name": name,
            "cron": "0 * * * * *",
            "job": {
                "kind": "process",
                "spec": {"argv": [python_command(), "-c", "pass"]},
                "timeout": {"secs": 1800, "nanos": 0}
            },
            "input": Value::Null
        }))
        .expect("typed schedule")
    }

    fn open_with_config(config: Value) -> sc_cron::Cron<SharedDb> {
        let logger: SharedCanonicalLog = Arc::new(EventLog::new());
        let database = SharedDb::open_in_memory_with_observability(Arc::new(NullSqliteLog))
            .expect("in-memory application database opens");
        open(&config, database, logger).expect("configured cron opens")
    }

    fn default_cron_config() -> Value {
        let config: Value = serde_json::from_str(include_str!("../../../config/default.json"))
            .expect("generated default config is valid JSON");
        config.get("cron").cloned().unwrap_or(Value::Null)
    }

    #[test]
    fn app_env_filters_process_environment_in_isolated_child() {
        if std::env::var_os(ENV_TEST_CHILD).is_some() {
            let config: super::Config = serde_json::from_value(default_cron_config())
                .expect("generated cron defaults are valid");
            let app = super::App {
                allowed_environment: config.environment.allow_process,
            };
            let schedule: sc_cron::Schedule = serde_json::from_value(json!({
                "id": 1,
                "name": "environment-check",
                "cron": "* * * * * *",
                "job": {
                    "kind": "process",
                    "spec": {"argv": ["unused"]},
                    "timeout": {"secs": 1, "nanos": 0}
                },
                "input": null,
                "enabled": true,
                "next_due_at": "1970-01-01T00:00:00Z",
                "last_run_at": null,
                "last_error": null
            }))
            .expect("fixed schedule is valid");
            let env = app
                .env(&schedule)
                .expect("allowlisted environment is valid");
            assert_eq!(
                env,
                std::collections::BTreeMap::from([
                    ("PATH".to_owned(), "/fixture/path".to_owned()),
                    ("HOME".to_owned(), "/fixture/home".to_owned()),
                ])
            );
            return;
        }

        let output = std::process::Command::new(
            std::env::current_exe().expect("test executable path is available"),
        )
        .arg("--exact")
        .arg("cron::tests::app_env_filters_process_environment_in_isolated_child")
        .env_clear()
        .env("PATH", "/fixture/path")
        .env("HOME", "/fixture/home")
        .env("OUTSIDE_CRON_ALLOWLIST", "must-not-leak")
        .env(ENV_TEST_CHILD, "1")
        .output()
        .expect("isolated environment test child starts");
        assert!(
            output.status.success(),
            "isolated environment assertion failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn python_command() -> &'static str {
        if cfg!(windows) { "python" } else { "python3" }
    }

    #[tokio::test]
    async fn configured_default_caps_ten_rows_and_zero_means_unlimited() {
        let capped = open_with_config(default_cron_config());
        for index in 0..10 {
            add(capped.clone(), schedule_body(&format!("schedule-{index}")))
                .await
                .expect("schedule is below the default limit");
        }
        let error = add(capped.clone(), schedule_body("schedule-10"))
            .await
            .expect_err("the default limit rejects the eleventh row");
        assert_eq!(error.code().wire(), "CRON.LIMIT_REACHED");

        let unlimited = open_with_config(json!({"max_schedule_rows": 0}));
        for index in 0..11 {
            add(
                unlimited.clone(),
                schedule_body(&format!("unlimited-{index}")),
            )
            .await
            .expect("zero disables the row limit");
        }
    }

    #[tokio::test]
    async fn default_generated_cron_runs_process_and_monty_and_logs_without_storing_output() {
        let logger = Arc::new(EventLog::new());
        let shared_logger: SharedCanonicalLog = logger.clone();
        let database = SharedDb::open_in_memory_with_observability(Arc::new(NullSqliteLog))
            .expect("in-memory application database opens");
        let cron =
            open(&default_cron_config(), database, shared_logger).expect("default cron opens");
        let process = run_job(
            &cron,
            "process",
            json!({
                "argv": [
                    python_command(),
                    "-c",
                    "import json; print(json.dumps({'line':'process-one'})); print(json.dumps({'line':'process-two'}))"
                ]
            }),
        )
        .await;
        let monty = run_job(
            &cron,
            "monty",
            json!({"source": "[{'line': 'monty-one'}, {'line': 'monty-two'}]"}),
        )
        .await;

        let events = logger.events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].target.as_str(), "cron.run");
        assert_eq!(events[0].action.as_str(), "invoke");
        assert_eq!(events[0].fields["output"], process);
        assert_eq!(events[1].target.as_str(), "cron.run");
        assert_eq!(events[1].action.as_str(), "invoke");
        assert_eq!(events[1].fields["output"], monty);
        assert_eq!(monty, json!([{"line": "monty-one"}, {"line": "monty-two"}]));

        let schedules =
            serde_json::to_value(list(cron, CronList {}).await.expect("generated cron list"))
                .expect("cron list JSON");
        let rows = schedules.as_array().expect("cron list is an array");
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|row| row["input"] == json!({"source": "generated-daemon"}))
        );
        assert!(rows.iter().all(|row| row.get("output").is_none()));
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stored_exit_without_stderr_names_the_exit_code() {
        let error: Value = serde_json::from_str(&invoke::exited(7, "").to_json()).unwrap();
        let last_error = schedule_error(&error).unwrap();
        assert_eq!(last_error.kind, "exited");
        assert!(last_error.message.contains("exit code 7"));
    }

    #[test]
    fn legacy_schedule_keeps_its_failure_kind_and_message() {
        for (old, kind, message) in [
            (json!("InvalidSpec"), "invalid_spec", "InvalidSpec: failure"),
            (
                json!({"Exited": {"code": null}}),
                "exited",
                "Exited { code: None }: failure",
            ),
            (
                json!({"BadOutput": {"item": 3}}),
                "bad_output",
                "BadOutput { item: 3 }: failure",
            ),
        ] {
            let mirror = schedule_error(&json!({"kind": old, "message": "failure"})).unwrap();
            assert_eq!(mirror.kind, kind);
            assert_eq!(mirror.message, message);
        }
    }

    #[test]
    fn cron_mirror_matches_live_json() {
        for (error, expected_kind) in [
            (invoke::invalid_spec("failure"), "invalid_spec"),
            (invoke::unknown_kind("failure"), "unknown_kind"),
            (invoke::duplicate_kind("failure"), "duplicate_kind"),
            (invoke::spawn_failed("failure"), "spawn_failed"),
            (invoke::exited(7, "failure"), "exited"),
            (invoke::killed("failure"), "exited"),
            (invoke::bad_output(3, "failure"), "bad_output"),
            (invoke::panicked("failure"), "panicked"),
            (invoke::timed_out("failure"), "timed_out"),
            (invoke::cancelled("failure"), "cancelled"),
        ] {
            let mut value: Schedule = serde_json::from_value(json!({
                "id": 1, "name": "wire", "cron": "0 * * * * *",
                "job": {"kind": "process", "spec": {}, "timeout": {"secs": 1, "nanos": 7}},
                "input": null, "enabled": true, "next_due_at": "2026-01-01T00:00:00Z",
                "last_run_at": "2025-12-31T23:59:59Z", "last_error": null
            }))
            .expect("schedule wire");
            value.last_error = Some(serde_json::from_str(&error.to_json()).unwrap());
            let live = serde_json::to_value(&value).expect("live wire");
            let mut expected = live.clone();
            let message = if error.is(invoke::EXITED) {
                "INVOKE.EXITED (exit code 7): failure".into()
            } else {
                error.message().into_owned()
            };
            expected["last_error"] = json!({"kind": expected_kind, "message": message});
            assert_eq!(
                serde_json::to_value(schedule(value)).expect("mirror wire"),
                expected
            );
            let input: CronAdd = serde_json::from_value(json!({
                "name": live["name"], "cron": live["cron"], "job": live["job"], "input": live["input"]
            })).expect("request mirror");
            assert_eq!(
                serde_json::to_value(input.job).expect("job wire"),
                live["job"]
            );
        }
        let output: sc_invoke::Output = vec![json!({"row": 1}), Value::Null];
        let wire = serde_json::to_value(&output).expect("live output");
        let mirror: CronOutput = serde_json::from_value(wire.clone()).expect("output mirror");
        assert_eq!(serde_json::to_value(mirror).expect("mirrored output"), wire);
    }
}
