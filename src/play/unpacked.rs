//! The disc image that `OPENTANK_IMAGE` names, unpacked once for the tests of the binary
//! that run at the same time, with the log on.

use std::fs;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use tt_disc::testutil::real;
use tt_formats::testutil::TempDir;

use crate::data::Data;

/// The unpack the running tests share. It is deleted when the last test holding it ends,
/// and the next test to ask unpacks the image again.
static SHARED: Mutex<Weak<Unpack>> = Mutex::new(Weak::new());

/// The image unpacked into a folder, and the paths of the files written, relative to it.
struct Unpack {
    dir: TempDir,
    files: Vec<String>,
}

/// Keeps a test's game files on disk until it is dropped.
pub(super) struct Kept {
    _shared: Arc<Unpack>,
    _own: Option<TempDir>,
}

/// The unpack a running test holds, or a new one when none does.
fn unpack() -> Arc<Unpack> {
    crate::logging::init_for_tests();
    let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(unpack) = shared.upgrade() {
        return unpack;
    }
    let dir = TempDir::new();
    let written =
        tt_assets::unpack(&real::image(), dir.path(), &tt_assets::NoProgress).expect("the image unpacks");
    let files = written
        .files
        .into_iter()
        .chain(written.tracks)
        .chain(written.frame)
        .map(|file| file.path)
        .collect();
    let unpack = Arc::new(Unpack { dir, files });
    *shared = Arc::downgrade(&unpack);
    unpack
}

/// The game's files in the shared unpack, for a test that only reads them. A game started
/// there leaves the high score table its start makes.
pub(super) fn shared() -> (Kept, Data) {
    let unpack = unpack();
    let data = Data::at(unpack.dir.path());
    let kept = Kept {
        _shared: unpack,
        _own: None,
    };
    (kept, data)
}

/// The game's files in a folder of the test's own, for a test that writes its settings or
/// a quicksave there. Each file is a hard link to the shared unpack's, so a test may
/// replace one but never write into it; the settings, the quicksave and the high score table
/// are files the unpack lacks.
pub(super) fn own() -> (Kept, Data) {
    let unpack = unpack();
    let own = TempDir::new();
    for file in &unpack.files {
        let to = own.path().join(file);
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
        }
        fs::hard_link(unpack.dir.path().join(file), &to).unwrap_or_else(|error| panic!("{file}: {error}"));
    }
    let data = Data::at(own.path());
    let kept = Kept {
        _shared: unpack,
        _own: Some(own),
    };
    (kept, data)
}
