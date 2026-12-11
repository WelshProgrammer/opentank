//! Runs the Linux package's `install.sh` from a package folder laid out as the release
//! tarball lays it out, against a made-up home folder and prefix.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tt_formats::testutil::TempDir;

/// The package's files from the repository, by their place in the package.
const FILES: [(&str, &str); 2] = [
    ("install.sh", "packaging/linux/install.sh"),
    ("opentank.desktop", "packaging/linux/opentank.desktop"),
];

/// The icon sizes in `res/icons`.
const SIZES: [&str; 8] = [
    "16x16", "20x20", "24x24", "32x32", "40x40", "48x48", "64x64", "256x256",
];

fn repository(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// A package folder under `dir`, with a stand-in program.
fn package(dir: &TempDir) -> PathBuf {
    let package = dir.path().join("opentank-test-linux-x86_64");
    std::fs::create_dir_all(package.join("icons")).unwrap();
    for (name, from) in FILES {
        std::fs::copy(repository(from), package.join(name)).unwrap();
    }
    for size in SIZES {
        let icon = format!("OTNK-{size}.png");
        std::fs::copy(
            repository(&format!("res/icons/{icon}")),
            package.join("icons").join(icon),
        )
        .unwrap();
    }
    std::fs::write(package.join("opentank"), b"#!/bin/sh\necho a stand-in\n").unwrap();
    package
}

/// Runs the package's `install.sh` with `args`, a home folder of `home` and `prefix` when
/// given, and no `XDG_DATA_HOME`.
fn install(package: &Path, home: &Path, prefix: Option<&Path>, args: &[&str]) -> Output {
    let mut command = Command::new("sh");
    command
        .arg(package.join("install.sh"))
        .args(args)
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env_remove("XDG_DATA_HOME")
        .env_remove("PREFIX");
    if let Some(prefix) = prefix {
        command.env("PREFIX", prefix);
    }
    command.output().unwrap()
}

fn assert_ran(output: &Output) {
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The files an install under `bin` and `share` writes.
fn installed(bin: &Path, share: &Path) -> Vec<PathBuf> {
    let mut files = vec![bin.join("opentank"), share.join("applications/opentank.desktop")];
    files.extend(
        SIZES
            .iter()
            .map(|size| share.join(format!("icons/hicolor/{size}/apps/opentank.png"))),
    );
    files
}

#[test]
fn the_script_is_plain_sh() {
    let output = Command::new("sh")
        .arg("-n")
        .arg(repository("packaging/linux/install.sh"))
        .output()
        .unwrap();
    assert_ran(&output);
}

#[test]
fn a_user_install_goes_under_home_and_an_uninstall_leaves_the_game_data() {
    let dir = TempDir::new();
    let package = package(&dir);
    let home = dir.path().join("home");
    let data = home.join(".local/share/opentank/data/tankdata.bin");
    std::fs::create_dir_all(data.parent().unwrap()).unwrap();
    std::fs::write(&data, b"the player's game").unwrap();

    let output = install(&package, &home, None, &[]);
    assert_ran(&output);
    let (bin, share) = (home.join(".local/bin"), home.join(".local/share"));
    for file in installed(&bin, &share) {
        assert!(file.is_file(), "{}", file.display());
    }
    let mode = std::fs::metadata(bin.join("opentank"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o755);
    assert_eq!(
        std::fs::read(share.join("icons/hicolor/256x256/apps/opentank.png")).unwrap(),
        std::fs::read(repository("res/icons/OTNK-256x256.png")).unwrap()
    );
    let desktop = std::fs::read_to_string(share.join("applications/opentank.desktop")).unwrap();
    let exec = format!("Exec=\"{}\"", bin.join("opentank").display());
    assert!(desktop.lines().any(|line| line == exec), "{desktop}");
    assert!(desktop.lines().any(|line| line == "Icon=opentank"), "{desktop}");
    assert_eq!(
        desktop.lines().filter(|line| line.starts_with("Exec=")).count(),
        1
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("is not on your PATH"));

    let output = install(&package, &home, None, &["--uninstall"]);
    assert_ran(&output);
    for file in installed(&bin, &share) {
        assert!(!file.exists(), "{}", file.display());
    }
    assert_eq!(std::fs::read(&data).unwrap(), b"the player's game");
    assert!(String::from_utf8_lossy(&output.stdout).contains("is kept"));
}

#[test]
fn a_prefix_install_goes_under_the_prefix_and_leaves_home_alone() {
    let dir = TempDir::new();
    let package = package(&dir);
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let prefix = dir.path().join("usr local");

    assert_ran(&install(&package, &home, Some(&prefix), &[]));
    let (bin, share) = (prefix.join("bin"), prefix.join("share"));
    for file in installed(&bin, &share) {
        assert!(file.is_file(), "{}", file.display());
    }
    assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);

    assert_ran(&install(&package, &home, Some(&prefix), &["--uninstall"]));
    for file in installed(&bin, &share) {
        assert!(!file.exists(), "{}", file.display());
    }
}

#[test]
fn an_unknown_argument_is_refused() {
    let dir = TempDir::new();
    let package = package(&dir);
    let output = install(&package, dir.path(), None, &["--everything"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).starts_with("usage:"));
    assert!(!dir.path().join(".local").exists());
}
