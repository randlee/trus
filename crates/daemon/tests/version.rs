use std::process::Command;

#[test]
fn version_help_and_invalid_arguments_work_without_configuration() {
    let dir = tempfile::tempdir().unwrap();
    let run = |arg: &str| {
        Command::new(env!("CARGO_BIN_EXE_trus-daemon"))
            .current_dir(dir.path())
            .env_clear()
            .arg(arg)
            .output()
            .unwrap()
    };
    let version = run("--version");
    assert!(version.status.success());
    assert_eq!(
        version.stdout,
        format!("trus {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert!(version.stderr.is_empty());
    let help = run("--help");
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: trus"));
    assert!(help.stderr.is_empty());
    let invalid = run("--not-a-real-option");
    assert_eq!(invalid.status.code(), Some(2));
    assert!(invalid.stdout.is_empty());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("CLI.USAGE"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}
