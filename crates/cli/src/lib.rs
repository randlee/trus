//! Report-only CLI. `daemon start` is the one command that execs the daemon.

mod bundle;
mod export;

use std::ffi::OsStr;
use std::fmt;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[cfg(test)]
use api_types::contract::sha256_hex;
use api_types::contract::{
    AddRequest, CommentRequest, DropRequest, ErrorCode, EvidenceRequest, ExportDocument, Fault,
    FirstReview, Pin, TrusResponse, TypeKey, valid_signer_part, validate_key,
    validate_pin as shared_validate_pin, validate_schema_match, validate_version,
};
use clap::{CommandFactory, Parser, Subcommand};
use sc_command::{Envelope, ErrorDocument};
use sc_transport::{Client, Endpoint, TransportConfig, TransportError};
use serde_json::{Value, json};

sc_error::error_codes! {
    classes {
        UNAVAILABLE = "A required local executable could not be started.",
    }
    enum CliError;
    DAEMON_EXEC_FAILED wire "DAEMON.EXEC_FAILED"
        => UNAVAILABLE, Error, "the daemon binary could not be started",
           "build the sibling daemon binary and run daemon start again";
}

/// Generated application name. cargo-generate fills this from `--name`.
pub const APP_NAME: &str = "trus";

/// Stable code for argv that does not match a command.
pub const CODE_USAGE: &str = "CLI.USAGE";

const CONTRACT_INPUT_INVALID: &str = "INPUT_INVALID";
const CODE_INPUT_INVALID: &str = sc_command::codes::INPUT_INVALID.wire();
const EXPORT_PATH: &str = "/trus/export";

/// Stable code when `daemon start` cannot exec the sibling daemon binary.
pub const CODE_DAEMON_EXEC: &str = DAEMON_EXEC_FAILED.wire();

/// Parsed argv, excluding the program name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Exec the daemon binary. Report-only commands never produce this.
    DaemonStart {
        /// `--json` was present.
        json: bool,
    },
    /// Verify a bundle without contacting the daemon.
    Verify { path: PathBuf, json: bool },
    /// Export a snapshot of the selected catalogue state.
    BundleExport {
        state: String,
        out: PathBuf,
        endpoint: Option<String>,
        json: bool,
    },
    /// A report-only operation.
    Op(Operation),
}

/// An HTTP operation prepared from its typed command-line arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    method: Method,
    path: String,
    body: Value,
    endpoint: Option<String>,
    json: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Get,
    Post,
}

/// Structured parse failure. `--help` carries clap's rendered text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Stable code. Usage failures use [`CODE_USAGE`].
    pub code: &'static str,
    /// What was wrong with the arguments.
    pub cause: String,
    /// How to recover.
    pub recovery: &'static str,
    /// Process status. Help exits 0. Usage exits 2.
    pub exit_code: u8,
    /// Rendered help or version text, when clap asked to display it.
    pub help: Option<String>,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&api_types::agent_line(
            self.code,
            &self.cause,
            self.recovery,
        ))
    }
}

impl ParseError {
    /// The request validation envelope for `--json`. Usage and help remain text.
    #[must_use]
    pub fn input_envelope(&self) -> Option<Envelope<Value>> {
        (self.code == CODE_INPUT_INVALID)
            .then(|| Envelope::failure(ErrorDocument::from(&api_types::input_error(&self.cause))))
    }

    /// Render a type-release input fault, if this is one.
    pub fn contract_report(&self, json: bool) -> Option<String> {
        (self.code == CONTRACT_INPUT_INVALID).then(|| {
            fault_text(
                Fault {
                    code: ErrorCode::InputInvalid,
                    message: self.cause.clone(),
                },
                json,
            )
        })
    }

    fn contract_input(cause: impl Into<String>) -> Self {
        Self {
            code: CONTRACT_INPUT_INVALID,
            ..Self::usage(cause)
        }
    }

    fn usage(cause: impl Into<String>) -> Self {
        Self {
            code: CODE_USAGE,
            cause: cause.into(),
            recovery: "run with --help",
            exit_code: 2,
            help: None,
        }
    }

    fn from_clap(err: clap::Error) -> Self {
        let help = matches!(
            err.kind(),
            clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
        );
        if help {
            let exit_code = u8::try_from(err.exit_code()).unwrap_or(0);
            return Self {
                code: CODE_USAGE,
                cause: "help requested".to_owned(),
                recovery: "see the command help",
                exit_code,
                help: Some(err.to_string()),
            };
        }
        if err.kind() == clap::error::ErrorKind::ValueValidation {
            let cause = std::error::Error::source(&err)
                .map(ToString::to_string)
                .unwrap_or_else(|| err.to_string());
            return Self {
                code: CODE_INPUT_INVALID,
                ..Self::usage(cause)
            };
        }
        let cause = err
            .to_string()
            .lines()
            .find(|line| !line.is_empty())
            .unwrap_or("invalid arguments")
            .to_owned();
        Self::usage(cause)
    }
}

#[derive(Parser, Debug)]
#[command(name = APP_NAME, version)]
struct CliArgs {
    /// Endpoint override (`uds:<path>` or `tcp:<socket-addr>`).
    #[arg(long, global = true)]
    endpoint: Option<String>,

    /// Print the JSON envelope.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Subcommand, Debug)]
enum CliCommand {
    /// Submit a definition, first review, or evidence file.
    Add {
        #[arg(requires = "definition", conflicts_with_all = ["review", "evidence"])]
        name: Option<String>,
        #[arg(long, requires = "name", conflicts_with_all = ["review", "evidence"])]
        definition: Option<PathBuf>,
        /// Insert if absent, or replace an unreviewed Draft with the expected digest; an actively rejected Draft requires a different definition and matching expected digest.
        #[arg(long, requires = "definition", conflicts_with_all = ["review", "evidence"])]
        if_draft_digest: Option<String>,
        /// First-review JSON with pin, outcome (pass/fail/skip), and notes. Set ATM_IDENTITY and ATM_TEAM.
        #[arg(long, conflicts_with = "evidence")]
        review: Option<PathBuf>,
        #[arg(long)]
        evidence: Option<PathBuf>,
    },
    /// List type versions, optionally filtering by exact version.
    List {
        #[arg(long)]
        version: Option<String>,
    },
    /// Show the state, pin and sign-offs for an exact type version.
    Show {
        name: String,
        #[arg(long)]
        version: String,
    },
    /// Drop an unlocked type version.
    Drop {
        name: String,
        #[arg(long)]
        version: String,
    },
    /// Export the canonical bytes of a pinned type version.
    Export {
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        name: Option<String>,
        #[arg(long, required_unless_present = "all", conflicts_with = "all")]
        version: Option<String>,
        #[arg(long, required_unless_present = "all", conflicts_with = "all")]
        digest: Option<String>,
        #[arg(long, requires_all = ["state", "out"])]
        all: bool,
        #[arg(long, requires = "all", value_parser = ["locked", "released"])]
        state: Option<String>,
        #[arg(long, requires = "all")]
        out: Option<PathBuf>,
    },
    /// Verify a bundle or a definition with an adjacent pin.json.
    Verify { path: PathBuf },
    /// Submit a plain-text comment on an exact pin.
    Comment {
        name: String,
        #[arg(long)]
        version: String,
        #[arg(long)]
        digest: String,
        #[arg(long)]
        file: PathBuf,
    },
    /// Daemon process commands.
    Daemon {
        #[command(subcommand)]
        action: DaemonAction,
    },
    /// Cron schedule commands.
    #[cfg(feature = "cron")]
    #[command(name = word(api_types::CRON_ADD, true))]
    Cron {
        #[command(subcommand)]
        action: CronAction,
    },
}

#[derive(Subcommand, Debug)]
enum DaemonAction {
    /// Replace this process with the daemon binary.
    Start,
}

#[cfg(feature = "cron")]
#[derive(Subcommand, Debug)]
enum CronAction {
    /// Add a schedule.
    #[command(name = word(api_types::CRON_ADD, false))]
    Add(Box<api_types::CronAdd>),
    /// List schedules.
    #[command(name = word(api_types::CRON_LIST, false))]
    List(api_types::CronList),
    /// Remove one schedule by id.
    #[command(name = word(api_types::CRON_REMOVE, false))]
    Remove(api_types::CronId),
    /// Enable one schedule by id.
    #[command(name = word(api_types::CRON_ENABLE, false))]
    Enable(api_types::CronId),
    /// Disable one schedule by id.
    #[command(name = word(api_types::CRON_DISABLE, false))]
    Disable(api_types::CronId),
    /// Trigger one schedule by id.
    #[command(name = word(api_types::CRON_TRIGGER, false))]
    Trigger(api_types::CronId),
}

#[cfg(feature = "cron")]
fn word(name: sc_command::OpName, group: bool) -> &'static str {
    let name = name.as_str();
    name.split_once('.')
        .map_or(name, |(first, rest)| if group { first } else { rest })
}

/// Builds the CLI command tree without parsing process arguments.
#[must_use]
pub fn command() -> clap::Command {
    CliArgs::command()
}

/// Loads the endpoint fields and ignores the daemon-only keys.
#[derive(Debug, serde::Deserialize)]
struct CliConfig {
    #[serde(flatten)]
    transport: TransportConfig,
}

/// Parses CLI arguments.
///
/// # Errors
///
/// Returns [`ParseError`] with code [`CODE_USAGE`] when the arguments do not
/// match a command.
pub fn parse(args: &[String]) -> Result<Command, ParseError> {
    parse_with_identity(args, None, None)
}

/// Parse arguments with the two supplied reviewer identity parts.
pub fn parse_with_identity(
    args: &[String],
    identity: Option<&str>,
    team: Option<&str>,
) -> Result<Command, ParseError> {
    let parsed =
        CliArgs::try_parse_from(std::iter::once(APP_NAME.to_owned()).chain(args.iter().cloned()))
            .map_err(|error| {
            let mut error = ParseError::from_clap(error);
            let mut args = args.iter();
            let command = loop {
                match args.next().map(String::as_str) {
                    Some("--endpoint") => {
                        args.next();
                    }
                    Some(flag) if flag.starts_with('-') => {}
                    command => break command,
                }
            };
            if error.help.is_none()
                && matches!(
                    command,
                    Some("add" | "drop" | "export" | "list" | "show" | "comment" | "verify")
                )
            {
                error.code = CONTRACT_INPUT_INVALID;
            }
            error
        })?;
    let local_op = |method, path: String, body: Value| {
        Ok(Command::Op(Operation {
            method,
            path,
            body,
            endpoint: parsed.endpoint.clone(),
            json: parsed.json,
        }))
    };
    match parsed.command {
        CliCommand::Add {
            name,
            definition,
            if_draft_digest,
            review,
            evidence,
        } => {
            let (path, body) = contract_add(
                name,
                definition,
                if_draft_digest,
                review,
                evidence,
                identity,
                team,
            )?;
            local_op(Method::Post, path.into(), body)
        }
        CliCommand::List { version } => {
            let path = match version {
                Some(version) => {
                    validate_version(&version)
                        .map_err(|fault| ParseError::contract_input(fault.message))?;
                    format!("/trus/types?version={}", version.replace(':', "%3A"))
                }
                None => "/trus/types".into(),
            };
            local_op(Method::Get, path, Value::Null)
        }
        CliCommand::Show { name, version } => {
            let key = TypeKey { name, version };
            validate_key(&key).map_err(|fault| ParseError::contract_input(fault.message))?;
            let path = format!(
                "/trus/type?name={}&version={}",
                key.name.replace(':', "%3A"),
                key.version.replace(':', "%3A")
            );
            local_op(Method::Get, path, Value::Null)
        }
        CliCommand::Drop { name, version } => {
            let key = TypeKey { name, version };
            validate_key(&key).map_err(|fault| ParseError::contract_input(fault.message))?;
            local_op(
                Method::Post,
                "/trus/types/drop".into(),
                json!(DropRequest {
                    key,
                    submitted_actor: optional_actor(identity, team)?,
                }),
            )
        }
        CliCommand::Export {
            name,
            version,
            digest,
            all,
            state,
            out,
        } => {
            if all {
                return match (state, out) {
                    (Some(state), Some(out)) => Ok(Command::BundleExport {
                        state,
                        out,
                        endpoint: parsed.endpoint,
                        json: parsed.json,
                    }),
                    _ => Err(ParseError::contract_input(
                        "batch export requires state and output",
                    )),
                };
            }
            let (Some(name), Some(version), Some(digest)) = (name, version, digest) else {
                return Err(ParseError::contract_input(
                    "export requires name, version and digest",
                ));
            };
            let pin = Pin {
                key: TypeKey { name, version },
                digest,
            };
            validate_pin(&pin)?;
            local_op(Method::Get, export_path(&pin), Value::Null)
        }
        CliCommand::Verify { path } => Ok(Command::Verify {
            path,
            json: parsed.json,
        }),
        CliCommand::Comment {
            name,
            version,
            digest,
            file,
        } => {
            let pin = Pin {
                key: TypeKey { name, version },
                digest,
            };
            validate_pin(&pin)?;
            let reviewer = reviewer_identity(identity, team)?;
            let text = std::fs::read_to_string(&file)
                .map_err(|e| ParseError::contract_input(format!("{}: {e}", file.display())))?;
            let body = CommentRequest {
                pin,
                text,
                submitted_by: Some(reviewer),
            };
            local_op(Method::Post, "/trus/types/comment".into(), json!(body))
        }
        CliCommand::Daemon {
            action: DaemonAction::Start,
        } => Ok(Command::DaemonStart { json: parsed.json }),
        #[cfg(feature = "cron")]
        CliCommand::Cron { action } => {
            let (op, body) = match action {
                CronAction::Add(request) => (api_types::CRON_ADD, serde_json::to_value(request)),
                CronAction::List(request) => (api_types::CRON_LIST, serde_json::to_value(request)),
                CronAction::Remove(request) => {
                    (api_types::CRON_REMOVE, serde_json::to_value(request))
                }
                CronAction::Enable(request) => {
                    (api_types::CRON_ENABLE, serde_json::to_value(request))
                }
                CronAction::Disable(request) => {
                    (api_types::CRON_DISABLE, serde_json::to_value(request))
                }
                CronAction::Trigger(request) => {
                    (api_types::CRON_TRIGGER, serde_json::to_value(request))
                }
            };
            local_op(
                Method::Post,
                sc_command::op_path(op.as_str())
                    .ok_or_else(|| ParseError::usage("invalid operation name"))?,
                body.map_err(|error| ParseError::usage(error.to_string()))?,
            )
        }
    }
}

fn export_path(pin: &Pin) -> String {
    format!(
        "{EXPORT_PATH}?name={}&version={}&digest={}",
        pin.key.name, pin.key.version, pin.digest
    )
}

fn validate_pin(pin: &Pin) -> Result<(), ParseError> {
    shared_validate_pin(pin).map_err(|fault| {
        ParseError::contract_input(if fault.message == "invalid digest" {
            "digest must be 64 lowercase hexadecimal digits".to_owned()
        } else {
            fault.message
        })
    })
}

fn read_submission<T: serde::de::DeserializeOwned>(
    path: &Path,
    definition: bool,
) -> Result<T, ParseError> {
    let invalid = |error| ParseError::contract_input(format!("{}: {error}", path.display()));
    let bytes = std::fs::read(path).map_err(|error| invalid(error.to_string()))?;
    let invalid_json = |error: serde_json::Error| invalid(error.to_string());
    if definition {
        let input: Value = serde_json::from_slice(&bytes).map_err(invalid_json)?;
        // AddRequest also accepts a positional array, with the guard in its fourth slot.
        reject_authored_actor(&input)?;
        if input.get("if_draft_digest").is_some() || input.get(3).is_some() {
            return Err(ParseError::contract_input(
                "definition file must omit if_draft_digest; use --if-draft-digest",
            ));
        }
    }
    serde_json::from_slice(&bytes).map_err(invalid_json)
}

fn with_reviewer(
    mut fields: Value,
    identity: Option<&str>,
    team: Option<&str>,
) -> Result<Value, ParseError> {
    let object = fields
        .as_object_mut()
        .ok_or_else(|| ParseError::contract_input("sign-off must be a JSON object"))?;
    if object.contains_key("reviewer") {
        return Err(ParseError::contract_input(
            "sign-off file must omit reviewer",
        ));
    }
    object.insert("reviewer".into(), json!(reviewer_identity(identity, team)?));
    Ok(fields)
}

fn reviewer_identity(identity: Option<&str>, team: Option<&str>) -> Result<String, ParseError> {
    let identity = identity
        .filter(|part| valid_signer_part(part))
        .ok_or_else(|| ParseError::contract_input("set a valid ATM_IDENTITY"))?;
    let team = team
        .filter(|part| valid_signer_part(part))
        .ok_or_else(|| ParseError::contract_input("set a valid ATM_TEAM"))?;
    Ok(format!("{identity}@{team}"))
}

fn optional_actor(
    identity: Option<&str>,
    team: Option<&str>,
) -> Result<Option<String>, ParseError> {
    identity
        .zip(team)
        .map(|(identity, team)| reviewer_identity(Some(identity), Some(team)))
        .transpose()
}

fn reject_authored_actor(input: &Value) -> Result<(), ParseError> {
    if input.get("submitted_actor").is_some() {
        return Err(ParseError::contract_input(
            "submission file must omit submitted_actor",
        ));
    }
    Ok(())
}

fn contract_add(
    name: Option<String>,
    definition: Option<PathBuf>,
    if_draft_digest: Option<String>,
    review: Option<PathBuf>,
    evidence: Option<PathBuf>,
    identity: Option<&str>,
    team: Option<&str>,
) -> Result<(&'static str, Value), ParseError> {
    if let (Some(name), Some(path)) = (name, definition) {
        let mut add: AddRequest = read_submission(&path, true)?;
        validate_key(&add.key).map_err(|fault| ParseError::contract_input(fault.message))?;
        if add.key.name != name {
            return Err(ParseError::contract_input(
                "type name must match the definition key",
            ));
        }
        if validate_schema_match(&add.definition, &add.schema_match).is_err() {
            return Err(ParseError::contract_input(
                "schema match must bind the exact model and schema hashes",
            ));
        }
        if let Some(digest) = &if_draft_digest {
            validate_pin(&Pin {
                key: add.key.clone(),
                digest: digest.clone(),
            })?;
        }
        add.if_draft_digest = if_draft_digest;
        add.submitted_actor = optional_actor(identity, team)?;
        return Ok(("/trus/types", json!(add)));
    }
    if let Some(path) = review {
        let input = with_reviewer(read_submission(&path, false)?, identity, team)?;
        let review: FirstReview = serde_json::from_value(input)
            .map_err(|error| ParseError::contract_input(error.to_string()))?;
        validate_pin(&review.pin)?;
        return Ok(("/trus/types/review", json!(review)));
    }
    if let Some(path) = evidence {
        let mut input: Value = read_submission(&path, false)?;
        reject_authored_actor(&input)?;
        if input["evidence"]["kind"] == "qa" {
            let data = &mut input["evidence"]["data"];
            *data = with_reviewer(data.take(), identity, team)?;
        }
        let mut evidence: EvidenceRequest = serde_json::from_value(input)
            .map_err(|error| ParseError::contract_input(error.to_string()))?;
        validate_pin(&evidence.pin)?;
        if matches!(
            evidence.evidence,
            api_types::contract::EvidenceInput::Report(_)
        ) {
            evidence.submitted_actor = optional_actor(identity, team)?;
        }
        return Ok(("/trus/evidence", json!(evidence)));
    }
    Err(ParseError::contract_input(
        "provide one definition, review, or evidence submission",
    ))
}

fn fault_text(fault: Fault, json: bool) -> String {
    if json {
        return serde_json::to_string(&TrusResponse::<Value>::Error(fault)).unwrap_or_default();
    }
    let code = serde_json::to_string(&fault.code).unwrap_or_default();
    format!("{}: {}", code.trim_matches('"'), fault.message)
}

fn unavailable() -> Fault {
    local_fault("unexpected daemon response")
}

fn contract_reply(path: &str, mut body: Value, json: bool) -> (ExitCode, String) {
    if body["ok"] == false && body["error"]["code"] == "INPUT.INVALID" {
        body["error"]["code"] = json!("INPUT_INVALID");
        if let Some(object) = body.as_object_mut() {
            object.remove("data");
        }
    }
    let fault = match serde_json::from_value::<TrusResponse<Value>>(body) {
        Ok(TrusResponse::Ok(data)) => {
            if path.starts_with(EXPORT_PATH) {
                let Ok(document) = serde_json::from_value::<ExportDocument>(data.clone()) else {
                    return (ExitCode::from(1), fault_text(unavailable(), json));
                };
                if !json {
                    return (ExitCode::SUCCESS, document.definition_json);
                }
            }
            let body = if json {
                serde_json::to_string(&TrusResponse::Ok(data)).unwrap_or_default()
            } else {
                data.to_string()
            };
            return (ExitCode::SUCCESS, body);
        }
        Ok(TrusResponse::Error(fault)) => fault,
        Err(_) => unavailable(),
    };
    let code = match fault.code {
        ErrorCode::InputInvalid => 2,
        _ => 1,
    };
    (ExitCode::from(code), fault_text(fault, json))
}

/// Adds the CLI's daemon-start recovery command to a shared transport error.
#[must_use]
pub fn map_transport(error: &sc_error::Error) -> sc_error::Error {
    match TransportError::of(error) {
        Some(TransportError::DaemonNotRunning { .. }) => error
            .clone()
            .with_hint(format!("run {APP_NAME} daemon start")),
        _ => error.clone(),
    }
}

/// Runs a report-only operation.
///
/// # Errors
///
/// The returned status is non-zero when the command fails. The string is the
/// JSON envelope when `--json` is set.
pub async fn execute(operation: Operation) -> (ExitCode, String) {
    execute_inner(operation, request)
        .await
        .unwrap_or_else(|error| (ExitCode::from(1), error_line(&error, false)))
}

fn write_response(mut output: impl std::io::Write, text: &str, exact: bool) -> std::io::Result<()> {
    output.write_all(text.as_bytes())?;
    if !exact && !text.is_empty() {
        output.write_all(b"\n")?;
    }
    output.flush()
}

/// Runs a report-only command, printing configuration failures to stderr.
pub async fn run(operation: Operation) -> ExitCode {
    let contract = operation.path.starts_with("/trus/");
    let exact_export = operation.path.starts_with(EXPORT_PATH) && !operation.json;
    match execute_inner(operation, request).await {
        Ok((code, text)) => {
            if contract && code != ExitCode::SUCCESS {
                eprintln!("{text}");
            } else if let Err(error) = write_response(std::io::stdout().lock(), &text, exact_export)
            {
                eprintln!("output failed: {error}");
                return ExitCode::from(1);
            }
            code
        }
        Err(error) => {
            eprintln!("{}", error_line(&error, false));
            ExitCode::from(1)
        }
    }
}

fn error_line(error: &sc_error::Error, transport: bool) -> String {
    let fields = error.fields();
    let message = error.message();
    let endpoint = fields
        .details
        .iter()
        .find_map(|(key, value)| match (*key, value) {
            ("endpoint" | "source", sc_error::Field::Text(text)) => Some(text.as_str()),
            _ => None,
        });
    let fact = if transport {
        let source = sc_transport::cause_text(error);
        endpoint.map_or_else(String::new, |endpoint| format!("{endpoint}: ")) + &source
    } else {
        let source = std::error::Error::source(error).map(ToString::to_string);
        match source.filter(|source| !message.contains(source)) {
            Some(source) => format!("{message}: {source}"),
            None => message.into_owned(),
        }
    };
    let recovery = fields
        .hints
        .first()
        .map_or("see the error details", String::as_str);
    if !transport {
        return api_types::agent_line(error.code().wire(), fact, recovery);
    }
    let line = format!("{}: {fact}", error.code().wire());
    if line.contains(recovery) {
        line
    } else {
        format!("{line}; {recovery}")
    }
}

async fn execute_inner(
    Operation {
        method,
        path,
        body,
        endpoint,
        json,
    }: Operation,
    send: impl AsyncFnOnce(Method, Option<&str>, &str, &Value, bool) -> Result<Reply, sc_error::Error>,
) -> Result<(ExitCode, String), sc_error::Error> {
    match send(method, endpoint.as_deref(), &path, &body, json).await? {
        Reply::Value(value) if path.starts_with("/trus/") => Ok(contract_reply(&path, value, json)),
        Reply::Value(value) => {
            let failed = value.get("ok").and_then(Value::as_bool) != Some(true);
            let text = if json {
                serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned())
            } else {
                String::new()
            };
            let code = if failed {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            };
            Ok((code, text))
        }
        Reply::Report(code, text) => Ok((code, text)),
    }
}

fn transport_report(error: &sc_error::Error, json: bool) -> (ExitCode, String) {
    let error = map_transport(error);
    let text = if json {
        let envelope: Envelope<Value> = Envelope::from(Err(error));
        serde_json::to_string(&envelope).unwrap_or_else(|_| "{}".to_owned())
    } else {
        error_line(&error, true)
    };
    (ExitCode::from(1), text)
}

/// Example choice: the daemon binary is `{app}-daemon` beside this executable.
#[must_use]
pub fn daemon_binary() -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let parent = current.parent()?;
    Some(parent.join(format!("{APP_NAME}-daemon")))
}

/// Text a failed `daemon start` writes. Stdout is empty unless `--json` is set.
#[derive(Debug, Clone, PartialEq)]
pub struct DaemonStartReport {
    /// Process status. Failed exec is 1. A Windows wait that exits 0 is 0.
    pub code: ExitCode,
    /// Coded stderr line, without a trailing newline.
    pub stderr: String,
    /// JSON envelope when `--json` is set. Empty otherwise.
    pub stdout: String,
}

/// Replaces this process with the daemon binary.
///
/// A missing sibling binary, or any exec that returns, sets
/// [`DaemonStartReport::stderr`] to a [`CODE_DAEMON_EXEC`] line. `json` also
/// fills [`DaemonStartReport::stdout`] with the failure envelope
/// `{version, ok, data, error}`. The caller writes those strings.
pub fn exec_daemon(json: bool) -> DaemonStartReport {
    let Some(path) = daemon_binary() else {
        return DaemonExecError::unresolved().report(json);
    };
    let mut command = std::process::Command::new(&path);
    #[cfg(unix)]
    {
        let io_error = command.exec();
        DaemonExecError::io(&path, &io_error).report(json)
    }
    #[cfg(not(unix))]
    {
        match command.status() {
            Ok(status) if status.success() => DaemonStartReport {
                code: ExitCode::SUCCESS,
                stderr: String::new(),
                stdout: String::new(),
            },
            Ok(status) => DaemonExecError::status(&path, &status).report(json),
            Err(error) => DaemonExecError::io(&path, &error).report(json),
        }
    }
}

/// Coded failure when `daemon start` does not replace this process.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DaemonExecError {
    cause: String,
    path: Option<String>,
}

impl fmt::Display for DaemonExecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&api_types::agent_line(
            CODE_DAEMON_EXEC,
            &self.cause,
            DAEMON_EXEC_FAILED.hint(),
        ))
    }
}

impl DaemonExecError {
    fn unresolved() -> Self {
        Self {
            cause: "could not locate this executable or its directory".to_owned(),
            path: None,
        }
    }

    fn io(path: &Path, error: &std::io::Error) -> Self {
        Self {
            cause: format!("could not exec {}: {error}", path.display()),
            path: Some(path.display().to_string()),
        }
    }

    #[cfg(not(unix))]
    fn status(path: &Path, status: &std::process::ExitStatus) -> Self {
        Self {
            cause: format!("daemon binary {} exited {status}", path.display()),
            path: Some(path.display().to_string()),
        }
    }

    fn report(&self, json: bool) -> DaemonStartReport {
        let stderr = self.to_string();
        let stdout = if json {
            self.envelope_json()
        } else {
            String::new()
        };
        DaemonStartReport {
            code: ExitCode::from(1),
            stderr,
            stdout,
        }
    }

    fn envelope_json(&self) -> String {
        let operation = exec_operation(self);
        let envelope: Envelope<Value> = Envelope::from(Err(operation));
        serde_json::to_string(&envelope).unwrap_or_else(|_| "{}".to_owned())
    }
}

fn exec_operation(error: &DaemonExecError) -> sc_error::Error {
    let path = error.path.as_ref().map_or(sc_error::Field::Null, |path| {
        sc_error::Field::Text(path.clone())
    });
    daemon_exec_failed()
        .with_field("path", path)
        .with_field("cause", error.cause.clone())
}

enum Reply {
    Value(Value),
    Report(ExitCode, String),
}

async fn request(
    method: Method,
    endpoint_flag: Option<&str>,
    path: &str,
    body: &Value,
    json: bool,
) -> Result<Reply, sc_error::Error> {
    let result = async {
        let endpoint = resolve(endpoint_flag)?;
        let client = Client::new(endpoint)?.with_request_timeout(sc_transport::HANDLER_TIMEOUT);
        match method {
            Method::Get => client.get(path).await,
            Method::Post => client.post(path, body).await,
        }
    }
    .await;
    match result {
        Ok(value) => Ok(Reply::Value(value)),
        Err(error)
            if path.starts_with("/trus/")
                && matches!(
                    TransportError::of(&error),
                    Some(TransportError::ResponseDecode { .. })
                ) =>
        {
            Ok(Reply::Report(
                ExitCode::from(1),
                fault_text(unavailable(), json),
            ))
        }
        Err(error) if TransportError::of(&error).is_some() => {
            let (code, text) = transport_report(&error, json && !path.starts_with("/trus/"));
            Ok(Reply::Report(code, text))
        }
        Err(error) => Err(error),
    }
}

fn resolve(endpoint_flag: Option<&str>) -> Result<Endpoint, sc_error::Error> {
    let app = sc_transport::AppName::new(APP_NAME)?;
    let transport = load_transport()?;
    let flag = endpoint_flag.map(OsStr::new);
    sc_transport::resolve_endpoint_from_env(&app, flag, &transport)
}

fn load_transport() -> Result<TransportConfig, sc_error::Error> {
    let app = sc_config::AppName::new(APP_NAME)?;
    match sc_config::load::<CliConfig>(app.clone()) {
        Ok(config) => Ok(config.transport),
        Err(error)
            if matches!(
                sc_config::ConfigError::of(&error),
                Some(sc_config::ConfigError::MissingDefault { .. })
            ) =>
        {
            sc_config::Layers::new()
                .push(sc_config::ValueSource::new(
                    sc_config::Source::default("packaged"),
                    json!({"endpoint": "tcp:127.0.0.1:4177"}),
                ))
                .push(sc_config::FileSource::new("config/local.json").optional())
                .push(sc_config::EnvSource::new(
                    app.env_prefix(),
                    std::env::vars_os().collect(),
                ))
                .load::<CliConfig>()
                .map(|config| config.transport)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
#[path = "../tests/support/report_only.rs"]
mod report_only_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_default_endpoint_resolves_without_binding() {
        const CHILD: &str = "TRUS_FALLBACK_TEST_CHILD";
        if std::env::var_os(CHILD).is_some() {
            let endpoint = resolve(None).expect("resolve from empty cwd");
            assert_eq!(endpoint, "tcp:127.0.0.1:4177".parse().unwrap());
            return;
        }
        let empty = tempfile::tempdir().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .env_clear()
            .env(CHILD, "1")
            .current_dir(empty.path())
            .args([
                "--exact",
                "tests::packaged_default_endpoint_resolves_without_binding",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }

    #[test]
    fn unknown_flag_uses_the_usage_code() {
        let err = parse(&["--nope".into()]).expect_err("flag");
        assert_eq!(err.code, CODE_USAGE);
        assert_eq!(err.exit_code, 2);
        let text = err.to_string();
        assert!(text.starts_with("CLI.USAGE "));
        assert!(text.contains('—'));
    }

    #[test]
    fn sdk_input_failure_uses_the_shared_error_document() {
        let error = ParseError {
            code: CODE_INPUT_INVALID,
            cause: "bad value".into(),
            recovery: "run with --help",
            exit_code: 2,
            help: None,
        };
        let envelope = error.input_envelope().expect("input error envelope");
        let body = serde_json::to_value(envelope).expect("envelope JSON");
        assert_eq!(body["ok"], false);
        assert_eq!(body["error"]["schema"], "sc-error/1");
        assert_eq!(body["error"]["code"], "INPUT.INVALID");
        assert_eq!(body["error"]["message"], "bad value");
    }

    #[test]
    fn config_read_text_keeps_source_once() {
        let error = sc_config::codes::read("config/local.json")
            .with_source(std::io::Error::other("controlled read failure"));
        assert_eq!(
            error_line(&error, false),
            "CFG.READ cannot read config/local.json: controlled read failure — Make the file readable, or replace a directory at that path with a file."
        );
    }

    #[test]
    fn contract_reply_keeps_unknown_data_fields() {
        let body = serde_json::json!({
            "ok": true,
            "data": {"key": {"name": "Rust::Type", "version": "0.10"}, "extra": {"kept": true}}
        });
        let (code, text) = contract_reply("/trus/types", body, true);
        assert_eq!(code, ExitCode::SUCCESS);
        let printed: Value = serde_json::from_str(&text).expect("reply JSON");
        assert_eq!(printed["data"]["extra"]["kept"], true);
    }

    #[test]
    fn daemon_start_records_json() {
        let plain = parse(&["daemon".into(), "start".into()]).expect("parse");
        assert_eq!(plain, Command::DaemonStart { json: false });
        let json = parse(&["--json".into(), "daemon".into(), "start".into()]).expect("json");
        assert_eq!(json, Command::DaemonStart { json: true });
    }

    #[test]
    fn missing_sibling_daemon_is_coded() {
        let path = PathBuf::from(format!("{APP_NAME}-daemon"));
        let error = DaemonExecError::io(&path, &std::io::Error::from(std::io::ErrorKind::NotFound));
        let report = error.report(true);
        assert_eq!(report.code, ExitCode::from(1));
        assert!(report.stderr.starts_with("DAEMON.EXEC_FAILED "));
        assert!(report.stderr.contains('—'));
        assert!(
            report
                .stderr
                .contains("build the sibling daemon binary and run daemon start again")
        );
        assert!(report.stderr.contains(&path.display().to_string()));
        let body: Value = serde_json::from_str(&report.stdout).expect("envelope");
        assert_eq!(body["ok"], false);
        assert!(body["data"].is_null());
        assert_eq!(body["version"], "1");
        assert_eq!(body["error"]["schema"], "sc-error/1");
        assert_eq!(body["error"]["code"], "DAEMON.EXEC_FAILED");
        assert_eq!(body["error"]["class"], "UNAVAILABLE");
        assert_eq!(
            body["error"]["message"],
            "the daemon binary could not be started"
        );
        assert!(body["error"]["hints"].as_array().unwrap().contains(&json!(
            "build the sibling daemon binary and run daemon start again"
        )));
        assert_eq!(body["error"]["details"]["path"], path.display().to_string());
        let plain = error.report(false);
        assert!(plain.stdout.is_empty());
        assert_eq!(plain.stderr, report.stderr);
    }

    #[test]
    fn unresolved_daemon_path_has_null_path() {
        let report = DaemonExecError::unresolved().report(true);
        let body: Value = serde_json::from_str(&report.stdout).expect("envelope");
        assert_eq!(body["error"]["schema"], "sc-error/1");
        assert!(body["error"]["details"]["path"].is_null());
        assert!(report.stderr.contains("could not locate this executable"));
    }

    #[test]
    fn exec_io_error_names_the_path() {
        let path = PathBuf::from("missing-daemon");
        let io_error =
            std::io::Error::new(std::io::ErrorKind::PermissionDenied, "permission denied");
        let report = DaemonExecError::io(&path, &io_error).report(false);
        assert!(report.stderr.contains("permission denied"));
        assert!(report.stderr.contains("missing-daemon"));
        assert!(report.stdout.is_empty());
    }
}

#[cfg(test)]
mod operation_tests {
    use super::*;

    #[test]
    fn scaffold_widget_operations_are_absent_and_contract_commands_are_present() {
        let command = CliArgs::command();
        let names: Vec<_> = command
            .get_subcommands()
            .map(|item| item.get_name())
            .collect();
        assert!(
            !names
                .iter()
                .any(|name| name.contains("widget") || *name == "delete")
        );
        assert!(names.contains(&"add"));
        assert!(names.contains(&"drop"));
        assert!(names.contains(&"export"));
    }

    #[cfg(feature = "cron")]
    #[test]
    fn cron_add_parses_json_flags() {
        let args = [
            "cron",
            "add",
            "--name",
            "test",
            "--cron",
            "0 * * * * *",
            "--kind",
            "monty",
            "--spec-json",
            r#"{"source":"[]"}"#,
        ];
        let parsed = parse(&args.map(String::from)).expect("cron command");
        let Command::Op(Operation { path, body, .. }) = parsed else {
            panic!("expected cron command")
        };
        assert_eq!(
            path,
            sc_command::op_path(api_types::CRON_ADD.as_str()).unwrap()
        );
        assert_eq!(body["job"]["spec"], serde_json::json!({"source": "[]"}));
        assert_eq!(
            body["job"]["timeout"],
            serde_json::json!({"secs": 60, "nanos": 0})
        );
        assert_eq!(body["input"], serde_json::json!({}));
    }
}

fn local_fault(error: impl ToString) -> Fault {
    Fault {
        code: ErrorCode::Unavailable,
        message: error.to_string(),
    }
}

fn local_result(result: Result<(), Fault>, json: bool) -> ExitCode {
    if let Err(fault) = result {
        let diagnostic = if json {
            fault_text(fault, true)
        } else {
            fault.message
        };
        eprintln!("{diagnostic}");
        return ExitCode::from(1);
    }
    if json {
        println!("{}", json!(TrusResponse::Ok(())));
    }
    ExitCode::SUCCESS
}

/// Verify a portable bundle locally.
pub fn verify(path: &Path, json: bool) -> ExitCode {
    local_result(bundle::verify_target(path).map_err(local_fault), json)
}

/// Export the initially selected catalogue state as a portable bundle.
pub async fn export_bundle(
    state: &str,
    out: &Path,
    endpoint: Option<&str>,
    json: bool,
) -> ExitCode {
    local_result(export::run(state, out, endpoint).await, json)
}
