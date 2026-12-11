//! The sound of a level: which samples play, how loud and to which side, the music, and
//! the mixer that makes stereo frames of them.
//!
//! The world lists the samples it starts in a step and knows nothing of this crate.
//! [`Sounds::pass`] takes that list once a pass of the level loop, as the original's sound
//! routine runs once a pass, and [`Sounds::fill`] gives the frames to play. Nothing here
//! touches a sound card.

mod bank;
mod loops;
mod mixer;
mod music;
mod offers;
mod rand;
mod settings;
mod single;
mod stream;

use tt_formats::Fixed;
use tt_formats::era::Era;
use tt_formats::sound::{FrontSound, MenuMusic};
use tt_formats::trig::TrigTable;
use tt_world::sound::{Bank, Sample, Sound};
use tt_world::{LOCAL_PLAYER, Player, Warning, World};

pub use bank::{Banks, Clip, Error};
pub use loops::{Looped, Loops, Wanted};
pub use mixer::{Channel, Frame, Mixer, Play, gains};
pub use music::{DiscTrack, Music, Track, TrackNumber, Tracks};
pub use offers::{Engines, engine_rate};
pub use rand::Rand;
pub use settings::Settings;
pub use single::{Output, Singles};
pub use stream::{StreamFile, Streams, Wave, WaveError};

/// The pan of a spoken message, and the loudest a volume goes.
const SPEECH_PAN: u8 = 64;
const FULL: u8 = 127;

/// The volume of the watch's warnings.
const WARNING_VOLUME: u8 = 100;

/// The samples a message being typed clicks with, for an even first draw and an odd one,
/// and the rate and volume a click starts from.
const CLICKS: [Sample; 2] = [Sample::TYPEWRITER_B, Sample::TYPEWRITER_A];
const CLICK_RATE: u32 = 21_000;
const CLICK_RATE_SPREAD: u32 = 1_000;
const CLICK_VOLUME: u32 = 80;
const CLICK_VOLUME_SPREAD: u32 = 25;

/// The stream volume of `PRTHEAL.WAV`.
const HEAL_VOLUME: u8 = 100;

/// The three front end samples that may play in a hover's place, the hovers before one
/// may, the volume they play at and the chance of one, 1 in 75.
const SWAPS: [FrontSound; 3] = [FrontSound::Sample4, FrontSound::Sample5, FrontSound::Sample6];
const SURE_HOVERS: u8 = 50;
const FRONT_END_VOLUME: u8 = 100;
const SWAP_CHANCE: u32 = 75;

/// The master volume a new Miles driver starts at.
const FULL_MASTER: u8 = 127;

/// Everything that sounds in a level.
#[derive(Debug)]
pub struct Sounds {
    banks: Banks,
    settings: Settings,
    mixer: Mixer,
    rand: Rand,
    singles: Singles,
    loops: Loops,
    engines: Engines,
    music: Music,
    /// The level's era, as the original stores it when a level of an era starts.
    era: Era,
    /// Keeps a second jingle from starting while a stream plays. A pass that finds no stream
    /// playing clears it, and the original closes the stream at that point too.
    guard: bool,
    /// Whether the pass before found a winner: the original asks for the jingle only while
    /// there is none yet.
    had_winner: bool,
    /// The streams to start when frames are next asked for, each with its volume.
    to_start: Vec<(StreamFile, u8)>,
    /// The front end's bank, then the hovers left that always play the hover sound, and
    /// whether a sample that took a hover's place holds the channel.
    front_end: Vec<Clip>,
    sure_hovers: u8,
    holding_back: bool,
}

impl Sounds {
    /// The frames a second [`Sounds::fill`] makes: the rate of the disc's audio tracks.
    pub const RATE: u32 = 44_100;

    /// The sound of a game with the samples of `banks` and its sound `settings`. Only the
    /// shared bank counts as loaded until a level loads its era's. The random numbers start as
    /// the program's do and run on across levels.
    #[must_use]
    pub fn new(mut banks: Banks, settings: Settings) -> Self {
        banks.speech_only();
        let mut mixer = Mixer::new(Self::RATE);
        mixer.set_master(settings.master());
        Self {
            banks,
            settings,
            mixer,
            rand: Rand::default(),
            singles: Singles::default(),
            loops: Loops::default(),
            engines: Engines::default(),
            music: Music::new(settings.music, settings.music_level()),
            era: Era::StoneAge,
            guard: false,
            had_winner: false,
            to_start: Vec::new(),
            front_end: Vec::new(),
            sure_hovers: SURE_HOVERS,
            holding_back: false,
        }
    }

    /// The front end's bank, `clips`.
    pub fn set_front_end(&mut self, clips: Vec<Clip>) {
        self.front_end = clips;
    }

    /// Plays front end sound `sound` at its own rate, volume 100 and pan 64, in place of what
    /// the speech channel plays, or the menu channel while the level is held
    /// ([`Sounds::hold_level`]). Nothing plays with the effects off, or while a sample that
    /// took a hover's place is still playing.
    ///
    /// The first 50 hovers play [`FrontSound::Hover`]. After that, a draw that is a multiple
    /// of 75 swaps it for [`FrontSound::Sample4`], `Sample5` or `Sample6`, picked by a second
    /// draw modulo 3.
    pub fn front_end(&mut self, sound: FrontSound) {
        if !self.settings.effects {
            return;
        }
        let channel = self.front_end_channel();
        if self.holding_back {
            if self.mixer.is_playing(channel) {
                return;
            }
            self.holding_back = false;
        }
        let sample = if sound != FrontSound::Hover {
            sound
        } else if self.sure_hovers > 0 {
            self.sure_hovers -= 1;
            FrontSound::Hover
        } else if self.rand.draw().is_multiple_of(SWAP_CHANCE) {
            self.holding_back = true;
            let swap = usize::try_from(self.rand.draw()).unwrap_or(0) % SWAPS.len();
            SWAPS[swap]
        } else {
            FrontSound::Hover
        };
        let Some(clip) = self.front_end.get(usize::from(sample.raw())) else {
            return;
        };
        let play = Play {
            rate: clip.rate,
            volume: FRONT_END_VOLUME,
            pan: SPEECH_PAN,
        };
        self.mixer.start(channel, &clip.data, play);
    }

    /// Whether the front end's channel is playing.
    #[must_use]
    pub fn is_front_end_playing(&self) -> bool {
        self.mixer.is_playing(self.front_end_channel())
    }

    /// The channel the front end's sounds play on: the speech's, or the menu's while the
    /// level is held.
    fn front_end_channel(&self) -> Channel {
        if self.mixer.is_held() {
            Channel::Menu
        } else {
            Channel::Speech
        }
    }

    /// Holds the level's sound while the options screen is open over it, or lets it go. Held,
    /// every channel (speech and streams included) stays where it was and is silent, and no
    /// stream starts. The front end's sounds play on a channel of their own, so the level finds
    /// the sound as it left it. The music plays on.
    pub fn hold_level(&mut self, held: bool) {
        self.mixer.hold(held);
    }

    /// The settings as they stand, with any volume the front end changed.
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.settings
    }

    /// The music volume becomes `volume`.
    pub fn set_music_volume(&mut self, volume: u8) {
        self.settings.music_volume = volume;
        self.music.set_volume(self.settings.music_level());
    }

    /// The effects volume becomes `volume`, and with it the master volume of
    /// the samples.
    pub fn set_effects_volume(&mut self, volume: u8) {
        self.settings.effects_volume = volume;
        self.mixer.set_master(self.settings.master());
    }

    /// Switches the music on or off while the game runs. The original reads `CD` only as it
    /// starts. Off stops the track, and on starts the last track again from its start.
    pub fn set_music(&mut self, on: bool) {
        self.settings.music = on;
        self.music.set_on(on);
    }

    /// Switches the effects on or off while the game runs. The original reads `SFX` only as it
    /// starts. Off stops the single and looping channels at once and starts no more, but a
    /// spoken message or a stream already playing plays on to its end.
    pub fn set_effects(&mut self, on: bool) {
        self.settings.effects = on;
        if !on {
            self.loops.stop_all(&mut self.mixer);
            for number in 0..Mixer::SINGLES {
                self.mixer.stop(Channel::Single(number));
            }
        }
    }

    /// Starts the front end's `music`.
    pub fn start_menu_music(&mut self, music: MenuMusic) {
        self.music.start_menus(music);
    }

    /// Shuts the sound down for an era movie: every sample, looping sound and stream stops, and
    /// the music's track, with nothing left to start.
    pub fn shut_down(&mut self) {
        self.to_start.clear();
        self.loops.stop_all(&mut self.mixer);
        self.mixer.stop_all();
        self.music.stop();
    }

    /// Stops every sound at once, as a level's end and the front end's shutdown do: the
    /// speech, every single and looping channel with their records, and the CD track, which
    /// becomes 13. What looks like a fade of the looping channels in the original takes no
    /// time, so their volumes go straight to 0. A stream plays on to its end.
    pub fn stop_every_sound(&mut self) {
        self.loops.stop_all(&mut self.mixer);
        self.mixer.stop_samples();
        self.music.end();
    }

    /// Opens the sound again after an era movie. The master and music volumes are 127,
    /// whatever `FXVOL` and `AUDIOVOL` say, until the sound options or a pause set them, though
    /// the settings themselves are kept. Nothing starts, so the music waits for the front end.
    /// Of the level banks only the shared one is loaded again, and the front end's bank stays
    /// loaded throughout.
    pub fn open_again(&mut self) {
        self.mixer.set_master(FULL_MASTER);
        self.music.open_again();
        self.banks.speech_only();
    }

    /// The menus' pass: any stream stops and the music rises back.
    pub fn menus_pass(&mut self) {
        self.to_start.clear();
        self.mixer.stop(Channel::Stream);
        self.music.menus_pass();
    }

    /// Sets the sound up for a level of `era`: the single sounds' counts cleared, every
    /// looping channel stopped and the era's track started. A level of no era has the stone
    /// age's jingles, and a new level starts with no winner.
    pub fn start_level(&mut self, era: Option<Era>) {
        self.start_level_sounds(era);
        self.music.start_level(era);
    }

    /// Sets the sound up for a time trial level as [`Sounds::start_level`] does, with the
    /// game's track 10 for the music ([`Music::start_time_trial`]) and the jingles of `era`.
    /// The original keeps no era for a time trial, so its jingle is that of the last level
    /// played in another mode, or the stone age's when there has been none.
    pub fn start_time_trial(&mut self, era: Option<Era>) {
        self.start_level_sounds(era);
        self.music.start_time_trial();
    }

    fn start_level_sounds(&mut self, era: Option<Era>) {
        self.era = era.unwrap_or(Era::StoneAge);
        self.had_winner = false;
        self.banks.load_for(era);
        self.singles.start_level();
        self.loops.stop_all(&mut self.mixer);
        self.engines = Engines::default();
    }

    /// Pauses the sound: the effects and the music volumes both go to 0.
    pub fn pause(&mut self) {
        self.mixer.set_master(0);
        self.music.set_volume(0);
    }

    /// Ends a pause, whether or not the game then goes on: both volumes go back to the
    /// settings'.
    pub fn restore(&mut self) {
        self.mixer.set_master(self.settings.master());
        self.music.set_volume(self.settings.music_level());
    }

    /// Brings the effects back at the settings' volume and leaves the music as it is, for a
    /// screen opened over a paused level whose own sounds have to be heard.
    pub fn hear_effects(&mut self) {
        self.mixer.set_master(self.settings.master());
    }

    /// Whether a spoken message is still playing.
    #[must_use]
    pub fn is_speaking(&self) -> bool {
        self.mixer.is_playing(Channel::Speech)
    }

    /// Whether a stream, the jingle or `PRTHEAL.WAV`, is playing or about to start.
    #[must_use]
    pub fn is_stream_playing(&self) -> bool {
        !self.to_start.is_empty() || self.mixer.is_playing(Channel::Stream)
    }

    /// The looping channels.
    #[must_use]
    pub fn loops(&self) -> &Loops {
        &self.loops
    }

    /// The music.
    #[must_use]
    pub fn music(&self) -> &Music {
        &self.music
    }

    /// One pass of the level loop, after the step of `world` unless the pass is `paused`.
    ///
    /// An unpaused pass plays the samples the world started, those its triggers played at
    /// the listener and the messages it spoke, then offers the world's sounds to the looping
    /// channels and brings them in line. `listener` is the world x and z at the middle of the
    /// picture at height 0. With `None`, while the keyboard player has no flyer, nothing of
    /// the world plays. A paused pass slows and fades the loops, and its 27th changes the
    /// music. `trig` gives a tank's speed along its heading.
    pub fn pass(
        &mut self,
        (world, trig): (&World, &TrigTable),
        listener: Option<(Fixed, Fixed)>,
        paused: bool,
    ) {
        let mut wanted = Wanted::default();
        let mut pause_begins = false;
        if !self.is_stream_playing() {
            self.guard = false;
        }
        if !self.settings.effects {
            self.music.pass(paused, false);
            return;
        }
        if paused {
            self.singles.pass();
            pause_begins = self.loops.fade(&mut wanted, &mut self.mixer);
        } else {
            self.loops.resume(&mut self.mixer);
            if let Some(listener) = listener {
                let mut output = Output {
                    banks: &self.banks,
                    rand: &mut self.rand,
                    mixer: &mut self.mixer,
                };
                for sound in world.sounds() {
                    self.singles.play(sound, listener, &mut output);
                }
                for heard in world.script().heard() {
                    let (Ok(bank), Ok(number)) = (u8::try_from(heard.bank), u8::try_from(heard.sample))
                    else {
                        tt_formats::unknown_id!(
                            tt_formats::report::Scope::Level,
                            wanted "sample",
                            heard.sample,
                            key = heard.bank,
                            stage = "trigger action 84",
                            bank = heard.bank
                        );
                        continue;
                    };
                    let sound = Sound {
                        sample: Sample::new(Bank(bank), number),
                        at: listener,
                        impact: None,
                    };
                    self.singles.play(&sound, listener, &mut output);
                }
                let mut draws = offers::Draws {
                    singles: &mut self.singles,
                    rand: &mut self.rand,
                };
                let pass = offers::Pass {
                    world,
                    listener,
                    banks: &self.banks,
                    trig,
                };
                self.engines.offer(&pass, &mut wanted, &mut draws);
            }
            self.speak(world);
            self.singles.pass();
            self.start_streams(world.script().winner());
        }
        self.loops.bring_in_line(&wanted, &self.banks, &mut self.mixer);
        self.music.pass(paused, pause_begins);
    }

    /// Starts the pass's streams: `PRTHEAL.WAV` at 100 when [`Sample::MENDED_SILENT`] asked for it,
    /// and the jingle at 127 on the first pass with a `winner`. The jingle is the era's win
    /// when the keyboard player won and its loss otherwise. None starts while the guard is
    /// set, and when one does the music begins to fade out.
    fn start_streams(&mut self, winner: Option<Player>) {
        if self.singles.take_stream() {
            self.to_start.push((StreamFile::Heal, HEAL_VOLUME));
        }
        let first = winner.filter(|_| !self.had_winner);
        self.had_winner = winner.is_some();
        let Some(winner) = first.filter(|_| !self.guard) else {
            return;
        };
        self.guard = true;
        self.music.fade_out();
        let jingle = StreamFile::Jingle {
            era: self.era,
            won: winner == LOCAL_PLAYER,
        };
        self.to_start.push((jingle, FULL));
    }

    /// The click of a message typing itself out, from three random draws:
    /// [`Sample::TYPEWRITER_A`] when the first is odd and [`Sample::TYPEWRITER_B`] when it is even,
    /// a rate of 21,000 plus the second modulo 1,000, and a volume of 80 plus the third modulo
    /// 25. It replaces what the speech channel plays. The draws are made even with the
    /// effects off, when nothing plays.
    pub fn click(&mut self) {
        let first = self.rand.draw();
        let rate = CLICK_RATE + self.rand.draw() % CLICK_RATE_SPREAD;
        let volume = CLICK_VOLUME + self.rand.draw() % CLICK_VOLUME_SPREAD;
        let sample = CLICKS[usize::from(first % 2 == 1)];
        if !self.settings.effects {
            return;
        }
        let Some(clip) = self.banks.clip(sample) else {
            return;
        };
        let play = Play {
            rate,
            volume: u8::try_from(volume).unwrap_or(FULL),
            pan: SPEECH_PAN,
        };
        self.mixer.start(Channel::Speech, &clip.data, play);
    }

    /// Plays a warning of the part-o-matic watch on the speech channel, at the warning's rate
    /// or the sample's own, pan 64 and volume 100, in place of what the channel plays. Nothing
    /// plays with the effects off.
    pub fn warn(&mut self, warning: Warning) {
        if !self.settings.effects {
            return;
        }
        let Some(clip) = self.banks.clip(warning.sample) else {
            return;
        };
        let play = Play {
            rate: warning.rate.unwrap_or(clip.rate),
            volume: WARNING_VOLUME,
            pan: SPEECH_PAN,
        };
        self.mixer.start(Channel::Speech, &clip.data, play);
    }

    /// Plays the messages the world spoke in its step on the speech channel, each at its own
    /// rate and volume and pan 64. Each replaces the one before, so the last is heard.
    fn speak(&mut self, world: &World) {
        let base = self.banks.clip(Sample::FIRST_MESSAGE).map_or(0, |clip| clip.rate);
        for spoken in world.speech().spoken() {
            let Some(clip) = self.banks.clip(spoken.sample()) else {
                continue;
            };
            let play = Play {
                rate: spoken.rate(base),
                volume: spoken.volume().min(FULL),
                pan: SPEECH_PAN,
            };
            self.mixer.start(Channel::Speech, &clip.data, play);
        }
    }

    /// Fills `frames` with what is to be heard next: the music's track, opened from
    /// `tracks` when one is due to start, with the samples that are playing over it and
    /// the streams, each opened from `streams` when it starts. A stream that cannot be
    /// opened is not played, and none starts while the level is held.
    pub fn fill(&mut self, frames: &mut [Frame], tracks: &mut dyn Tracks, streams: &mut dyn Streams) {
        if !self.mixer.is_held() {
            for (file, volume) in self.to_start.drain(..) {
                if let Some(wave) = streams.open(file) {
                    self.mixer.start_stream(&wave, volume);
                }
            }
        }
        self.music.fill(frames, tracks);
        self.mixer.mix(frames);
    }
}

#[cfg(test)]
mod tests;
