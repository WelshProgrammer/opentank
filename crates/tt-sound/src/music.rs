//! The CD music: which of the disc's audio tracks plays, and how loud.
//!
//! A track number here is the game's own, a [`TrackNumber`], unless it is called the
//! disc's, a [`DiscTrack`].

use tt_formats::era::Era;
use tt_formats::sound::MenuMusic;

use crate::mixer::Frame;

/// A track by the game's own number, which is one below the disc's: the game's 1 to 11 are
/// the disc's audio tracks 2 to 12. A number past 11 counts modulo 12, and 0 plays nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct TrackNumber(pub u8);

impl TrackNumber {
    /// No track (track 0).
    pub const NONE: Self = Self(0);

    /// The disc's track this number plays, or `None` when it plays nothing. Each number plays
    /// the disc's track one above it, because the original looks the game's number up in a
    /// table of the disc's tracks that starts at 0.
    #[must_use]
    pub fn disc_track(self) -> Option<DiscTrack> {
        match self.0 % DISC_TRACKS {
            0 => None,
            number => Some(DiscTrack(number + 1)),
        }
    }
}

/// A track by its number on the disc: 1 is the data track and 2 to 12 are the audio tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DiscTrack(pub u8);

/// The tracks a disc has, the data track included.
const DISC_TRACKS: u8 = 12;

/// The track of the first menus of a run and of a level of no era (the disc's track 2).
const OPENING_TRACK: TrackNumber = TrackNumber(1);

/// The track of every time trial level (the disc's track 11).
const TIME_TRIAL_TRACK: TrackNumber = TrackNumber(10);

/// The track of a level of the first era, the others following in era order (the disc's
/// tracks 7 to 10), and the track of a pause (the disc's track 12).
const FIRST_LEVEL_TRACK: TrackNumber = TrackNumber(6);
const PAUSE_TRACK: TrackNumber = TrackNumber(11);

/// The front end's track for the first era's map, the others following in era order (the
/// disc's tracks 3 to 6), and the track of its menus after the first (the disc's track 12).
const FIRST_ERA_MENU_TRACK: TrackNumber = TrackNumber(2);
const MENU_TRACK: TrackNumber = TrackNumber(11);

/// What the menus' pass raises the CD volume by each time.
const MENU_RISE: u8 = 2;

/// A level's track gives way to the track this much lower when it ends during a pause.
const PAUSED_STEP_DOWN: u8 = 4;

/// The passes between two looks at the drive: the count runs 0 to 20.
const CHECK_EVERY: u32 = 21;

/// What the count of the second restart starts at and goes back to, so the
/// restart acts on one call in 27.
const RESTART_COUNT: i8 = 25;

/// What the pause's track plays below the CD volume by, when the volume is above it.
const PAUSE_TRACK_LOSS: u8 = 5;

/// The loudest a volume goes.
const FULL: u8 = 127;

/// The track the original stores when it opens the sound again, and when it stops
/// every sound.
const REOPENED_TRACK: TrackNumber = TrackNumber(13);

/// What Miles sets the CD line to for each step of a volume, on both channels, out of
/// 65,535.
const LINE_STEP: f32 = 516.0;
const LINE_FULL: f32 = 65_535.0;

/// An audio track that is playing: stereo frames at 44,100 a second.
pub trait Track: std::fmt::Debug {
    /// Fills `frames` from the front with the track's next frames and gives how many it
    /// had. Fewer than asked for is the end of the track.
    fn read(&mut self, frames: &mut [Frame]) -> usize;
}

/// The disc's audio tracks.
pub trait Tracks {
    /// Opens track `number` at its start, or gives `None` when the disc has no such audio
    /// track.
    fn open(&mut self, number: DiscTrack) -> Option<Box<dyn Track>>;
}

/// No tracks: a disc with no audio.
impl Tracks for () {
    fn open(&mut self, _number: DiscTrack) -> Option<Box<dyn Track>> {
        None
    }
}

/// The music's state.
#[derive(Debug)]
pub struct Music {
    /// The music is switched on.
    on: bool,
    /// The music volume.
    volume: u8,
    /// The volume the track plays at, which the original passes to the drive.
    cd_volume: u8,
    /// The track that plays or played last, and the level's own.
    track: TrackNumber,
    level_track: TrackNumber,
    /// The track to start when frames are next asked for.
    to_start: Option<TrackNumber>,
    playing: Option<Box<dyn Track>>,
    /// The pause's track has taken over.
    in_pause: bool,
    /// A jingle has started, and the music fades out under it.
    fading: bool,
    passes: u32,
    /// The track the drive was last told to play, while one has been started since the drive
    /// was last closed.
    started: Option<TrackNumber>,
    /// The count of the second restart, one for the whole run.
    restart_count: i8,
    /// The count the menus' pass adds 1 to.
    menu_passes: u8,
    /// The track the menus' music starts next: 1 the first time in a run and 11 after.
    menu_track: TrackNumber,
}

impl Music {
    /// The music with the music volume at `volume`, with nothing playing. `on` is the
    /// `CD` switch.
    #[must_use]
    pub fn new(on: bool, volume: u8) -> Self {
        Self {
            on,
            volume,
            cd_volume: 0,
            track: TrackNumber::NONE,
            level_track: TrackNumber::NONE,
            to_start: None,
            playing: None,
            in_pause: false,
            fading: false,
            passes: 0,
            started: None,
            restart_count: RESTART_COUNT,
            menu_passes: 0,
            menu_track: OPENING_TRACK,
        }
    }

    /// The track that plays or is about to, and the volume it plays at.
    #[must_use]
    pub fn state(&self) -> (TrackNumber, u8) {
        (self.track, self.cd_volume)
    }

    /// Sets the music volume. A pause sets it to 0, which silences the track, and the end of
    /// the pause sets it back.
    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume;
        if volume == 0 {
            self.cd_volume = 0;
        } else if !self.in_pause {
            self.cd_volume = volume / 2;
        }
    }

    /// Switches the music on or off: off stops the track, and on starts the track that
    /// played last from its start, unless it is none.
    pub fn set_on(&mut self, on: bool) {
        self.on = on;
        if on {
            if self.track != TrackNumber::NONE {
                self.start(self.track);
            }
        } else {
            self.stop();
        }
    }

    /// A jingle has started: from now the CD volume loses 1 on every pass, down to 0. Only the
    /// menus end the fade, and a level's set-up does not.
    ///
    /// The original first drops the volume to 2 when the track is 10, the time trial's, so
    /// that track goes silent in 2 passes. Here it fades as every level's track does.
    pub fn fade_out(&mut self) {
        self.fading = true;
    }

    fn start(&mut self, track: TrackNumber) {
        self.track = track;
        self.playing = None;
        self.to_start = Some(track);
        self.started = Some(track);
    }

    /// Stops the track, as closing the CD does. Nothing plays until a track is started again,
    /// and the second restart has none to start.
    pub fn stop(&mut self) {
        self.playing = None;
        self.to_start = None;
        self.started = None;
    }

    /// Ends the music as stopping every sound does: the track becomes 13 and the CD stops. The
    /// drive keeps the track it was told to play last, which the second restart can start
    /// again.
    pub fn end(&mut self) {
        self.track = REOPENED_TRACK;
        self.playing = None;
        self.to_start = None;
    }

    /// The second restart, which acts on one call in 27, the first at the 27th. When it acts,
    /// a track the drive was told to play that has since stopped starts again from its
    /// start.
    fn restart(&mut self) {
        if self.restart_count >= 0 {
            self.restart_count -= 1;
            return;
        }
        self.restart_count = RESTART_COUNT;
        let stopped = self.playing.is_none() && self.to_start.is_none();
        if let Some(track) = self.started.filter(|_| stopped && self.on) {
            self.to_start = Some(track);
        }
    }

    /// The music as opening the sound again leaves it: the music volume 127, whatever
    /// `AUDIOVOL` says, and the track 13. Nothing starts, and the second restart has no track
    /// to start again.
    pub fn open_again(&mut self) {
        self.volume = FULL;
        self.track = REOPENED_TRACK;
        self.started = None;
    }

    /// The front end's `music`, at the full music volume: tracks 2 to 5 for the eras' maps,
    /// and for the menus track 1 the first time in a run and track 11 every time after.
    pub fn start_menus(&mut self, music: MenuMusic) {
        let track = match music {
            MenuMusic::Era(era) => TrackNumber(FIRST_ERA_MENU_TRACK.0 + era.raw()),
            MenuMusic::Menus => std::mem::replace(&mut self.menu_track, MENU_TRACK),
        };
        self.in_pause = false;
        self.cd_volume = self.volume.min(FULL);
        self.start(track);
    }

    /// The menus' pass: a jingle's fade ends, and the CD volume rises to half the music volume,
    /// then by 2 a pass up to it. The second restart is called once every 256 passes, so a
    /// menu track that has ended stays silent for up to about 138 seconds at 20 ms a pass,
    /// then starts again from its start.
    pub fn menus_pass(&mut self) {
        self.fading = false;
        let volume = self.volume.min(FULL);
        if self.cd_volume < volume / 2 {
            self.cd_volume = volume / 2;
        } else if self.cd_volume < volume {
            self.cd_volume = self.cd_volume.saturating_add(MENU_RISE).min(volume);
        }
        self.menu_passes = self.menu_passes.wrapping_add(1);
        if self.menu_passes == 0 {
            self.restart();
        }
    }

    /// Sets the music up for a level of `era`: the CD volume becomes half the music volume and
    /// the era's track starts, 6 to 9 for the four eras and 1 for a level of none.
    pub fn start_level(&mut self, era: Option<Era>) {
        self.start_level_track(era.map_or(OPENING_TRACK, |era| TrackNumber(FIRST_LEVEL_TRACK.0 + era.raw())));
    }

    /// Sets the music up for a time trial level: track 10 starts at once, at half the music
    /// volume as in the other modes.
    ///
    /// The original sets track 10 at the full music volume and starts nothing, so the track
    /// waits for the next look at the drive, up to 21 passes later.
    pub fn start_time_trial(&mut self) {
        self.start_level_track(TIME_TRIAL_TRACK);
    }

    fn start_level_track(&mut self, track: TrackNumber) {
        self.level_track = track;
        self.in_pause = false;
        self.passes = 0;
        self.cd_volume = self.volume / 2;
        self.start(track);
    }

    /// One pass of the level loop.
    ///
    /// Every 21 passes the drive is checked. A track that has stopped starts again from its
    /// start, track 1 becoming 11, and during a pause tracks 6 to 9 give way to 2 to 5 and any
    /// other to 11. A check that finds a track playing, or starts one, then calls the second
    /// restart, which finds nothing stopped. On the 27th paused pass (`pause_begins`) track 11
    /// takes over at volume 0 and rises by 1 a pass to the music volume. After the pause the
    /// volume falls by 1 a pass, and at 0 the level's track starts again at half the music
    /// volume. While a jingle's fade lasts the volume loses 1 more each pass.
    pub fn pass(&mut self, paused: bool, pause_begins: bool) {
        if self.fading {
            self.cd_volume = self.cd_volume.saturating_sub(1);
        }
        if pause_begins {
            self.in_pause = true;
            self.cd_volume = 0;
            self.start(PAUSE_TRACK);
        } else if self.in_pause && paused {
            self.cd_volume = self.cd_volume.saturating_add(1).min(self.volume);
        } else if self.in_pause {
            self.cd_volume = self.cd_volume.saturating_sub(1);
            if self.cd_volume == 0 {
                self.in_pause = false;
                self.cd_volume = self.volume / 2;
                self.start(self.level_track);
            }
        }
        self.passes = self.passes.wrapping_add(1);
        let stopped = self.playing.is_none() && self.to_start.is_none();
        if !self.passes.is_multiple_of(CHECK_EVERY) {
            return;
        }
        if stopped && self.track != TrackNumber::NONE {
            let level_tracks = FIRST_LEVEL_TRACK.0..FIRST_LEVEL_TRACK.0 + PAUSED_STEP_DOWN;
            let next = match self.track {
                track if paused && level_tracks.contains(&track.0) => TrackNumber(track.0 - PAUSED_STEP_DOWN),
                _ if paused => PAUSE_TRACK,
                OPENING_TRACK => PAUSE_TRACK,
                track => track,
            };
            self.start(next);
            self.restart();
        } else if !stopped {
            self.restart();
        }
    }

    /// The volume the track is heard at: the CD volume, less 5 while track 11 plays when
    /// it is above 5.
    fn heard_volume(&self) -> u8 {
        let quieter = self.track == PAUSE_TRACK && self.cd_volume > PAUSE_TRACK_LOSS;
        let volume = if quieter {
            self.cd_volume - PAUSE_TRACK_LOSS
        } else {
            self.cd_volume
        };
        volume.min(FULL)
    }

    /// Fills `frames` with the track's next frames at its volume v, as Miles sets the CD line:
    /// v × 516 out of 65,535 of full scale. Silence where there is no track. A track that is
    /// due to start is opened from `tracks` first.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a sample times a share of at most 1 is within a sample's range"
    )]
    pub fn fill(&mut self, frames: &mut [Frame], tracks: &mut dyn Tracks) {
        frames.fill([0; 2]);
        if !self.on {
            self.to_start = None;
            return;
        }
        if let Some(track) = self.to_start.take() {
            self.playing = track.disc_track().and_then(|number| tracks.open(number));
        }
        let Some(playing) = &mut self.playing else {
            return;
        };
        let read = playing.read(frames);
        if read < frames.len() {
            self.playing = None;
        }
        let share = f32::from(self.heard_volume()) * LINE_STEP / LINE_FULL;
        for frame in &mut frames[..read] {
            *frame = frame.map(|sample| (f32::from(sample) * share).round() as i16);
        }
    }
}

#[cfg(test)]
mod tests;
