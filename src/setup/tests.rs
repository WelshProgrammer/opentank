use std::collections::VecDeque;
use std::error::Error;
use std::path::{Path, PathBuf};

use tt_formats::testutil::TempDir;

use super::plan::{
    self, Answer, Front, MOST_OFFERED, Movies, Next, Question, Stage, after, chosen, first_question,
    progress_title, source_of,
};
use super::search::{Mounts, Source, image_folders, mounts, search};
use super::stage::{empty, merge, staging};
use super::windowed::{BAR_HEIGHT, BAR_WIDTH, bar_picture};
use super::{Asker, set_up};
use crate::data::lookup::{System, holds_game};

const PACK: &str = "data/tankdata.bin";

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// Makes `folder` look like a mounted Tanktics CD.
fn put_cd(folder: &Path) {
    write(&folder.join("Install/data1.hdr"), b"a header");
    write(&folder.join("Install/data1.cab"), b"a volume");
}

fn labels<A>(question: &Question<A>) -> Vec<&str> {
    question.answers.iter().map(|(label, _)| label.as_str()).collect()
}

#[test]
fn cds_are_looked_for_where_each_system_mounts_them() {
    let mount = |root: &str, depth| Mounts {
        root: PathBuf::from(root),
        depth,
    };
    assert_eq!(
        mounts(System::Linux),
        [mount("/media", 2), mount("/run/media", 2), mount("/mnt", 1)]
    );
    assert_eq!(mounts(System::MacOs), [mount("/Volumes", 1)]);
    let windows = mounts(System::Windows);
    assert_eq!(windows.len(), 24);
    assert_eq!(windows[0].root, PathBuf::from("C:\\"));
    assert_eq!(windows[23].root, PathBuf::from("Z:\\"));
    assert!(windows.iter().all(|mounts| mounts.depth == 0));
}

#[test]
fn images_are_looked_for_in_the_working_folder_and_the_programs_once_each() {
    let dir = TempDir::new();
    let program = dir.path().join("opentank");
    assert_eq!(
        image_folders(Some(Path::new("/work")), Some(&program)),
        [PathBuf::from("/work"), dir.path().to_path_buf()]
    );
    assert_eq!(
        image_folders(Some(dir.path()), Some(&program)),
        [dir.path().to_path_buf()]
    );
    assert_eq!(image_folders(None, None), Vec::<PathBuf>::new());
}

#[test]
fn the_search_finds_images_in_any_case_then_mounted_cds() {
    let dir = TempDir::new();
    let work = dir.path().join("work");
    let program = dir.path().join("program");
    for (folder, name) in [
        (&work, "b.CUE"),
        (&work, "a.mds"),
        (&work, "a.mdf"),
        (&work, "notes.txt"),
        (&program, "c.Mds"),
    ] {
        write(&folder.join(name), b"x");
    }
    std::fs::create_dir_all(work.join("folder.mds")).unwrap();
    let media = dir.path().join("media");
    put_cd(&media.join("player/TANKTICS"));
    put_cd(&media.join("too-shallow"));
    std::fs::create_dir_all(media.join("player/OTHER")).unwrap();
    let mnt = dir.path().join("mnt");
    put_cd(&mnt.join("cdrom"));
    let drive = dir.path().join("drive");
    put_cd(&drive);

    let found = search(
        &[work.clone(), program.clone(), dir.path().join("missing")],
        &[
            Mounts {
                root: media.clone(),
                depth: 2,
            },
            Mounts {
                root: mnt.clone(),
                depth: 1,
            },
            Mounts {
                root: drive.clone(),
                depth: 0,
            },
            Mounts {
                root: dir.path().join("missing"),
                depth: 1,
            },
        ],
    );
    assert_eq!(
        found,
        [
            Source::Image(program.join("c.Mds")),
            Source::Image(work.join("a.mds")),
            Source::Image(work.join("b.CUE")),
            Source::Disc(drive),
            Source::Disc(media.join("player/TANKTICS")),
            Source::Disc(mnt.join("cdrom")),
        ]
    );
}

#[test]
fn the_console_is_used_only_with_a_terminal_on_both_sides() {
    assert_eq!(Front::of(true, true), Front::Console);
    for (input, output) in [(true, false), (false, true), (false, false)] {
        assert_eq!(Front::of(input, output), Front::Windowed);
    }
}

#[test]
fn with_nothing_found_the_first_question_asks_for_an_image() {
    let question = first_question(&[], Path::new("/home/p/.local/share/opentank"));
    assert_eq!(labels(&question), ["Choose an image", "Quit"]);
    assert!(question.text.contains(".mds"), "{}", question.text);
    assert_eq!(question.dismissed(), Some(Answer::Quit));
}

#[test]
fn the_first_question_offers_each_place_found() {
    let image = Source::Image(PathBuf::from("/work/TANKTICS.mds"));
    let disc = Source::Disc(PathBuf::from("/media/p/TANKTICS"));
    let question = first_question(&[image.clone(), disc.clone()], Path::new("/target"));
    assert_eq!(
        labels(&question),
        ["Use TANKTICS.mds", "Use the CD", "Choose an image", "Quit"]
    );
    assert_eq!(question.answers[0].1, Answer::Use(image));
    assert_eq!(question.answers[1].1, Answer::Use(disc));
    assert!(question.text.contains("/target"), "{}", question.text);
    assert!(question.text.contains("/work/TANKTICS.mds"), "{}", question.text);
    assert!(question.text.contains("without its music"), "{}", question.text);
}

#[test]
fn several_cds_are_told_apart_by_their_folders() {
    let found = [
        Source::Disc(PathBuf::from("/media/p/ONE")),
        Source::Disc(PathBuf::from("/media/p/TWO")),
    ];
    let question = first_question(&found, Path::new("/target"));
    assert_eq!(
        labels(&question),
        [
            "Use the CD in ONE",
            "Use the CD in TWO",
            "Choose an image",
            "Quit"
        ]
    );
}

#[test]
fn only_the_first_places_found_are_offered() {
    let found: Vec<Source> = (0..MOST_OFFERED + 2)
        .map(|number| Source::Image(PathBuf::from(format!("/work/{number}.cue"))))
        .collect();
    let question = first_question(&found, Path::new("/target"));
    assert_eq!(question.answers.len(), MOST_OFFERED + 2);
    assert!(!question.text.contains(&format!("{MOST_OFFERED}.cue")));
}

#[test]
fn a_cd_leads_to_the_question_about_its_music_and_an_image_to_the_unpack() {
    let target = Path::new("/target");
    let disc = PathBuf::from("/media/p/TANKTICS");
    let Next::Ask(question) = after(Answer::Use(Source::Disc(disc.clone())), target) else {
        panic!("a CD is asked about");
    };
    assert_eq!(
        labels(&question),
        ["Set up without music", "Choose an image", "Quit"]
    );
    assert_eq!(question.answers[0].1, Answer::UseWithoutMusic(disc.clone()));
    assert!(
        question
            .text
            .contains("opentank unpack <image> --output \"/target\""),
        "{}",
        question.text
    );

    assert_eq!(
        after(Answer::UseWithoutMusic(disc.clone()), target),
        Next::Unpack(Source::Disc(disc))
    );
    let image = Source::Image(PathBuf::from("/work/a.cue"));
    assert_eq!(after(Answer::Use(image.clone()), target), Next::Unpack(image));
    assert_eq!(after(Answer::Choose, target), Next::Choose);
    assert_eq!(after(Answer::Quit, target), Next::Quit);
}

#[test]
fn a_chosen_path_is_an_image_by_its_descriptor_or_its_data_file() {
    let dir = TempDir::new();
    for name in [
        "one.mds",
        "one.mdf",
        "two.CUE",
        "two.bin",
        "three.bin",
        "notes.txt",
    ] {
        write(&dir.path().join(name), b"x");
    }
    let image = |name: &str| Ok(Source::Image(dir.path().join(name)));
    assert_eq!(source_of(&dir.path().join("one.mds")), image("one.mds"));
    assert_eq!(source_of(&dir.path().join("one.mdf")), image("one.mds"));
    assert_eq!(source_of(&dir.path().join("two.CUE")), image("two.CUE"));
    assert_eq!(source_of(&dir.path().join("two.bin")), image("two.CUE"));
    for refused in ["three.bin", "notes.txt", "missing.mds"] {
        let result = source_of(&dir.path().join(refused));
        assert!(result.is_err(), "{refused}: {result:?}");
    }
    assert!(source_of(dir.path()).is_err());
}

#[test]
fn a_chosen_cd_folder_leads_to_the_question_about_its_music() {
    let dir = TempDir::new();
    put_cd(dir.path());
    let next = chosen(dir.path(), Path::new("/target")).unwrap();
    assert!(
        matches!(&next, Next::Ask(question) if question.answers[0].1 == Answer::UseWithoutMusic(dir.path().to_path_buf())),
        "{next:?}"
    );
    write(&dir.path().join("a.cue"), b"x");
    assert_eq!(
        chosen(&dir.path().join("a.cue"), Path::new("/target")),
        Ok(Next::Unpack(Source::Image(dir.path().join("a.cue"))))
    );
}

#[test]
fn an_answer_is_picked_by_its_number() {
    let question = first_question(&[], Path::new("/target"));
    assert_eq!(plan::numbered(&question, " 1 "), Some(Answer::Choose));
    assert_eq!(plan::numbered(&question, "2"), Some(Answer::Quit));
    for wrong in ["0", "3", "", "one", "-1"] {
        assert_eq!(plan::numbered(&question, wrong), None, "{wrong:?}");
    }
}

#[test]
fn a_typed_path_loses_its_quotes() {
    assert_eq!(
        plan::typed_path("  /a b/c.mds \n"),
        Some(PathBuf::from("/a b/c.mds"))
    );
    assert_eq!(
        plan::typed_path("\"C:\\a b\\c.mds\""),
        Some(PathBuf::from("C:\\a b\\c.mds"))
    );
    assert_eq!(plan::typed_path("'/x.cue'"), Some(PathBuf::from("/x.cue")));
    assert_eq!(plan::typed_path("\"/x.cue"), Some(PathBuf::from("\"/x.cue")));
    assert_eq!(plan::typed_path("   "), None);
    assert_eq!(plan::typed_path("\"\""), None);
}

#[test]
fn the_staging_folder_is_beside_the_target() {
    assert_eq!(
        staging(Path::new("/home/p/.local/share/opentank")),
        PathBuf::from("/home/p/.local/share/opentank.setup")
    );
    assert_eq!(staging(Path::new("data")), PathBuf::from("data.setup"));
}

#[test]
fn emptying_the_staging_folder_removes_what_was_left() {
    let dir = TempDir::new();
    let folder = dir.path().join("opentank.setup");
    empty(&folder).unwrap();
    write(&folder.join(PACK), b"half");
    empty(&folder).unwrap();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
}

#[test]
fn a_merge_into_no_folder_moves_the_folder() {
    let dir = TempDir::new();
    let from = dir.path().join("from");
    write(&from.join(PACK), b"pack");
    let to = dir.path().join("deeper/to");
    merge(&from, &to).unwrap();
    assert!(!from.exists());
    assert_eq!(std::fs::read(to.join(PACK)).unwrap(), b"pack");
}

#[test]
fn a_merge_keeps_what_the_set_up_did_not_write_and_replaces_what_it_did() {
    let dir = TempDir::new();
    let from = dir.path().join("from");
    let to = dir.path().join("to");
    write(&from.join(PACK), b"new pack");
    write(&from.join("usamap.txt"), b"new key map");
    write(&from.join("movies/intro.avi"), b"movie");
    write(&to.join("usamap.txt"), b"old key map");
    write(&to.join("tank.ini"), b"old ini");
    write(&to.join("data/hstable"), b"old scores");
    write(&to.join("opentank.toml"), b"settings");
    write(&to.join("data/saves/game0.sav"), b"save");
    write(&to.join("movies"), b"a file where a folder goes");
    merge(&from, &to).unwrap();
    assert!(!from.exists());
    for (path, bytes) in [
        (PACK, &b"new pack"[..]),
        ("usamap.txt", b"new key map"),
        ("tank.ini", b"old ini"),
        ("data/hstable", b"old scores"),
        ("opentank.toml", b"settings"),
        ("data/saves/game0.sav", b"save"),
        ("movies/intro.avi", b"movie"),
    ] {
        assert_eq!(std::fs::read(to.join(path)).unwrap(), bytes, "{path}");
    }
}

/// A front that gives scripted answers and writes a pretend game where it is told to.
#[derive(Default)]
struct Scripted {
    answers: VecDeque<Answer>,
    choices: VecDeque<Option<PathBuf>>,
    asked: Vec<Vec<String>>,
    told: Vec<String>,
    unpacked: Vec<(Source, PathBuf)>,
    fail_unpack: bool,
    fail_movies: bool,
    no_dialog: bool,
    transcoded: usize,
}

impl Scripted {
    fn answering(answers: impl IntoIterator<Item = Answer>) -> Self {
        Self {
            answers: answers.into_iter().collect(),
            ..Self::default()
        }
    }
}

impl Asker for Scripted {
    fn ask(&mut self, question: &Question<Answer>) -> Result<Answer, Box<dyn Error>> {
        self.asked
            .push(labels(question).into_iter().map(str::to_owned).collect());
        Ok(self.answers.pop_front().expect("an answer is scripted"))
    }

    fn choose(&mut self) -> Result<Option<PathBuf>, Box<dyn Error>> {
        if self.no_dialog {
            return Err("no file dialog opens".into());
        }
        Ok(self.choices.pop_front().expect("a choice is scripted"))
    }

    fn tell(&mut self, message: &str) {
        self.told.push(message.to_owned());
    }

    fn unpack(&mut self, source: &Source, output: &Path) -> Result<(), Box<dyn Error>> {
        self.unpacked.push((source.clone(), output.to_path_buf()));
        write(&output.join(PACK), b"pack");
        write(&output.join("usamap.txt"), b"a key map");
        if self.fail_unpack {
            return Err("the disk is full".into());
        }
        Ok(())
    }

    fn movies(&mut self, output: &Path) -> Result<(), Box<dyn Error>> {
        self.transcoded += 1;
        write(&output.join("movies/intro.avi"), b"movie");
        if self.fail_movies {
            return Err("ffmpeg did not run".into());
        }
        Ok(())
    }
}

#[test]
fn a_set_up_from_an_image_found_unpacks_in_staging_and_moves_the_game_in() {
    let dir = TempDir::new();
    let target = dir.path().join("opentank");
    let image = Source::Image(dir.path().join("TANKTICS.mds"));
    let mut front = Scripted::answering([Answer::Use(image.clone())]);
    assert!(set_up(&mut front, std::slice::from_ref(&image), &target).unwrap());
    assert_eq!(front.unpacked, [(image, staging(&target))]);
    assert_eq!(front.transcoded, 1);
    assert!(holds_game(&target));
    assert!(target.join("movies/intro.avi").is_file());
    assert!(!staging(&target).exists());
    assert_eq!(front.told, Vec::<String>::new());
}

#[test]
fn leaving_the_set_up_writes_nothing() {
    let dir = TempDir::new();
    let target = dir.path().join("opentank");
    let mut front = Scripted::answering([Answer::Quit]);
    assert!(!set_up(&mut front, &[], &target).unwrap());
    assert_eq!(front.asked, [["Choose an image", "Quit"]]);
    assert_eq!(front.unpacked, Vec::new());
    assert!(!target.exists());
    assert!(!staging(&target).exists());
}

#[test]
fn a_cd_is_set_up_once_the_player_agrees_to_go_without_music() {
    let dir = TempDir::new();
    let target = dir.path().join("opentank");
    let disc = dir.path().join("cd");
    let mut front = Scripted::answering([
        Answer::Use(Source::Disc(disc.clone())),
        Answer::UseWithoutMusic(disc.clone()),
    ]);
    assert!(set_up(&mut front, &[Source::Disc(disc.clone())], &target).unwrap());
    assert_eq!(front.asked.len(), 2);
    assert_eq!(front.asked[1][0], "Set up without music");
    assert_eq!(front.unpacked, [(Source::Disc(disc), staging(&target))]);
}

#[test]
fn a_wrong_choice_is_told_and_the_first_question_comes_again() {
    let dir = TempDir::new();
    let target = dir.path().join("opentank");
    let image = dir.path().join("TANKTICS.cue");
    write(&image, b"x");
    let mut front = Scripted::answering([Answer::Choose, Answer::Choose, Answer::Choose]);
    front.choices = VecDeque::from([Some(dir.path().join("notes.txt")), None, Some(image.clone())]);
    assert!(set_up(&mut front, &[], &target).unwrap());
    assert_eq!(front.asked.len(), 3);
    assert_eq!(front.told.len(), 1);
    assert!(front.told[0].contains("notes.txt"), "{:?}", front.told);
    assert_eq!(front.unpacked, [(Source::Image(image), staging(&target))]);
}

#[test]
fn a_failed_unpack_is_told_and_leaves_no_game_to_be_found() {
    let dir = TempDir::new();
    let target = dir.path().join("opentank");
    let image = Source::Image(dir.path().join("TANKTICS.mds"));
    let mut front = Scripted::answering([Answer::Use(image.clone())]);
    front.fail_unpack = true;
    let error = set_up(&mut front, std::slice::from_ref(&image), &target).unwrap_err();
    assert_eq!(error.to_string(), "the disk is full");
    assert_eq!(front.told, ["The game could not be set up: the disk is full"]);
    assert_eq!(front.transcoded, 0);
    assert!(!holds_game(&target));

    let mut again = Scripted::answering([Answer::Use(image.clone())]);
    assert!(set_up(&mut again, &[image], &target).unwrap());
    assert!(holds_game(&target));
}

#[test]
fn a_failed_transcode_leaves_no_game_to_be_found() {
    let dir = TempDir::new();
    let target = dir.path().join("opentank");
    let image = Source::Image(dir.path().join("TANKTICS.mds"));
    let mut front = Scripted::answering([Answer::Use(image.clone())]);
    front.fail_movies = true;
    assert!(set_up(&mut front, &[image], &target).is_err());
    assert_eq!(front.told.len(), 1);
    assert!(!holds_game(&target));
}

#[test]
fn a_set_up_into_a_folder_with_settings_keeps_them() {
    let dir = TempDir::new();
    let target = dir.path().join("opentank");
    write(&target.join("opentank.toml"), b"[sound]");
    let image = Source::Image(dir.path().join("TANKTICS.mds"));
    let mut front = Scripted::answering([Answer::Use(image.clone())]);
    assert!(set_up(&mut front, &[image], &target).unwrap());
    assert!(holds_game(&target));
    assert_eq!(std::fs::read(target.join("opentank.toml")).unwrap(), b"[sound]");
}

#[test]
fn a_choice_that_cannot_be_made_is_told() {
    let dir = TempDir::new();
    let target = dir.path().join("opentank");
    let mut front = Scripted::answering([Answer::Choose]);
    front.no_dialog = true;
    assert!(set_up(&mut front, &[], &target).is_err());
    assert_eq!(front.told, ["The game could not be set up: no file dialog opens"]);
    assert!(!target.exists());
}

#[test]
fn a_progress_title_gives_the_stage_and_whole_percent() {
    assert_eq!(
        progress_title(Stage::Unpacking, 0, 0),
        "opentank set-up: unpacking the game 0%"
    );
    assert_eq!(
        progress_title(Stage::Transcoding, 1, 3),
        "opentank set-up: transcoding the movies 33%"
    );
    assert_eq!(
        progress_title(Stage::Downloading, 9, 4),
        "opentank set-up: downloading ffmpeg 100%"
    );
    assert_eq!(
        progress_title(Stage::Unpacking, u64::MAX - 1, u64::MAX),
        "opentank set-up: unpacking the game 99%"
    );
}

#[test]
fn without_ffmpeg_the_movies_are_downloaded_for_or_skipped() {
    let question = plan::movies_question();
    assert_eq!(labels(&question), ["Download ffmpeg", "Skip the movies"]);
    assert_eq!(question.answers[0].1, Movies::Download);
    assert_eq!(question.dismissed(), Some(Movies::Skip));
}

#[test]
fn the_progress_bar_fills_from_the_left() {
    let width = usize::try_from(BAR_WIDTH).unwrap();
    let middle_row = usize::try_from(BAR_HEIGHT / 2).unwrap();
    let row = |picture: &[u8]| -> Vec<[u8; 3]> {
        picture.as_chunks::<3>().0[middle_row * width..(middle_row + 1) * width].to_vec()
    };
    let empty = bar_picture(0, 0);
    assert_eq!(empty.len(), width * usize::try_from(BAR_HEIGHT).unwrap() * 3);
    let half = row(&bar_picture(1, 2));
    let full = row(&bar_picture(5, 5));
    let empty = row(&empty);
    let (edge, inside, filled) = (empty[0], empty[width / 2], full[width / 2]);
    assert_ne!(edge, inside);
    assert_ne!(inside, filled);
    assert_eq!(half[0], edge);
    assert_eq!(half[width / 4], filled);
    assert_eq!(half[width * 3 / 4], inside);
    assert_eq!(full[width - 1], edge);
    assert_eq!(row(&bar_picture(9, 5)), full);
}
