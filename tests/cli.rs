//! Basic CLI argument parsing and safety tests against the compiled binary.

use std::process::Command;

fn diskwiz() -> Command {
    Command::new(env!("CARGO_BIN_EXE_diskwiz"))
}

#[test]
fn help_and_version_succeed() {
    let h = diskwiz().arg("--help").output().unwrap();
    assert!(h.status.success());
    assert!(String::from_utf8_lossy(&h.stdout).contains("USAGE:"));

    let v = diskwiz().arg("--version").output().unwrap();
    assert!(v.status.success());
    assert!(String::from_utf8_lossy(&v.stdout).starts_with("diskwiz "));
}

#[test]
fn rejects_invalid_cli_arguments() {
    for args in [
        &["--definitely-unknown"][..],
        &["scan", "--top", "0"][..],
        &["scan", "--threads", "abc"][..],
        &["scan", "--bogus"][..],
        &["clean"][..],
        &["clean", "nonexistent_item_id"][..],
    ] {
        let o = diskwiz().args(args).output().unwrap();
        assert_eq!(o.status.code(), Some(2), "expected exit 2 for {args:?}");
    }
}

#[test]
fn cli_scan_runs_on_temp_directory() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("big.bin"), vec![1u8; 2 * 1024 * 1024]).unwrap();
    let o = diskwiz().args(["scan", &d.path().to_string_lossy(), "--top", "5", "--threads", "2"]).output().unwrap();
    assert!(o.status.success(), "stderr: {}", String::from_utf8_lossy(&o.stderr));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("big.bin"), "stdout: {out}");
}

#[cfg(unix)]
#[test]
fn root_helper_does_not_accept_out_flag_on_unix() {
    let d = tempfile::tempdir().unwrap();
    let target = d.path().join("should_not_exist");
    let o = diskwiz().args(["--root", "--out", &target.to_string_lossy()]).output().unwrap();
    assert!(o.status.success());
    assert!(!target.exists(), "--out must not write files on Unix");
}
