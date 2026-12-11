//! Runs the built program with `--version`, as a release's checks do.

use std::process::Command;

#[test]
fn version_prints_the_name_and_the_engine_s_version_on_one_line() {
    let output = Command::new(env!("CARGO_BIN_EXE_opentank"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("opentank {}\n", tt_formats::envelope::ENGINE)
    );
}
