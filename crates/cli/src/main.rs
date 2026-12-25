//! CLI process. Report-only commands print a result. `daemon start` execs.

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
        Ok(trus_cli::Command::Op(operation)) => trus_cli::run(operation).await,
        Err(error) => {
            if let Some(help) = &error.help {
                print!("{help}");
            } else if let Some(report) =
                error.contract_report(args.iter().any(|arg| arg == "--json"))
            {
                eprintln!("{report}");
            } else {
                eprintln!("{error}");
                if args.iter().any(|argument| argument == "--json")
                    && let Some(envelope) = error.input_envelope()
                    && let Ok(text) = serde_json::to_string(&envelope)
                {
                    println!("{text}");
                }
            }
            ExitCode::from(error.exit_code)
        }
    }
}
