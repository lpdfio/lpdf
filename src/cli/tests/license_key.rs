// The license key from the environment, through the binary: with no key on the command line, `license` reads it
// from `LPDF_LICENSE_KEY`, the variable `convert` reads too, and names that variable when it holds none.

use std::process::{Command, Output};

/// Runs `lpdf` with `LPDF_LICENSE_KEY` set to `key`, or unset, whatever the shell running the tests holds.
fn lpdf_with_key(args: &[&str], key: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lpdf"));
    command.args(args).env_remove("LPDF_LICENSE_KEY");
    if let Some(key) = key {
        command.env("LPDF_LICENSE_KEY", key);
    }
    command.output().expect("the lpdf binary runs")
}

#[test]
fn license_reads_the_key_from_lpdf_license_key() {
    let output = lpdf_with_key(&["license", "--json"], Some("not-a-key"));

    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), r#"{"status":"malformed"}"#);
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn license_without_a_key_names_lpdf_license_key() {
    let output = lpdf_with_key(&["license"], None);

    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim(),
        "No license key given. Pass one as an argument or set LPDF_LICENSE_KEY."
    );
    assert_eq!(output.status.code(), Some(1));
}
