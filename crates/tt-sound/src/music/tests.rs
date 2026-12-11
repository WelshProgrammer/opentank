use super::*;

/// A track of `left` frames, each holding the track's number times 100.
#[derive(Debug)]
struct Short {
    number: u8,
    left: usize,
}

impl Track for Short {
    fn read(&mut self, frames: &mut [Frame]) -> usize {
        let read = self.left.min(frames.len());
        frames[..read].fill([i16::from(self.number) * 100; 2]);
        self.left -= read;
        read
    }
}

/// A disc whose audio tracks 2 to 12 are 6 frames long, which notes the disc's number of
/// each track opened.
#[derive(Default)]
struct Disc(Vec<u8>);

impl Tracks for Disc {
    fn open(&mut self, number: DiscTrack) -> Option<Box<dyn Track>> {
        let number = number.0;
        self.0.push(number);
        let track = Short { number, left: 6 };
        (2..=12)
            .contains(&number)
            .then(|| Box::new(track) as Box<dyn Track>)
    }
}

fn heard(music: &mut Music, disc: &mut Disc, frames: usize) -> Vec<i16> {
    let mut out = vec![[1; 2]; frames];
    music.fill(&mut out, disc);
    out.iter().map(|frame| frame[0]).collect()
}

#[test]
fn a_levels_track_is_its_eras_at_half_the_music_volume_and_starts_again_when_it_ends() {
    let (mut music, mut disc) = (Music::new(true, 75), Disc::default());
    assert_eq!(heard(&mut music, &mut disc, 2), [0, 0], "nothing before a level");
    music.start_level(Some(Era::Modern));
    assert_eq!(music.state(), (TrackNumber(8), 37));
    let scaled = 262;
    assert_eq!(
        heard(&mut music, &mut disc, 4),
        [scaled; 4],
        "900 at 37 × 516 of 65,535"
    );
    assert_eq!(
        heard(&mut music, &mut disc, 4),
        [scaled, scaled, 0, 0],
        "the track ends"
    );
    for _ in 0..20 {
        music.pass(false, false);
    }
    assert_eq!(disc.0, [9], "the disc's track is one above the game's");
    assert_eq!(
        heard(&mut music, &mut disc, 1),
        [0],
        "the drive is looked at every 21 passes"
    );
    music.pass(false, false);
    assert_eq!(heard(&mut music, &mut disc, 1), [scaled]);
    assert_eq!(disc.0, [9, 9]);
}

#[test]
fn the_music_fades_out_under_a_jingle_and_stays_silent() {
    let (mut music, mut disc) = (Music::new(true, 75), Disc::default());
    music.start_level(Some(Era::Medieval));
    music.fade_out();
    assert_eq!(
        music.state(),
        (TrackNumber(7), 37),
        "the fade starts on the next pass"
    );
    let volumes: Vec<u8> = (0..39)
        .map(|_| {
            music.pass(false, false);
            music.state().1
        })
        .collect();
    assert_eq!(volumes[..3], [36, 35, 34]);
    assert_eq!(volumes[35..], [1, 0, 0, 0]);
    heard(&mut music, &mut disc, 8);
    for _ in 0..21 {
        music.pass(false, false);
    }
    assert_eq!(
        heard(&mut music, &mut disc, 2),
        [0, 0],
        "the track that starts again is silent"
    );
}

#[test]
fn a_level_of_no_era_has_track_1_which_gives_way_to_track_11() {
    let (mut music, mut disc) = (Music::new(true, 100), Disc::default());
    music.start_level(None);
    assert_eq!(music.state(), (TrackNumber(1), 50));
    assert_eq!(
        heard(&mut music, &mut disc, 8)[..7],
        [79, 79, 79, 79, 79, 79, 0],
        "200 at 50 × 516 of 65,535, to the track's end"
    );
    for _ in 0..21 {
        music.pass(false, false);
    }
    assert_eq!(
        heard(&mut music, &mut disc, 1),
        [425],
        "track 11 plays 5 below the volume of 50: 1,200 at 45 × 516 of 65,535"
    );
    assert_eq!(disc.0, [2, 12]);

    let (mut off, mut disc) = (Music::new(false, 100), Disc::default());
    off.start_level(Some(Era::StoneAge));
    assert_eq!(heard(&mut off, &mut disc, 2), [0, 0]);
    assert_eq!(disc.0, [], "the music is switched off");
}

#[test]
fn a_pause_is_silent_and_a_long_one_starts_the_levels_track_again() {
    let (mut music, mut disc) = (Music::new(true, 75), Disc::default());
    music.start_level(Some(Era::Future));
    music.set_volume(0);
    assert_eq!(music.state(), (TrackNumber(9), 0));
    assert_eq!(heard(&mut music, &mut disc, 2), [0, 0]);
    music.pass(true, false);
    music.set_volume(75);
    assert_eq!(
        music.state(),
        (TrackNumber(9), 37),
        "a short pause leaves the track where it was"
    );
    assert_ne!(heard(&mut music, &mut disc, 1), [0]);

    music.set_volume(0);
    music.pass(true, true);
    assert_eq!(music.state(), (TrackNumber(11), 0), "the 27th paused pass");
    music.pass(true, false);
    assert_eq!(
        music.state(),
        (TrackNumber(11), 0),
        "it rises to a music volume of 0"
    );
    assert_eq!(heard(&mut music, &mut disc, 7), [0; 7]);
    for _ in 0..40 {
        music.pass(true, false);
    }
    heard(&mut music, &mut disc, 1);
    assert_eq!(
        disc.0,
        [10, 12, 12],
        "any track but a level's gives way to 11 in a pause"
    );

    music.set_volume(75);
    assert_eq!(music.state(), (TrackNumber(11), 0));
    music.pass(false, false);
    assert_eq!(
        music.state(),
        (TrackNumber(9), 37),
        "at 0 the level's track starts again"
    );
    assert_eq!(heard(&mut music, &mut disc, 1).len(), 1);
    assert_eq!(disc.0.last(), Some(&10));
}

#[test]
fn a_levels_track_that_ends_in_a_pause_gives_way_to_the_track_four_below() {
    let (mut music, mut disc) = (Music::new(true, 75), Disc::default());
    music.start_level(Some(Era::Medieval));
    heard(&mut music, &mut disc, 8);
    music.set_volume(0);
    for _ in 0..21 {
        music.pass(true, false);
    }
    heard(&mut music, &mut disc, 1);
    assert_eq!(disc.0, [8, 4]);
}

#[test]
fn the_menus_music_is_track_1_the_first_time_and_track_11_after_at_the_full_volume() {
    let mut music = Music::new(true, 75);
    music.start_menus(MenuMusic::Menus);
    assert_eq!(music.state(), (TrackNumber(1), 75));
    music.start_menus(MenuMusic::Era(Era::Modern));
    assert_eq!(music.state(), (TrackNumber(4), 75));
    music.start_menus(MenuMusic::Menus);
    assert_eq!(music.state(), (TrackNumber(11), 75));
    music.set_volume(0);
    music.set_volume(75);
    music.fade_out();
    music.menus_pass();
    assert_eq!(music.state().1, 39, "half the volume, then 2 a pass");
    (0..20).for_each(|_| music.menus_pass());
    assert_eq!(music.state().1, 75);
}

#[test]
fn the_time_trials_track_starts_at_once() {
    let (mut music, mut disc) = (Music::new(true, 75), Disc::default());
    music.start_time_trial();
    assert_eq!(
        heard(&mut music, &mut disc, 1),
        [320],
        "1,100 at 37 × 516 of 65,535"
    );
    assert_eq!(disc.0, [11], "no wait for the look at the drive");
}

#[test]
fn the_time_trials_track_plays_at_half_the_music_volume() {
    let mut music = Music::new(true, 100);
    music.start_time_trial();
    assert_eq!(music.state(), (TrackNumber(10), 50));
    music.start_level(Some(Era::StoneAge));
    assert_eq!(music.state(), (TrackNumber(6), 50), "as the other modes' tracks");
}

#[test]
fn the_time_trials_track_fades_under_a_jingle_as_the_others_do() {
    let mut music = Music::new(true, 75);
    music.start_time_trial();
    music.fade_out();
    assert_eq!(music.state(), (TrackNumber(10), 37), "no drop to 2");
    music.pass(false, false);
    assert_eq!(music.state(), (TrackNumber(10), 36));
}

#[test]
fn a_menu_track_that_ends_starts_again_on_the_27th_wrap_of_the_menus_count() {
    let (mut music, mut disc) = (Music::new(true, 75), Disc::default());
    music.start_menus(MenuMusic::Era(Era::Modern));
    heard(&mut music, &mut disc, 8);
    for _ in 0..27 * 256 - 1 {
        music.menus_pass();
    }
    heard(&mut music, &mut disc, 1);
    assert_eq!(disc.0, [5], "26 calls of the second restart do nothing");
    music.menus_pass();
    heard(&mut music, &mut disc, 1);
    assert_eq!(disc.0, [5, 5], "the 27th starts the track again");

    let (mut music, mut disc) = (Music::new(true, 75), Disc::default());
    music.start_menus(MenuMusic::Era(Era::Modern));
    music.end();
    for _ in 0..27 * 256 {
        music.menus_pass();
    }
    heard(&mut music, &mut disc, 1);
    assert_eq!(
        disc.0,
        [5],
        "stopping every sound leaves the drive its track, which starts again"
    );

    let (mut music, mut disc) = (Music::new(true, 75), Disc::default());
    music.start_menus(MenuMusic::Era(Era::Modern));
    music.stop();
    for _ in 0..27 * 256 {
        music.menus_pass();
    }
    heard(&mut music, &mut disc, 1);
    assert!(disc.0.is_empty(), "a closed drive has no track to start again");
}

#[test]
fn a_game_track_plays_the_disc_track_one_above_it() {
    let disc_tracks = [0, 1, 6, 11, 12, 13].map(|number| TrackNumber(number).disc_track());
    assert_eq!(
        disc_tracks,
        [
            None,
            Some(DiscTrack(2)),
            Some(DiscTrack(7)),
            Some(DiscTrack(12)),
            None,
            Some(DiscTrack(2)),
        ],
        "0 and 12 play nothing, and 13 counts as 1"
    );
}
