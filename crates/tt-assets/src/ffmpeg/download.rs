//! Static `ffmpeg` builds, pinned by URL, size and SHA-256 for each system they run on.
//!
//! Every build comes from release `b6.1.1` of the `eugeneware/ffmpeg-static` project on
//! GitHub, each asset the one `ffmpeg` program compressed with gzip. Its Linux builds are
//! John Van Sickle's and its Windows build is Gyan Doshi's, both under the GPL version 3;
//! its macOS builds are evermeet.cx's and ship the licence text of `FFmpeg` itself.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};

use super::{Error, Ffmpeg, PARTIAL_SUFFIX, PROGRAM};

/// Where every pinned build is published.
const RELEASE: &str = "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/";

/// The most a download may take, and the most it may hold.
const TIMEOUT: Duration = Duration::from_secs(600);
const MOST_BYTES: u64 = 64_000_000;

/// One pinned build: the system it runs on, its asset and that asset's size and SHA-256.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Build {
    /// The operating system, as Rust's `std::env::consts::OS` names it.
    pub os: &'static str,
    /// The processor, as Rust's `std::env::consts::ARCH` names it.
    pub arch: &'static str,
    /// The asset's name within the release.
    pub file: &'static str,
    /// The asset's size in bytes.
    pub bytes: usize,
    /// The asset's SHA-256, in lowercase hexadecimal.
    pub sha256: &'static str,
}

impl Build {
    /// Where the asset is fetched from.
    #[must_use]
    pub fn url(&self) -> String {
        format!("{RELEASE}{}", self.file)
    }
}

/// The pinned builds.
pub const BUILDS: [Build; 5] = [
    Build {
        os: "linux",
        arch: "x86_64",
        file: "ffmpeg-linux-x64.gz",
        bytes: 29_354_986,
        sha256: "bfe8a8fc511530457b528c48d77b5737527b504a3797a9bc4866aeca69c2dffa",
    },
    Build {
        os: "linux",
        arch: "aarch64",
        file: "ffmpeg-linux-arm64.gz",
        bytes: 25_568_691,
        sha256: "754a678672298bc68156adff58aa7385a592c2b30b1d0ae8750c45c915c4bac0",
    },
    Build {
        os: "windows",
        arch: "x86_64",
        file: "ffmpeg-win32-x64.gz",
        bytes: 29_581_307,
        sha256: "8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77",
    },
    Build {
        os: "macos",
        arch: "x86_64",
        file: "ffmpeg-darwin-x64.gz",
        bytes: 25_296_431,
        sha256: "929b375c1182d956c51f7ac25e0b2b0411fb01f6f407aa15c9758efeb4242106",
    },
    Build {
        os: "macos",
        arch: "aarch64",
        file: "ffmpeg-darwin-arm64.gz",
        bytes: 19_246_198,
        sha256: "8923876afa8db5585022d7860ec7e589af192f441c56793971276d450ed3bbfa",
    },
];

/// The build pinned for `os` on `arch`.
#[must_use]
pub fn build_for(os: &str, arch: &str) -> Option<&'static Build> {
    BUILDS.iter().find(|build| build.os == os && build.arch == arch)
}

/// The build pinned for this system.
///
/// # Errors
///
/// [`Error::NoBuild`] when there is none.
pub fn this_build() -> Result<&'static Build, Error> {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    build_for(os, arch).ok_or_else(|| Error::NoBuild(format!("{os} on {arch}")))
}

/// A step of [`download`], told as it is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The asset is being fetched.
    Downloading(&'static str),
    /// Its size and SHA-256 are those pinned.
    Verified,
    /// The program is unpacked into the folder.
    Unpacked,
    /// The program ran with `-version`.
    Tested,
}

/// Fetches `build`, checks it against its pin, unpacks the program into `folder` and runs it,
/// telling `report` of each step as it is done.
///
/// # Errors
///
/// When the download fails or does not match its pin, the program cannot be written, or it
/// does not run. Nothing is left in `folder` that did not pass the check.
pub fn download(build: &Build, folder: &Path, report: &mut dyn FnMut(Step)) -> Result<Ffmpeg, Error> {
    report(Step::Downloading(build.file));
    let bytes = fetch(&build.url())?;
    verify(build, &bytes)?;
    report(Step::Verified);
    let path = folder.join(PROGRAM);
    unpack(&bytes, &path)?;
    report(Step::Unpacked);
    let ffmpeg = Ffmpeg::at(&path)?;
    report(Step::Tested);
    Ok(ffmpeg)
}

fn fetch(url: &str) -> Result<Vec<u8>, Error> {
    let failed = |reason: String| Error::Download {
        url: url.to_owned(),
        reason,
    };
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(Arc::new(crypto()))
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|error| failed(error.to_string()))?;
    response
        .body_mut()
        .with_config()
        .limit(MOST_BYTES)
        .read_to_vec()
        .map_err(|error| failed(error.to_string()))
}

/// The rustls provider backed by *ring*, which builds with a C compiler alone on every pinned
/// system, where aws-lc-rs needs NASM on Windows.
#[expect(
    deprecated,
    reason = "ring lacks post-quantum key exchange, which a fixed download does not need"
)]
fn crypto() -> rustls::crypto::CryptoProvider {
    rustls::crypto::ring::default_provider()
}

fn verify(build: &Build, bytes: &[u8]) -> Result<(), Error> {
    let actual = tt_formats::hash::hex(&Sha256::digest(bytes));
    if bytes.len() == build.bytes && actual == build.sha256 {
        return Ok(());
    }
    Err(Error::Checksum {
        file: build.file.to_owned(),
        expected: build.sha256.to_owned(),
        actual,
        bytes: bytes.len(),
    })
}

/// Writes the program compressed in `gzip` to `path`, runnable, by way of a partial file.
fn unpack(gzip: &[u8], path: &Path) -> Result<(), Error> {
    let io = |source| Error::Io {
        path: path.to_path_buf(),
        source,
    };
    let mut program = Vec::new();
    GzDecoder::new(gzip).read_to_end(&mut program).map_err(io)?;
    let mut partial = path.as_os_str().to_owned();
    partial.push(PARTIAL_SUFFIX);
    std::fs::write(&partial, &program).map_err(io)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o755)).map_err(io)?;
    }
    std::fs::rename(&partial, path).map_err(io)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::GzEncoder;
    use tt_formats::testutil::TempDir;

    use super::*;

    #[test]
    fn each_system_has_one_build_and_each_build_its_own_file() {
        for (os, arch) in [
            ("linux", "x86_64"),
            ("linux", "aarch64"),
            ("windows", "x86_64"),
            ("macos", "x86_64"),
            ("macos", "aarch64"),
        ] {
            let build = build_for(os, arch).expect("a pinned build");
            assert!(build.url().starts_with(RELEASE) && build.file.ends_with("64.gz"));
            assert_eq!(build.sha256.len(), 64);
        }
        assert_eq!(build_for("linux", "riscv64"), None);
        let mut files: Vec<_> = BUILDS.iter().map(|build| build.file).collect();
        files.dedup();
        assert_eq!(files.len(), BUILDS.len());
    }

    #[test]
    fn a_download_is_refused_unless_its_size_and_hash_are_pinned() {
        let bytes = b"not ffmpeg";
        let build = Build {
            bytes: bytes.len(),
            sha256: "0000000000000000000000000000000000000000000000000000000000000000",
            ..BUILDS[0]
        };
        assert!(matches!(
            verify(&build, bytes),
            Err(Error::Checksum { bytes: 10, .. })
        ));
        let actual = tt_formats::hash::hex(&Sha256::digest(bytes));
        let leaked: &'static str = Box::leak(actual.into_boxed_str());
        let pinned = Build {
            sha256: leaked,
            ..build
        };
        assert!(verify(&pinned, bytes).is_ok());
        assert!(verify(&Build { bytes: 11, ..pinned }, bytes).is_err());
    }

    #[test]
    fn the_program_is_unpacked_from_gzip_to_its_place() {
        let dir = TempDir::new();
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(b"#!/bin/sh\n").unwrap();
        let gzip = encoder.finish().unwrap();
        let path = dir.path().join(PROGRAM);
        unpack(&gzip, &path).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"#!/bin/sh\n");
        assert!(unpack(b"not gzip", &dir.path().join("other")).is_err());
    }
}
