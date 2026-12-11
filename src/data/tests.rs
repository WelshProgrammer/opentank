use std::ffi::OsString;
use std::path::{Path, PathBuf};

use tt_formats::testutil::TempDir;

use super::lookup::{System, first_game, holds_game, places};
use super::{DataArg, NotFound, PACK};

fn environment(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let pairs: Vec<(String, OsString)> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
        .collect();
    move |name| {
        pairs
            .iter()
            .find(|(wanted, _)| wanted == name)
            .map(|(_, value)| value.clone())
    }
}

/// Puts an unpacked game's pack in `folder`.
fn put_game(folder: &Path) {
    let pack = folder.join(PACK);
    std::fs::create_dir_all(pack.parent().unwrap()).unwrap();
    std::fs::write(pack, b"a pack").unwrap();
}

#[test]
fn on_linux_the_user_folder_follows_the_xdg_data_home() {
    let folder = System::Linux.user_folder(environment(&[("XDG_DATA_HOME", "/xdg"), ("HOME", "/home/p")]));
    assert_eq!(folder, Some(PathBuf::from("/xdg/opentank")));
}

#[test]
fn on_linux_without_an_absolute_xdg_data_home_the_user_folder_is_under_home() {
    let expected = Some(PathBuf::from("/home/p/.local/share/opentank"));
    for xdg in [None, Some(""), Some("relative/share")] {
        let mut pairs = vec![("HOME", "/home/p")];
        pairs.extend(xdg.map(|xdg| ("XDG_DATA_HOME", xdg)));
        assert_eq!(
            System::Linux.user_folder(environment(&pairs)),
            expected,
            "{xdg:?}"
        );
    }
}

#[test]
fn on_windows_the_user_folder_is_under_appdata() {
    let folder = System::Windows.user_folder(environment(&[("APPDATA", "C:\\Users\\p\\AppData\\Roaming")]));
    assert_eq!(
        folder,
        Some(PathBuf::from("C:\\Users\\p\\AppData\\Roaming").join("opentank"))
    );
}

#[test]
fn on_macos_the_user_folder_is_in_application_support() {
    let folder = System::MacOs.user_folder(environment(&[("HOME", "/Users/p"), ("XDG_DATA_HOME", "/xdg")]));
    assert_eq!(
        folder,
        Some(PathBuf::from("/Users/p/Library/Application Support/opentank"))
    );
}

#[test]
fn without_its_variables_a_system_has_no_user_folder() {
    for system in [System::Linux, System::Windows, System::MacOs] {
        assert_eq!(system.user_folder(environment(&[])), None, "{system:?}");
        let empty = environment(&[("HOME", ""), ("APPDATA", ""), ("XDG_DATA_HOME", "")]);
        assert_eq!(system.user_folder(empty), None, "{system:?}");
    }
}

#[test]
fn the_working_folder_comes_first_then_the_program_then_the_user_folder() {
    let program = Path::new("/opt/opentank/opentank");
    let user = Path::new("/home/p/.local/share/opentank");
    assert_eq!(
        places(Some(program), Some(user)),
        [
            PathBuf::from("data"),
            PathBuf::from("/opt/opentank/data"),
            user.to_path_buf()
        ]
    );
    assert_eq!(places(None, None), [PathBuf::from("data")]);
}

#[test]
fn the_first_folder_holding_a_pack_is_the_game() {
    let dir = TempDir::new();
    let [first, second, third] = ["first", "second", "third"].map(|name| dir.path().join(name));
    std::fs::create_dir_all(&first).unwrap();
    let all = [first.clone(), second.clone(), third.clone()];
    assert_eq!(first_game(&all), None);
    put_game(&third);
    assert_eq!(first_game(&all), Some(third.as_path()));
    put_game(&second);
    assert_eq!(first_game(&all), Some(second.as_path()));
    put_game(&first);
    assert_eq!(first_game(&all), Some(first.as_path()));
}

#[test]
fn a_folder_with_its_pack_as_a_folder_holds_no_game() {
    let dir = TempDir::new();
    std::fs::create_dir_all(dir.path().join(PACK)).unwrap();
    assert!(!holds_game(dir.path()));
}

#[test]
fn a_named_folder_is_used_whether_or_not_it_holds_a_game() {
    let data = DataArg::named("nowhere").locate().unwrap();
    assert_eq!(data.folder(), PathBuf::from("nowhere"));
}

#[test]
fn not_found_lists_every_folder_looked_in() {
    let error = NotFound {
        places: ["data", "/opt/data", "/home/p/.local/share/opentank"]
            .map(PathBuf::from)
            .to_vec(),
    };
    assert!(
        error
            .to_string()
            .starts_with("no unpacked game in data, /opt/data or /home/p/.local/share/opentank; "),
        "{error}"
    );
}
