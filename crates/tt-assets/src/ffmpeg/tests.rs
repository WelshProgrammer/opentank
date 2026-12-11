use tt_formats::testutil::TempDir;

use super::*;

#[test]
fn a_program_that_cannot_run_is_no_ffmpeg() {
    let dir = TempDir::new();
    assert!(matches!(
        Ffmpeg::at(&dir.path().join("missing")),
        Err(Error::Start { .. })
    ));
}

/// How long a just-written stand-in may stay busy: long past any fork's exec.
#[cfg(unix)]
const MOST_BUSY: std::time::Duration = std::time::Duration::from_secs(5);

/// A stand-in `ffmpeg` that answers `-version` and copies its input to its last argument,
/// failing for an input whose name holds `bad`.
///
/// A test thread that forks while the script is open for writing gives its child a copy of
/// the handle until the child execs, and running the script meanwhile fails as busy. The first
/// run is retried through that, and once one starts no writer is left.
#[cfg(unix)]
fn stand_in(dir: &TempDir) -> Ffmpeg {
    use std::os::unix::fs::PermissionsExt;
    let script = "#!/bin/sh\n\
        [ \"$1\" = -version ] && exit 0\n\
        for last in \"$@\"; do :; done\n\
        case \"$7\" in *bad*) echo broken >&2; exit 1;; esac\n\
        cp \"$7\" \"$last\"\n";
    let path = dir.write("ffmpeg", script.as_bytes());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let start = std::time::Instant::now();
    loop {
        match Ffmpeg::at(&path) {
            Err(Error::Start { source, .. })
                if source.kind() == std::io::ErrorKind::ExecutableFileBusy && start.elapsed() < MOST_BUSY =>
            {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            ran => return ran.unwrap(),
        }
    }
}

#[cfg(unix)]
#[test]
fn every_movie_is_transcoded_in_order_and_one_there_already_is_kept() {
    let dir = TempDir::new();
    let ffmpeg = stand_in(&dir);
    let output = dir.path().join("game");
    for name in ["intro", "bad", "exit"] {
        let path = output.join(ORIGINALS).join(format!("{name}.avi"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, name).unwrap();
    }
    std::fs::write(output.join(ORIGINALS).join("notes.txt"), "").unwrap();
    let mut seen = Vec::new();
    let mut record = |name: &str, step: Transcode| {
        let step = match step {
            Transcode::Running => "running",
            Transcode::Done => "done",
            Transcode::Kept => "kept",
            Transcode::Failed(Error::Failed { output, .. }) => {
                assert_eq!(output, "broken");
                "failed"
            }
            Transcode::Failed(error) => panic!("{error}"),
        };
        seen.push(format!("{name} {step}"));
    };
    transcode_movies(&ffmpeg, &output, false, &mut record).unwrap();
    let transcoded = output.join(TRANSCODED);
    assert_eq!(std::fs::read(transcoded.join("intro.avi")).unwrap(), b"intro");
    assert!(!transcoded.join("bad.avi").exists());
    assert!(!transcoded.join("bad.avi.part").exists());
    std::fs::write(transcoded.join("exit.avi"), "kept").unwrap();
    transcode_movies(&ffmpeg, &output, false, &mut record).unwrap();
    assert_eq!(std::fs::read(transcoded.join("exit.avi")).unwrap(), b"kept");
    transcode_movies(&ffmpeg, &output, true, &mut record).unwrap();
    assert_eq!(std::fs::read(transcoded.join("exit.avi")).unwrap(), b"exit");
    assert_eq!(
        seen,
        [
            "bad running",
            "bad failed",
            "exit running",
            "exit done",
            "intro running",
            "intro done",
            "bad running",
            "bad failed",
            "exit kept",
            "intro kept",
            "bad running",
            "bad failed",
            "exit running",
            "exit done",
            "intro running",
            "intro done",
        ]
    );
}

#[test]
fn a_game_with_no_movies_cannot_be_transcoded() {
    let dir = TempDir::new();
    let ffmpeg = Ffmpeg {
        path: dir.path().join("ffmpeg"),
    };
    let listed = transcode_movies(&ffmpeg, dir.path(), false, &mut |_, _| {});
    assert!(matches!(listed, Err(Error::Io { .. })));
}
