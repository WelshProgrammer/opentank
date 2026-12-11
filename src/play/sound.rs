//! The sound of the game: the level's sounds mixed and queued on the speaker, with
//! the music read from the unpacked tracks.

use std::fs::File;
use std::path::PathBuf;
use std::time::Duration;

use claxon::FlacReader;
use tt_formats::Fixed;
use tt_formats::era::Era;
use tt_formats::kali::Pack;
use tt_formats::sound::{FrontSound, MenuMusic};
use tt_formats::trig::TrigTable;
use tt_platform::{Platform, Speaker};
use tt_sound::{Banks, DiscTrack, Frame, Settings, Sounds, StreamFile, Streams, Track, Tracks, Wave};
use tt_world::{Warning, World};

use crate::data::Data;

/// The frames kept queued on the speaker, 150 milliseconds of them: more than the longest
/// a pass of the loop takes between two top-ups.
const LEAD: usize = 6_615;

const _: () = assert!(
    Speaker::RATE == Sounds::RATE,
    "the speaker plays the mixer's frames as they are"
);

/// Microseconds in a second.
const MICROSECONDS: u64 = 1_000_000;

/// The shape every audio track of the disc has.
const TRACK_CHANNELS: u32 = 2;
const TRACK_BITS: u32 = 16;

/// SDL's audio drivers that play to no device, which it uses only when named.
const SILENT_DRIVERS: [&str; 2] = ["dummy", "disk"];

/// The warning for a speaker that did not open with `error`, given `drivers`, the audio
/// drivers of this build of SDL: whether the build has no sound backend, its backends found
/// no device, or something else failed.
fn no_sound(error: &tt_platform::Error, drivers: &[String]) -> String {
    let backends: Vec<&str> = drivers
        .iter()
        .map(String::as_str)
        .filter(|driver| !SILENT_DRIVERS.contains(driver))
        .collect();
    let listed = if drivers.is_empty() {
        "none".to_owned()
    } else {
        drivers.join(", ")
    };
    match error {
        tt_platform::Error::NoSoundDevice(_) if backends.is_empty() => format!(
            "no sound: this build of SDL has no sound backend (audio drivers: {listed}), so the \
             fault is in the build: get a build that has one, or build it with the sound \
             development packages installed ({error})"
        ),
        tt_platform::Error::NoSoundDevice(_) => format!(
            "no sound: none of SDL's sound backends found a device ({}): check the playback \
             device and the sound server, or set SDL_AUDIODRIVER to one of them ({error})",
            backends.join(", ")
        ),
        _ => format!("no sound: {error} (audio drivers: {listed})"),
    }
}

/// One of the unpacked audio tracks, decoded a block at a time.
struct FlacTrack {
    reader: FlacReader<File>,
    block: Vec<Frame>,
    next: usize,
    spare: Vec<i32>,
}

impl std::fmt::Debug for FlacTrack {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FlacTrack")
            .field("next", &self.next)
            .finish_non_exhaustive()
    }
}

impl FlacTrack {
    /// Decodes the next block. `false` at the end of the track, and for a block that
    /// does not decode, which ends the track with a warning.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a track's samples are 16 bits wide"
    )]
    fn refill(&mut self) -> bool {
        let spare = std::mem::take(&mut self.spare);
        match self.reader.blocks().read_next_or_eof(spare) {
            Ok(Some(block)) => {
                self.block.clear();
                let frames = block.stereo_samples();
                self.block
                    .extend(frames.map(|(left, right)| [left as i16, right as i16]));
                self.spare = block.into_buffer();
                self.next = 0;
                true
            }
            Ok(None) => false,
            Err(error) => {
                tracing::warn!("an audio track ends early: {error}");
                false
            }
        }
    }
}

impl Track for FlacTrack {
    fn read(&mut self, frames: &mut [Frame]) -> usize {
        let mut filled = 0;
        while filled < frames.len() {
            if self.next == self.block.len() && !self.refill() {
                break;
            }
            let ready = &self.block[self.next..];
            let count = ready.len().min(frames.len() - filled);
            frames[filled..filled + count].copy_from_slice(&ready[..count]);
            filled += count;
            self.next += count;
        }
        filled
    }
}

/// The unpacked audio tracks of the disc.
#[derive(Debug)]
struct Disc {
    data: PathBuf,
}

/// The unpacked WAV files the game streams.
#[derive(Debug)]
struct Waves {
    folder: PathBuf,
}

impl Streams for Waves {
    fn open(&mut self, file: StreamFile) -> Option<Wave> {
        let path = self.folder.join(file.name());
        let read = std::fs::read(&path).map_err(|error| error.to_string());
        let wave = read.and_then(|bytes| Wave::parse(&bytes).map_err(|error| error.to_string()));
        wave.inspect_err(|error| tracing::warn!(path = %path.display(), "a sound is left out: {error}"))
            .ok()
    }
}

impl Tracks for Disc {
    fn open(&mut self, number: DiscTrack) -> Option<Box<dyn Track>> {
        let path = self.data.join(tt_assets::track_path(number.0));
        let reader = match FlacReader::open(&path) {
            Ok(reader) => reader,
            Err(error) => {
                tracing::warn!(path = %path.display(), "no music: {error}");
                return None;
            }
        };
        let info = reader.streaminfo();
        let shape = (info.channels, info.bits_per_sample, info.sample_rate);
        if shape != (TRACK_CHANNELS, TRACK_BITS, Sounds::RATE) {
            tracing::warn!(path = %path.display(), "no music: the file is not a track of the disc");
            return None;
        }
        Some(Box::new(FlacTrack {
            reader,
            block: Vec::new(),
            next: 0,
            spare: Vec::new(),
        }))
    }
}

/// The level's sound and where it goes.
#[derive(Debug)]
pub struct Audio {
    sounds: Sounds,
    speaker: Option<Speaker>,
    disc: Disc,
    waves: Waves,
    frames: Vec<Frame>,
    movie: Option<MovieSound>,
}

/// A movie's sound, mixed over everything else at its full volume.
#[derive(Debug)]
struct MovieSound {
    frames: Vec<Frame>,
    rate: u32,
    fed: u64,
}

impl MovieSound {
    /// Adds the movie's frames that fall in the next `frames.len()` of the speaker's to
    /// `frames`, taking the nearest of its own for each.
    fn mix(&mut self, frames: &mut [Frame]) {
        let speaker = u64::from(Sounds::RATE);
        for (offset, frame) in (0_u64..).zip(frames.iter_mut()) {
            let at = (self.fed + offset) * u64::from(self.rate) / speaker;
            let Some(own) = usize::try_from(at).ok().and_then(|at| self.frames.get(at)) else {
                break;
            };
            for (sample, add) in frame.iter_mut().zip(own) {
                *sample = sample.saturating_add(*add);
            }
        }
        self.fed += u64::try_from(frames.len()).unwrap_or(u64::MAX);
    }
}

impl Audio {
    /// Starts the sound of a game with the banks of `pack`, the front end's among them, and
    /// `settings`, the sound settings of `opentank.toml`, on the default playback device.
    /// A game with no banks or no device still runs, with a warning, and with no device it is
    /// silent.
    pub fn open(platform: &Platform, data: &Data, pack: &Pack<'_>, settings: Settings) -> Self {
        let banks = Banks::read(pack).unwrap_or_else(|error| {
            tracing::warn!("no sound effects: {error}");
            Banks::default()
        });
        tracing::info!("sound: {settings:?}");
        let speaker = platform
            .open_speaker()
            .inspect(|speaker| {
                if let Some(driver) = speaker.driver() {
                    tracing::info!("sound driver: {driver}");
                }
            })
            .inspect_err(|error| tracing::warn!("{}", no_sound(error, &tt_platform::audio_drivers())))
            .ok();
        let mut sounds = Sounds::new(banks, settings);
        match Banks::read_front_end(pack) {
            Ok(clips) => sounds.set_front_end(clips),
            Err(error) => tracing::warn!("no front end sounds: {error}"),
        }
        Self {
            sounds,
            speaker,
            disc: Disc { data: data.folder() },
            waves: Waves {
                folder: data.audio_folder(),
            },
            frames: Vec::new(),
            movie: None,
        }
    }

    /// Starts a movie's sound: `frames` at `rate` frames a second, in place of any movie's
    /// sound before.
    pub fn start_movie(&mut self, frames: Vec<Frame>, rate: u32) {
        self.movie = Some(MovieSound { frames, rate, fed: 0 });
    }

    /// Stops the movie's sound.
    pub fn stop_movie(&mut self) {
        self.movie = None;
    }

    /// How much of the movie's sound the speaker has played, by the frames given to it less
    /// those still queued. `None` with no movie sound or no speaker.
    pub fn movie_clock(&self) -> Option<Duration> {
        let (movie, speaker) = (self.movie.as_ref()?, self.speaker.as_ref()?);
        let queued = u64::try_from(speaker.queued().ok()?).ok()?;
        let played = movie.fed.saturating_sub(queued);
        Some(Duration::from_micros(
            played * MICROSECONDS / u64::from(Sounds::RATE),
        ))
    }

    /// The sound's part of a level's set-up, for a level of `era`, of the time trial when
    /// `time_trial` is set.
    pub fn start_level(&mut self, era: Era, time_trial: bool) {
        if time_trial {
            self.sounds.start_time_trial(Some(era));
        } else {
            self.sounds.start_level(Some(era));
        }
    }

    /// Plays front end sound `sound`.
    pub fn front_end(&mut self, sound: FrontSound) {
        self.sounds.front_end(sound);
    }

    /// Shuts the game's sound down for an era movie: everything but a movie's own sound
    /// stops, and nothing starts again until asked for.
    pub fn shut_down(&mut self) {
        self.sounds.shut_down();
    }

    /// Stops every sound but a stream at once, as at a level's end and the game's shutdown.
    pub fn stop_every_sound(&mut self) {
        self.sounds.stop_every_sound();
    }

    /// Opens the game's sound again after an era movie, louder until the settings are
    /// applied again.
    pub fn open_again(&mut self) {
        self.sounds.open_again();
    }

    /// Plays front end sound `sound` unless the front end channel is playing.
    pub fn front_end_unless_playing(&mut self, sound: FrontSound) {
        if !self.sounds.is_front_end_playing() {
            self.sounds.front_end(sound);
        }
    }

    /// Starts the front end's `music`.
    pub fn start_menu_music(&mut self, music: MenuMusic) {
        self.sounds.start_menu_music(music);
    }

    /// The menus' pass for the sound.
    pub fn menus_pass(&mut self) {
        self.sounds.menus_pass();
    }

    /// The music volume becomes `volume`.
    pub fn set_music_volume(&mut self, volume: u8) {
        self.sounds.set_music_volume(volume);
    }

    /// The effects volume becomes `volume`.
    pub fn set_effects_volume(&mut self, volume: u8) {
        self.sounds.set_effects_volume(volume);
    }

    /// The music's state.
    #[cfg(test)]
    pub fn music(&self) -> &tt_sound::Music {
        self.sounds.music()
    }

    /// Whether a front end sound is playing on the channel the front end plays on now.
    #[cfg(test)]
    pub fn is_front_end_playing(&self) -> bool {
        self.sounds.is_front_end_playing()
    }

    /// The level's sound held while the options screen is open over it, or let go: see
    /// [`tt_sound::Sounds::hold_level`].
    pub fn hold_level(&mut self, held: bool) {
        self.sounds.hold_level(held);
    }

    /// The music is switched on or off.
    pub fn set_music(&mut self, on: bool) {
        self.sounds.set_music(on);
    }

    /// The effects are switched on or off.
    pub fn set_effects(&mut self, on: bool) {
        self.sounds.set_effects(on);
    }

    /// The sound settings as they stand.
    pub fn settings(&self) -> Settings {
        self.sounds.settings()
    }

    /// Whether a spoken message is still playing. With no speaker nothing takes the frames,
    /// so nothing is ever speaking.
    pub fn is_speaking(&self) -> bool {
        self.speaker.is_some() && self.sounds.is_speaking()
    }

    /// Whether a stream is still playing, which the level's end waits for. With no
    /// speaker nothing takes the frames, so none ever is.
    pub fn is_stream_playing(&self) -> bool {
        self.speaker.is_some() && self.sounds.is_stream_playing()
    }

    /// The sound's part of a pause and of its end.
    pub fn pause(&mut self) {
        self.sounds.pause();
    }

    pub fn restore(&mut self) {
        self.sounds.restore();
    }

    /// The effects heard again at the settings' volume, the music left as it is.
    pub fn hear_effects(&mut self) {
        self.sounds.hear_effects();
    }

    /// One pass of the level loop for the sound, heard from `listener`.
    pub fn pass(&mut self, world: (&World, &TrigTable), listener: Option<(Fixed, Fixed)>, paused: bool) {
        self.sounds.pass(world, listener, paused);
    }

    /// A warning of the part-o-matic watch, on the speech channel.
    pub fn warn(&mut self, warning: Warning) {
        self.sounds.warn(warning);
    }

    /// The click of a message typing itself out.
    pub fn click(&mut self) {
        self.sounds.click();
    }

    /// Tops the speaker up to 150 milliseconds of frames. A speaker that fails is dropped
    /// with a warning.
    pub fn feed(&mut self) {
        let Some(speaker) = &mut self.speaker else {
            return;
        };
        let fed = speaker.queued().and_then(|queued| {
            self.frames.resize(LEAD.saturating_sub(queued), [0; 2]);
            self.sounds
                .fill(&mut self.frames, &mut self.disc, &mut self.waves);
            if let Some(movie) = &mut self.movie {
                movie.mix(&mut self.frames);
            }
            speaker.queue(&self.frames)
        });
        if let Err(error) = fed {
            tracing::warn!("the sound stops: {error}");
            self.speaker = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tt_sound::Clip;

    fn names(drivers: &[&str]) -> Vec<String> {
        drivers.iter().map(|&driver| driver.to_owned()).collect()
    }

    #[test]
    fn a_build_with_no_sound_backend_is_blamed_for_the_silence() {
        let error = tt_platform::Error::NoSoundDevice("No available audio device".to_owned());
        let expected = "no sound: this build of SDL has no sound backend (audio drivers: dummy, \
                        disk), so the fault is in the build: get a build that has one, or build \
                        it with the sound development packages installed (SDL: No available \
                        audio device)";
        assert_eq!(no_sound(&error, &names(&["dummy", "disk"])), expected);
        assert!(
            no_sound(&error, &[])
                .starts_with("no sound: this build of SDL has no sound backend (audio drivers: none), so")
        );
    }

    #[test]
    fn backends_that_found_no_device_are_named_with_the_way_to_pick_one() {
        let error = tt_platform::Error::NoSoundDevice("Couldn't connect".to_owned());
        let drivers = names(&["pipewire", "pulseaudio", "alsa", "disk", "dummy"]);
        assert_eq!(
            no_sound(&error, &drivers),
            "no sound: none of SDL's sound backends found a device (pipewire, pulseaudio, alsa): \
             check the playback device and the sound server, or set SDL_AUDIODRIVER to one of \
             them (SDL: Couldn't connect)"
        );
    }

    #[test]
    fn any_other_failure_keeps_sdls_text_and_lists_the_drivers() {
        let error = tt_platform::Error::Sdl("Parameter 'stream' is invalid".to_owned());
        assert_eq!(
            no_sound(&error, &names(&["wasapi", "dummy"])),
            "no sound: SDL: Parameter 'stream' is invalid (audio drivers: wasapi, dummy)"
        );
        assert_eq!(
            no_sound(&error, &[]),
            "no sound: SDL: Parameter 'stream' is invalid (audio drivers: none)"
        );
    }

    #[test]
    fn a_movies_sound_is_added_at_its_own_rate_and_carries_on_between_fills() {
        let mut movie = MovieSound {
            frames: vec![[100, -100], [i16::MAX, 7]],
            rate: 22_050,
            fed: 0,
        };
        let mut frames = [[1, 1]; 3];
        movie.mix(&mut frames);
        assert_eq!(frames, [[101, -99], [101, -99], [i16::MAX, 8]]);
        let mut frames = [[0, 0]; 3];
        movie.mix(&mut frames);
        assert_eq!(frames, [[i16::MAX, 7], [0, 0], [0, 0]]);
        assert_eq!(movie.fed, 6);
    }

    #[test]
    fn with_no_speaker_nothing_is_speaking_however_long_ago_it_started() {
        let clip = Clip {
            rate: 8_000,
            data: [0; 8].into(),
        };
        let banks = Banks::of(vec![vec![clip; 100]; 5]);
        let mut audio = Audio {
            sounds: Sounds::new(banks, Settings::default()),
            speaker: None,
            disc: Disc { data: PathBuf::new() },
            waves: Waves {
                folder: PathBuf::new(),
            },
            frames: Vec::new(),
            movie: None,
        };
        audio.click();
        audio.feed();
        assert!(audio.sounds.is_speaking(), "the mixer never moved on");
        assert!(!audio.is_speaking());
    }
}
