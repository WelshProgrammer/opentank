//! The 8 looping channels: the sounds that last while something goes on.

use tt_world::sound::{REACH, Sample};

use crate::bank::Banks;
use crate::mixer::{Channel, Mixer, Play};

/// The most a channel's rate, volume and pan move in a pass.
const RATE_STEP: i32 = 200;
const VOLUME_STEP: i32 = 5;
const PAN_STEP: i32 = 5;

/// What the distance a sound came closer by is divided by to give its rate's gain.
const DOPPLER: i32 = 512;

/// The paused passes over which the loops slow and fade before they stop.
const FADE_PASSES: u8 = 26;

/// A looping sound: a record of the wanted list or of the channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Looped {
    /// The source: an object's number, or 512 plus an effect's.
    pub source: u16,
    /// The sample, [`Sample::NONE`] for an empty record.
    pub sample: Sample,
    /// The rate in hertz.
    pub rate: i32,
    /// The distance.
    pub distance: i32,
    /// The volume.
    pub volume: u8,
    /// The pan.
    pub pan: i32,
}

impl Looped {
    /// An empty record.
    pub const EMPTY: Self = Self {
        source: 0,
        sample: Sample::NONE,
        rate: 0,
        distance: REACH,
        volume: 0,
        pan: 0,
    };

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sample.plays_nothing()
    }

    fn same_sound(&self, other: &Self) -> bool {
        (self.source, self.sample) == (other.source, other.sample)
    }

    fn play(&self) -> Play {
        Play {
            rate: u32::try_from(self.rate).unwrap_or(0),
            volume: self.volume,
            pan: u8::try_from(self.pan.clamp(0, 127)).unwrap_or(0),
        }
    }
}

/// The list of wanted sounds: the 8 nearest offered in a pass, the farthest first, emptied at
/// the start of each pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Wanted([Looped; Mixer::LOOPS]);

impl Default for Wanted {
    fn default() -> Self {
        Self([Looped::EMPTY; Mixer::LOOPS])
    }
}

impl Wanted {
    /// The records, the farthest first.
    #[must_use]
    pub fn records(&self) -> &[Looped; Mixer::LOOPS] {
        &self.0
    }

    /// Offers `record`. It goes in just before the first entry as near as it or nearer, and
    /// the farthest entry drops off. A record no nearer than the farthest entry is dropped.
    /// An empty entry counts as [`REACH`] away.
    pub fn offer(&mut self, record: Looped) {
        let nearer = |entry: &Looped| entry.distance <= record.distance;
        let place = self.0.iter().position(nearer).unwrap_or(self.0.len());
        if place == 0 {
            return;
        }
        self.0.copy_within(1..place, 0);
        self.0[place - 1] = record;
    }
}

/// `value` moved toward `target` by `step` at most.
fn moved(value: i32, target: i32, step: i32) -> i32 {
    value + (target - value).clamp(-step, step)
}

/// The 8 looping channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Loops {
    channels: [Looped; Mixer::LOOPS],
    /// How many paused passes have run since the last unpaused one.
    paused_passes: u8,
}

impl Default for Loops {
    fn default() -> Self {
        Self {
            channels: [Looped::EMPTY; Mixer::LOOPS],
            paused_passes: 0,
        }
    }
}

impl Loops {
    /// What each channel plays.
    #[must_use]
    pub fn channels(&self) -> &[Looped; Mixer::LOOPS] {
        &self.channels
    }

    /// How many paused passes have run since the last pass that was not paused.
    #[must_use]
    pub fn paused_passes(&self) -> u8 {
        self.paused_passes
    }

    /// Stops and empties every channel.
    pub fn stop_all(&mut self, mixer: &mut Mixer) {
        for (number, channel) in self.channels.iter_mut().enumerate() {
            *channel = Looped::EMPTY;
            mixer.stop(Channel::Looping(number));
        }
    }

    /// Starts an unpaused pass, which puts the count of paused passes back to 0. The first one
    /// after a pause stops and empties the channels, and says so.
    pub fn resume(&mut self, mixer: &mut Mixer) -> bool {
        let first = std::mem::take(&mut self.paused_passes) > 0;
        if first {
            self.stop_all(mixer);
        }
        first
    }

    /// The offers of a paused pass, in place of the world's. On paused pass n of the first 26,
    /// counting from 0, each channel is offered again with its rate less n 32nds of it and its
    /// volume less 1, unless either is then 0. On the 27th every channel stops and is emptied,
    /// and `true` says the music changes now.
    pub fn fade(&mut self, wanted: &mut Wanted, mixer: &mut Mixer) -> bool {
        let n = self.paused_passes;
        self.paused_passes = n.saturating_add(1);
        if n > FADE_PASSES {
            return false;
        }
        if n == FADE_PASSES {
            self.stop_all(mixer);
            return true;
        }
        for channel in self.channels.iter().filter(|channel| !channel.is_empty()) {
            let fading = Looped {
                rate: channel.rate - channel.rate / 32 * i32::from(n),
                volume: channel.volume.saturating_sub(1),
                ..*channel
            };
            if fading.rate != 0 && fading.volume != 0 {
                wanted.offer(fading);
            }
        }
        false
    }

    /// Brings the channels in line with `wanted`.
    ///
    /// A channel playing a wanted record's source and sample keeps playing and takes the
    /// wanted distance. Its rate moves by 200 at most toward the wanted rate plus the distance
    /// the sound came closer by over 512, and its volume and pan move by 5 at most. Every other
    /// channel is stopped and emptied. Each wanted record left over then starts on the lowest
    /// free channel at its full values.
    pub fn bring_in_line(&mut self, wanted: &Wanted, banks: &Banks, mixer: &mut Mixer) {
        let mut matched = [false; Mixer::LOOPS];
        let mut kept = [false; Mixer::LOOPS];
        for (place, want) in wanted.0.iter().enumerate() {
            if want.is_empty() {
                continue;
            }
            for (number, channel) in self.channels.iter_mut().enumerate() {
                if !channel.same_sound(want) {
                    continue;
                }
                (matched[place], kept[number]) = (true, true);
                let rate = want.rate + (channel.distance - want.distance) / DOPPLER;
                channel.distance = want.distance;
                channel.rate = moved(channel.rate, rate, RATE_STEP);
                let volume = moved(i32::from(channel.volume), i32::from(want.volume), VOLUME_STEP);
                channel.volume = u8::try_from(volume).unwrap_or(0);
                channel.pan = moved(channel.pan, want.pan, PAN_STEP);
                mixer.set(Channel::Looping(number), channel.play());
            }
        }
        for (number, channel) in self.channels.iter_mut().enumerate() {
            if !kept[number] {
                *channel = Looped::EMPTY;
                mixer.stop(Channel::Looping(number));
            }
        }
        for (place, want) in wanted.0.iter().enumerate() {
            if want.is_empty() || matched[place] {
                continue;
            }
            let Some(number) = kept.iter().position(|kept| !kept) else {
                break;
            };
            kept[number] = true;
            self.channels[number] = *want;
            if let Some(clip) = banks.clip(want.sample) {
                mixer.start(Channel::Looping(number), &clip.data, want.play());
            }
        }
    }
}

#[cfg(test)]
mod tests;
