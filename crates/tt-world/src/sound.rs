//! A sound at a place: how loud and how far to one side the original plays it, and which of
//! the seven channels it takes.

mod sample;
#[cfg(test)]
mod tests;

use tt_formats::Fixed;

pub use sample::{Bank, Sample};

/// The distance at which a sound is no longer played, about 32 map points.
pub const REACH: i32 = 2_097_151;

/// The distance that takes 1 off the volume.
const VOLUME_STEP: i32 = 16_384;

/// The pan of a sound at the far right. The far left is 0.
const PAN_RIGHT: i64 = 127;

/// How a sound at a place reaches the listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Heard {
    /// How far the sound is: the distance along x plus the distance along z.
    pub distance: i32,
    /// The volume, from 0 at the edge of the reach to 127 at the listener.
    pub volume: u8,
    /// The pan, from 0 at the far left through 63 in the middle to 127.
    pub pan: u8,
}

/// How a sound at the world x and z of `source` reaches a listener at those of `listener`,
/// or `None` when it is [`REACH`] or more away and is dropped.
///
/// The distance is the difference in x plus the difference in z. The volume is the reach
/// less the distance over 16,384, rounded down, and the pan is [`pan`]'s.
#[must_use]
pub fn heard(listener: (Fixed, Fixed), source: (Fixed, Fixed)) -> Option<Heard> {
    let across = i64::from(source.0.0) - i64::from(listener.0.0);
    let along = i64::from(source.1.0) - i64::from(listener.1.0);
    let distance = i32::try_from(across.abs() + along.abs())
        .ok()
        .filter(|distance| *distance < REACH)?;
    Some(Heard {
        distance,
        volume: u8::try_from((REACH - distance) / VOLUME_STEP).unwrap_or(u8::MAX),
        pan: pan(listener, source),
    })
}

/// The pan of a sound at `source` for a listener at `listener`, however far it is. With dx
/// and dz the source's x and z less the listener's, the side dx − dz grows to the right of
/// the picture; held within the reach either way, it is spread over 0 to 127, rounded down.
#[must_use]
pub fn pan(listener: (Fixed, Fixed), source: (Fixed, Fixed)) -> u8 {
    let across = i64::from(source.0.0) - i64::from(listener.0.0);
    let along = i64::from(source.1.0) - i64::from(listener.1.0);
    let reach = i64::from(REACH);
    let side = (across - along).clamp(-reach, reach);
    u8::try_from((side + reach) * PAN_RIGHT / (2 * reach)).unwrap_or(u8::MAX)
}

/// Which of the routines that play the sound of a knock started a sound. Each is given the
/// sound's place and a strength s in 16.16, which it holds to 65,536 at most, and the
/// player keeps a byte from s for the surfaces and one for the landings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImpactRoutine {
    /// A sample of any bank, quieter and lower by s, with the surface byte at s × 128 /
    /// 65,536.
    Surface,
    /// Plays only when s is above 7,499: sample 46 of bank 4 and then the sound's sample
    /// of bank 4, each under a flag of its own, with the landing byte at s × 64 / 65,536.
    Landing,
    /// As [`ImpactRoutine::Landing`] with no least strength and a rate that varies.
    Knock,
    /// The sound of a bounce, which plays only when s is above 7,499: the sample, with the
    /// surface byte at 80. Sample 38, which it plays for a sheep, sets the landing byte to
    /// 80 as well and plays under the flag of [`ImpactRoutine::Landing`]'s second sample.
    Bounce,
    /// A sheep on the ring: sample 46 of bank 4, started without the tests a sound with no
    /// impact routine goes through, at the place the last part-o-matic offered stored. The
    /// sound's own place and its strength are not used.
    Cry,
}

/// The knock a sound was started for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Impact {
    /// The routine that started the sound.
    pub routine: ImpactRoutine,
    /// The strength s.
    pub strength: Fixed,
}

/// A sample of a bank that the world has started at a place, for whatever plays the
/// level's sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sound {
    /// The sample.
    pub sample: Sample,
    /// The world x and z of the place.
    pub at: (Fixed, Fixed),
    /// The knock the sound is of, when one of the impact routines started it and not the
    /// routine for a plain sound.
    pub impact: Option<Impact>,
}

/// What a channel was last given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Playing {
    /// The distance of the sound when it started.
    pub distance: i32,
    /// The sample.
    pub sample: Sample,
}

/// The seven channels the sounds at a place share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Channels([Playing; Self::COUNT]);

impl Channels {
    /// How many channels there are.
    pub const COUNT: usize = 7;

    /// What each channel was last given.
    #[must_use]
    pub fn playing(&self) -> &[Playing; Self::COUNT] {
        &self.0
    }

    /// Gives `sound` a channel and returns its number, or `None` when the sound is dropped.
    ///
    /// The first channel `is_idle` reports idle takes it. When all seven are busy, the
    /// channel whose recorded distance is largest gives way, the first of them when several
    /// tie, unless the new sound is farther still, in which case it is dropped.
    pub fn take(&mut self, sound: Playing, is_idle: impl Fn(usize) -> bool) -> Option<usize> {
        let channel = (0..Self::COUNT).find(|channel| is_idle(*channel)).or_else(|| {
            let (farthest, held) = self
                .0
                .iter()
                .enumerate()
                .rev()
                .max_by_key(|(_, held)| held.distance)?;
            (sound.distance <= held.distance).then_some(farthest)
        })?;
        self.0[channel] = sound;
        Some(channel)
    }
}
