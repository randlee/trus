//! CLI process. Report-only commands print a result. `daemon start` execs.

use std::{ffi::OsString, process::ExitCode};
use trus_cli::CODE_USAGE;

#[tokio::main]
async fn main() -> ExitCode {
    let args = std::env::args_os().skip(1);
    let Ok(args): Result<Vec<_>, _> = args.map(OsString::into_string).collect() else {
        eprintln!("{CODE_USAGE} arguments must be valid Unicode — run with --help");
        return ExitCode::from(2);
    };
    let identity = std::env::var("ATM_IDENTITY").ok();
    let team = std::env::var("ATM_TEAM").ok();
    match trus_cli::parse_with_identity(&args, identity.as_deref(), team.as_deref()) {
        Ok(trus_cli::Command::DaemonStart { json }) => {
            let report = trus_cli::exec_daemon(json);
            if !report.stderr.is_empty() {
                eprintln!("{}", report.stderr);
            }
            if !report.stdout.is_empty() {
                println!("{}", report.stdout);
            }
            report.code
        }
        Ok(trus_cli::Command::Verify { path, json }) => trus_cli::verify(&path, json),
        Ok(trus_cli::Command::BundleExport {
            state,
            out,
            endpoint,
            json,
        }) => trus_cli::export_bundle(&state, &out, endpoint.as_deref(), json).await,
        Ok(trus_cli::Command::Op(operation)) => trus_cli::run(operation).await,
        Err(error) => {
            let code = ExitCode::from(error.exit_code);
            if let Some(help) = &error.help {
                print!("{help}");
                return code;
            }
            let json = args.iter().any(|arg| arg == "--json");
            let report = error.contract_report(json);
            eprintln!("{}", report.unwrap_or_else(|| error.to_string()));
            if json
                && let Some(envelope) = error.input_envelope()
                && let Ok(text) = serde_json::to_string(&envelope)
            {
                println!("{text}");
            }
            code
        }
    }
}
