//! Gives the Windows program `res/icons/OTNK.ico` as its icon. For the MSVC toolchain the
//! icon is written as a resource file that the linker takes with the program's objects, so
//! no resource compiler is needed. On every other target this does nothing.

#[path = "build/resource.rs"]
mod resource;

use std::path::PathBuf;

/// The icon, from the package's folder.
const ICON: &str = "res/icons/OTNK.ico";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build/resource.rs");
    println!("cargo:rerun-if-changed={ICON}");
    let target = |name: &str| std::env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") != "windows" || target("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let ico = std::fs::read(ICON).unwrap_or_else(|error| panic!("{ICON}: {error}"));
    let res = resource::icon_resource(&ico).unwrap_or_else(|error| panic!("{ICON}: {error}"));
    let out = PathBuf::from(target("OUT_DIR")).join("opentank.res");
    std::fs::write(&out, res).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
