//! Single sounds: a sample played once for something at a place, with the changes some
//! samples make to their volume, pan and rate.

use tt_formats::Fixed;
use tt_world::sound::{Channels, Heard, Impact, ImpactRoutine, Playing, Sample, Sound, heard, pan};

use crate::bank::Banks;
use crate::mixer::{Channel, Mixer, Play};
use crate::rand::Rand;

/// The passes the thud every landing and knock starts with, [`Sample::SHEEP_BOING`], keeps the
/// next one away for, and the most its count of passes since the last reaches.
const THUD_WAIT: u8 = 4;
const THUD_GAP: u8 = 110;

/// How many of a sheep's two pants play in a pass.
const PAIR_LIMIT: u8 = 4;

/// The least strength a landing and a bounce play for.
const LEAST_LANDING: i32 = 7_499;

/// The least surface loudness a bounce sets.
const BOUNCE_SURFACE: u8 = 80;

bitflags::bitflags! {
    /// The samples that play at most once a pass, each with a flag each pass clears.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    struct Once: u8 {
        /// [`Sample::CATAPULT_LOB`].
        const CATAPULT_LOB = 1;
        /// [`Sample::EXPLODE_SOFT`], [`Sample::EXPLODE_LOUD_1`], [`Sample::EXPLODE_LOUD_2`]
        /// and [`Sample::ROCK_CRASH`].
        const EXPLODE_SOFT = 1 << 1;
        const EXPLODE_LOUD_1 = 1 << 2;
        const EXPLODE_LOUD_2 = 1 << 3;
        const ROCK_CRASH = 1 << 4;
    }
}

/// Which flag an impact routine holds while it plays a sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flag {
    /// None: a sound with no impact, or [`ImpactRoutine::Surface`].
    Plain,
    /// The thud of [`ImpactRoutine::Landing`] and [`ImpactRoutine::Knock`].
    Thud,
    /// The sample of [`ImpactRoutine::Landing`].
    Landing,
    /// The sample of [`ImpactRoutine::Knock`].
    Knock,
}

/// What a single sound plays through.
#[derive(Debug)]
pub struct Output<'a> {
    /// The banks.
    pub banks: &'a Banks,
    /// The sound's random numbers.
    pub rand: &'a mut Rand,
    /// The mixer.
    pub mixer: &'a mut Mixer,
}

/// The state of the single sounds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Singles {
    channels: Channels,
    once: Once,
    /// How many of a sheep's two pants have played this pass.
    pair: u8,
    /// The passes since the thud last played, up to 110.
    thud_gap: u8,
    /// The passes the next thud is still kept away for.
    thud_wait: u8,
    /// The loudness of the last [`ImpactRoutine::Surface`] or bounce, which the surface
    /// samples play by.
    surface: u8,
    /// The loudness of the last [`ImpactRoutine::Landing`] or [`ImpactRoutine::Knock`].
    landing: u8,
    /// The next random change of a rate is taken away.
    slower: bool,
    /// [`Sample::MENDED_SILENT`] has asked for its stream since the stream was last taken.
    stream: bool,
    /// The world x and z of the last part-o-matic offered, where a sheep on the ring cries.
    /// They start at 0 and run on across levels.
    cry_place: (Fixed, Fixed),
}

impl Singles {
    /// Clears the thud's two counts and the landing loudness for a new level.
    pub fn start_level(&mut self) {
        self.thud_wait = 0;
        self.thud_gap = 0;
        self.landing = 0;
    }

    /// Stores the world x and z of a part-o-matic offered.
    pub fn store_cry_place(&mut self, at: (Fixed, Fixed)) {
        self.cry_place = at;
    }

    /// Whether [`Sample::MENDED_SILENT`] has started its stream since the last call.
    pub fn take_stream(&mut self) -> bool {
        std::mem::take(&mut self.stream)
    }

    /// Readies a pass before any of its sounds: the once-a-pass flags and the count of sheep
    /// pants are cleared, the thud's count of passes gains 1 up to 110 and its wait loses 1.
    pub fn pass(&mut self) {
        self.once = Once::empty();
        self.pair = 0;
        self.thud_gap = self.thud_gap.saturating_add(1).min(THUD_GAP);
        self.thud_wait = self.thud_wait.saturating_sub(1);
    }

    /// Plays `sound` for a listener at the world x and z of `listener`, through the impact
    /// routine it names, if any. With s the impact's strength, held to 65,536 at most:
    ///
    /// - a surface sets the surface loudness to s × 128 / 65,536 and plays the sample;
    /// - a landing above 7,499, or a knock, sets the landing loudness to s × 64 / 65,536 and
    ///   plays the thud, [`Sample::SHEEP_BOING`], then its own sample from the shared bank;
    /// - a bounce above 7,499 sets the surface loudness to 80, which s × 64 / 65,536 never
    ///   passes, and plays the sample. [`Sample::SHEEP_BAA`] sets the landing loudness to 80
    ///   too and plays as a landing.
    pub fn play(&mut self, sound: &Sound, listener: (Fixed, Fixed), output: &mut Output<'_>) {
        let Some(Impact { routine, strength }) = sound.impact else {
            self.start(sound.at, sound.sample, Flag::Plain, listener, output);
            return;
        };
        let strength = strength.0.min(Fixed::ONE.0);
        let scaled = |by: i32| u8::try_from(strength.wrapping_mul(by) / Fixed::ONE.0).unwrap_or(0);
        match routine {
            ImpactRoutine::Surface => {
                self.surface = scaled(128);
                self.start(sound.at, sound.sample, Flag::Plain, listener, output);
            }
            ImpactRoutine::Cry => {
                self.start(self.cry_place, Sample::SHEEP_BOING, Flag::Plain, listener, output);
            }
            ImpactRoutine::Bounce => {
                if strength <= LEAST_LANDING {
                    return;
                }
                let c = scaled(64).max(BOUNCE_SURFACE);
                self.surface = c;
                let flag = if sound.sample == Sample::SHEEP_BAA {
                    self.landing = c;
                    Flag::Landing
                } else {
                    Flag::Plain
                };
                self.start(sound.at, sound.sample, flag, listener, output);
            }
            ImpactRoutine::Landing | ImpactRoutine::Knock => {
                let landing = routine == ImpactRoutine::Landing;
                if landing && strength <= LEAST_LANDING {
                    return;
                }
                self.landing = scaled(64);
                self.start(sound.at, Sample::SHEEP_BOING, Flag::Thud, listener, output);
                let flag = if landing { Flag::Landing } else { Flag::Knock };
                let sample = Sample::shared(sound.sample.number);
                self.start(sound.at, sample, flag, listener, output);
            }
        }
    }

    /// Starts a sample at the volume and pan of its place and its rate with the random
    /// change, after the sample's own changes, on a free single channel. A sample missing
    /// from a loaded bank, or of a bank past the five, is warned of; one of a bank the level
    /// does not load is not.
    fn start(
        &mut self,
        at: (Fixed, Fixed),
        sample: Sample,
        flag: Flag,
        listener: (Fixed, Fixed),
        output: &mut Output<'_>,
    ) {
        if sample.plays_nothing() {
            return;
        }
        let Some(clip) = output.banks.clip(sample).cloned() else {
            let bank = sample.bank;
            if usize::from(bank.0) >= Banks::COUNT || output.banks.is_loaded(bank) {
                tt_formats::unknown_id!(
                    tt_formats::report::Scope::Level,
                    wanted "sample",
                    sample.number,
                    key = bank.0,
                    bank = bank.0,
                    flag = ?flag
                );
            }
            return;
        };
        let always_near = matches!(sample, Sample::TURRET_TOP_COMES_NEAR | Sample::TURRET_TOP_ARRIVES);
        let always_heard = sample == Sample::RANK_UP;
        let near = Heard {
            distance: 0,
            volume: 127,
            pan: pan(listener, at),
        };
        let found = if always_near {
            Some(near)
        } else {
            heard(listener, at)
        };
        let Some(mut heard) = found.or_else(|| always_heard.then_some(near)) else {
            return;
        };
        let mut rate = i32::try_from(clip.rate).unwrap_or(i32::MAX);
        let own_rate = matches!(
            sample,
            Sample::ALARM_BELL | Sample::MAGNET_SWITCHED | Sample::PART_FITTED | Sample::GOES_IN
        );
        if !own_rate {
            rate = self.varied(rate, output.rand);
        }
        if sample == Sample::TURRET_OPENS {
            self.start(at, Sample::GATE_MOVE, Flag::Plain, listener, output);
        }
        if sample == Sample::MENDED_SILENT {
            self.stream = true;
        }
        if !self.case(sample, flag, (&mut heard, &mut rate), output.rand) {
            return;
        }
        let playing = Playing {
            distance: heard.distance,
            sample,
        };
        let mixer = &mut *output.mixer;
        let free = |channel: usize| !mixer.is_playing(Channel::Single(channel));
        let Some(channel) = self.channels.take(playing, free) else {
            return;
        };
        let play = Play {
            rate: u32::try_from(rate).unwrap_or(0),
            volume: heard.volume,
            pan: heard.pan,
        };
        mixer.start(Channel::Single(channel), &clip.data, play);
    }

    /// `rate` with a random number modulo a 32nd of it added on one call and taken away on
    /// the next.
    pub(crate) fn varied(&mut self, rate: i32, rand: &mut Rand) -> i32 {
        let change = rand.below(u32::try_from(rate / 32).unwrap_or(0));
        let change = i32::try_from(change).unwrap_or(0);
        let slower = self.slower;
        self.slower = !slower;
        if slower { rate - change } else { rate + change }
    }

    /// Whether a sample that plays at most once a pass may play, which marks it played.
    fn once(&mut self, sample: Once) -> bool {
        let first = !self.once.contains(sample);
        self.once.insert(sample);
        first
    }

    /// The changes some samples make to their volume, pan and rate as they start. Says
    /// whether the sample still plays.
    fn case(
        &mut self,
        sample: Sample,
        flag: Flag,
        (heard, rate): (&mut Heard, &mut i32),
        rand: &mut Rand,
    ) -> bool {
        let v = &mut heard.volume;
        let with_c = |v: u8, c: u8, least: i32, most: i32| {
            let sum = (i32::from(c) + i32::from(v) - 127).clamp(least, most);
            u8::try_from(sum).unwrap_or(0)
        };
        match sample {
            Sample::CATAPULT_LOB => return self.once(Once::CATAPULT_LOB),
            Sample::PTERODACTYL_WINGBEAT | Sample::DRAGON_WINGBEAT => *v /= 8,
            Sample::SPRITE_BURST => {
                *v /= 8;
                if *v > 10 {
                    *v -= (*v - 10) / 4;
                }
            }
            Sample::MAGNET_SWITCHED
            | Sample::WATER_SPLASH
            | Sample::PART_FITTED
            | Sample::SWITCH_TURNS_ON => {
                *v /= 2;
            }
            Sample::ACID_BURN | Sample::LOAD_SIGN => *v /= 4,
            Sample::EXPLODE_SOFT => return self.once(Once::EXPLODE_SOFT),
            Sample::EXPLODE_LOUD_1 => return self.once(Once::EXPLODE_LOUD_1),
            Sample::EXPLODE_LOUD_2 => return self.once(Once::EXPLODE_LOUD_2),
            Sample::ROCK_CRASH => return self.once(Once::ROCK_CRASH),
            Sample::SHEEP_PANT_ON_FRAME_5 | Sample::SHEEP_PANT_ON_FRAME_1 => {
                *v /= 2;
                if self.pair >= PAIR_LIMIT {
                    return false;
                }
                self.pair += 1;
            }
            Sample::SHEEP_GRAZES => {
                if rand.below(3) != 0 {
                    return false;
                }
                *v /= 4;
            }
            Sample::SHEEP_BOING if flag == Flag::Thud => *v /= 4,
            Sample::SHEEP_BOING => {
                let gap = std::mem::take(&mut self.thud_gap);
                if gap < *v {
                    *v -= gap;
                }
                *rate -= 8 * i32::from(gap);
                *v /= 8;
                if self.thud_wait > 0 {
                    return false;
                }
                self.thud_wait = THUD_WAIT;
            }
            Sample::GLOOP
            | Sample::DROP_ON_DIRT
            | Sample::DROP_ON_GRASS
            | Sample::DROP_ON_SAND
            | Sample::DROP_ON_SNOW
            | Sample::DROP_ON_STONE => {
                *v = with_c(*v, self.surface, 0, 127);
                *rate -= 4 * i32::from(self.surface);
            }
            Sample::SHEEP_LANDING
            | Sample::SHEEP_BAA
            | Sample::SHEEP_CRY
            | Sample::SHEEP_CURED
            | Sample::UNUSED_44_SILENT => match flag {
                Flag::Landing if self.landing < 30 => return false,
                Flag::Landing => {
                    *v = with_c(*v, self.landing, 30, 127);
                    *rate -= 8 * i32::from(self.landing);
                }
                Flag::Knock => {
                    *v = with_c(*v, self.landing, 35, 120);
                    *rate += i32::try_from(rand.below(2_670)).unwrap_or(0);
                }
                Flag::Plain | Flag::Thud => *v = (*v).min(110),
            },
            Sample::RANK_UP => {
                *v = 100;
                heard.pan = 64;
            }
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests;
