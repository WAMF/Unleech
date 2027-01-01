use std::process::{Command, Stdio};
fn cli() -> (tempfile::TempDir, Command) {
    unleech::assert_test_sandbox();
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_unleech"));
    cmd.env("HOME", dir.path()).stdin(Stdio::null());
    (dir, cmd)
}
#[test]
fn noninteractive_commands() {
    for args in [
        vec![],
        vec!["clean"],
        vec!["--json"],
        vec!["clean", "--plan", "x", "--provider", "pip"],
    ] {
        let (_dir, mut cmd) = cli();
        assert_eq!(cmd.args(args).output().unwrap().status.code(), Some(2));
    }
}
#[test]
fn malformed_plan_returns_json() {
    let (dir, mut cmd) = cli();
    let file = dir.path().join("bad");
    std::fs::write(&file, "{").unwrap();
    let result = cmd
        .args(["clean", "--json", "--yes", "--plan"])
        .arg(file)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stderr.is_empty());
    assert!(
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()["error"].is_object()
    );
}
#[test]
fn machine_readable_partial_failure() {
    let (dir, mut cmd) = cli();
    std::os::unix::fs::symlink(dir.path(), dir.path().join(".cargo")).unwrap();
    let result = cmd.args(["scan", "--json"]).output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()["issues"][0]["provider"],
        "cargo"
    );
}
