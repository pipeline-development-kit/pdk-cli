//! End-to-end tests for the `pdk` binary.

use assert_cmd::Command;

fn pdk() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("pdk"))
}

#[test]
fn version_flag_prints_pdk_and_crate_version() {
    let output = pdk().arg("--version").output().expect("pdk runs");
    assert!(
        output.status.success(),
        "pdk --version exited with {}",
        output.status
    );
    assert_eq!(
        String::from_utf8(output.stdout).expect("utf-8 stdout"),
        format!("pdk {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_flag_prints_usage() {
    let output = pdk().arg("--help").output().expect("pdk runs");
    assert!(
        output.status.success(),
        "pdk --help exited with {}",
        output.status
    );
    insta::assert_snapshot!(String::from_utf8(output.stdout).expect("utf-8 stdout"));
}
