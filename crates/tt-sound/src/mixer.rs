//! The mixer: the samples that are playing, summed into stereo frames.
//!
//! The original hands each sample to the Miles Sound System with a rate, a volume and a
//! pan. This stands in for Miles: 7 channels for single sounds, 8 that loop, one for speech
//! and the stream.

use std::sync::Arc;

use crate::stream::Wave;

/// One frame of output: a left and a right sample.
pub type Frame = [i16; 2];

/// The loudest a volume and the farthest right a pan go.
const FULL: u8 = 127;

/// The pan at which both sides play in full, and how far the pan runs to either side of
/// it before the far side is silent.
const CENTRE: u8 = 64;
const SIDE: f32 = 63.0;

/// A channel of the mixer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    /// One of the 7 channels of single sounds.
    Single(usize),
    /// One of the 8 looping channels.
    Looping(usize),
    /// The channel of spoken messages.
    Speech,
    /// The stream last started, which Miles plays on a sample of the stream's own.
    Stream,
    /// The front end's sounds while the options screen is open over a level, which the
    /// original has no channel for, kept apart from the speech the level reads.
    Menu,
}

/// How a channel plays its sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Play {
    /// The rate in hertz.
    pub rate: u32,
    /// The volume, 0 to 127.
    pub volume: u8,
    /// The pan, 0 at the far left to 127.
    pub pan: u8,
}

/// The gains of the left and the right side for the master volume M, a volume v and a pan
/// p, each 0 to 127, as Miles 5.0c works them out for a sample with a buffer of its own.
///
/// With e = M × v / 127 rounded down, the near side plays at e / 127. The far side falls
/// off in a straight line: for p above 64 the left plays at (127 − p) / 63 of that, and
/// for p below 64 the right at p / 63.
#[must_use]
pub fn gains(master: u8, volume: u8, pan: u8) -> (f32, f32) {
    let (master, volume, pan) = (master.min(FULL), volume.min(FULL), pan.min(FULL));
    let e = u16::from(master) * u16::from(volume) / u16::from(FULL);
    let near = f32::from(e) / f32::from(FULL);
    let far = |steps: u8| near * (f32::from(steps) / SIDE).min(1.0);
    let left = if pan > CENTRE { far(FULL - pan) } else { near };
    let right = if pan < CENTRE { far(pan) } else { near };
    (left, right)
}

#[derive(Debug, Clone)]
struct Voice {
    data: Arc<[i16]>,
    /// The samples of a frame of `data`: 1, or 2 for a left and a right.
    channels: usize,
    /// The place in `data`, in frames.
    at: f64,
    play: Play,
    looping: bool,
}

impl Voice {
    /// The left and the right sample at the voice's place, each on a straight line
    /// between the two it lies between, or `None` once a voice that does not loop has run
    /// out. One channel feeds both sides alike.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "the place is never negative, and its whole part indexes the sample"
    )]
    fn value(&self) -> Option<[f32; 2]> {
        let length = self.frames();
        let first = self.at as usize;
        if first >= length {
            return None;
        }
        let next = match (first + 1 < length, self.looping) {
            (true, _) => first + 1,
            (false, true) => 0,
            (false, false) => first,
        };
        let share = (self.at - first as f64) as f32;
        let sample = |frame: usize, side: usize| {
            f32::from(self.data[frame * self.channels + side.min(self.channels - 1)])
        };
        Some([0, 1].map(|side| {
            let (a, b) = (sample(first, side), sample(next, side));
            a + (b - a) * share
        }))
    }

    fn frames(&self) -> usize {
        self.data.len() / self.channels
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a sample is far shorter than 2^52 samples"
    )]
    fn advance(&mut self, step: f64) {
        self.at += step;
        let length = self.frames() as f64;
        if self.looping && self.at >= length {
            self.at %= length;
        }
    }
}

/// The channels and what each plays.
#[derive(Debug, Clone)]
pub struct Mixer {
    output_rate: u32,
    master: u8,
    singles: [Option<Voice>; Self::SINGLES],
    loops: [Option<Voice>; Self::LOOPS],
    speech: Option<Voice>,
    stream: Option<Voice>,
    menu: Option<Voice>,
    /// The streams another took the handle from, which play on to their ends.
    strays: Vec<Voice>,
    /// Every channel but the menu's is held where it is, heard as silence.
    held: bool,
}

impl Mixer {
    /// How many channels single sounds share.
    pub const SINGLES: usize = 7;

    /// How many channels loop.
    pub const LOOPS: usize = 8;

    /// A mixer that makes `output_rate` frames a second, with the master volume at 0: what
    /// opening the digital driver gives the original.
    #[must_use]
    pub fn new(output_rate: u32) -> Self {
        Self {
            output_rate: output_rate.max(1),
            master: 0,
            singles: Default::default(),
            loops: Default::default(),
            speech: None,
            stream: None,
            menu: None,
            strays: Vec::new(),
            held: false,
        }
    }

    /// Holds every channel but [`Channel::Menu`], the streams playing on to their ends
    /// included. A held channel is silent and does not move on, so it carries on from where
    /// it was when it is let go.
    pub fn hold(&mut self, held: bool) {
        self.held = held;
    }

    /// Whether the channels but the menu's are held.
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Sets the master volume, 0 to 127, which every channel plays under from the next frame.
    pub fn set_master(&mut self, master: u8) {
        self.master = master.min(FULL);
    }

    fn voice(&mut self, channel: Channel) -> Option<&mut Option<Voice>> {
        match channel {
            Channel::Single(number) => self.singles.get_mut(number),
            Channel::Looping(number) => self.loops.get_mut(number),
            Channel::Speech => Some(&mut self.speech),
            Channel::Stream => Some(&mut self.stream),
            Channel::Menu => Some(&mut self.menu),
        }
    }

    /// Starts `data` on `channel` from its first sample, in place of whatever the channel
    /// played. A looping channel plays it over and over, and any other once.
    pub fn start(&mut self, channel: Channel, data: &Arc<[i16]>, play: Play) {
        let looping = matches!(channel, Channel::Looping(_));
        if let Some(voice) = self.voice(channel) {
            *voice = (!data.is_empty()).then(|| Voice {
                data: Arc::clone(data),
                channels: 1,
                at: 0.0,
                play,
                looping,
            });
        }
    }

    /// Starts `wave` as the stream from its first frame at `volume`, once. A stream that was
    /// playing is not closed: it plays on to its end, and only the new one is asked after. No
    /// pan is set on a stream, so it plays at the centre.
    pub fn start_stream(&mut self, wave: &Wave, volume: u8) {
        let channels = if wave.stereo { 2 } else { 1 };
        self.strays.extend(self.stream.take());
        self.stream = (wave.data.len() >= channels).then(|| Voice {
            data: Arc::clone(&wave.data),
            channels,
            at: 0.0,
            play: Play {
                rate: wave.rate,
                volume,
                pan: CENTRE,
            },
            looping: false,
        });
    }

    /// Changes how `channel` plays what it is playing: its rate, pan and volume, which the
    /// original sets one at a time.
    pub fn set(&mut self, channel: Channel, play: Play) {
        if let Some(Some(voice)) = self.voice(channel) {
            voice.play = play;
        }
    }

    /// Stops `channel` at once.
    pub fn stop(&mut self, channel: Channel) {
        if let Some(voice) = self.voice(channel) {
            *voice = None;
        }
    }

    /// Stops the speech, the menu's channel and every single and looping channel at once.
    /// The streams play on.
    pub fn stop_samples(&mut self) {
        self.singles = Default::default();
        self.loops = Default::default();
        self.speech = None;
        self.menu = None;
    }

    /// Stops every channel at once, and every stream playing on to its end, as closing the
    /// digital driver does.
    pub fn stop_all(&mut self) {
        self.singles = Default::default();
        self.loops = Default::default();
        self.speech = None;
        self.stream = None;
        self.menu = None;
        self.strays.clear();
    }

    /// How `channel` plays what it is playing, or `None` when it plays nothing: the rate and
    /// volume the original reads back.
    #[must_use]
    pub fn playing(&self, channel: Channel) -> Option<Play> {
        let voice = match channel {
            Channel::Single(number) => self.singles.get(number)?,
            Channel::Looping(number) => self.loops.get(number)?,
            Channel::Speech => &self.speech,
            Channel::Stream => &self.stream,
            Channel::Menu => &self.menu,
        };
        voice.as_ref().map(|voice| voice.play)
    }

    /// Whether `channel` is playing: a channel that never played, has ended or was stopped is
    /// not.
    #[must_use]
    pub fn is_playing(&self, channel: Channel) -> bool {
        self.playing(channel).is_some()
    }

    /// Adds what the channels play to `frames`, which already hold whatever else is to be
    /// heard, and moves each channel on, but for those [`Mixer::hold`] holds. A sum beyond
    /// the range of a sample is held at its end.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the sum is held within the range of a sample first"
    )]
    pub fn mix(&mut self, frames: &mut [Frame]) {
        let (master, output_rate) = (self.master, f64::from(self.output_rate));
        let mut voices: Vec<&mut Option<Voice>> = Vec::new();
        if !self.held {
            voices.extend(self.singles.iter_mut().chain(&mut self.loops));
            voices.extend([&mut self.speech, &mut self.stream]);
        }
        voices.push(&mut self.menu);
        let mut strays: Vec<Option<Voice>> = if self.held {
            Vec::new()
        } else {
            self.strays.drain(..).map(Some).collect()
        };
        voices.extend(&mut strays);
        let mut sums = vec![[0.0_f32; 2]; frames.len()];
        for slot in voices {
            let Some(voice) = slot else {
                continue;
            };
            let (left, right) = gains(master, voice.play.volume, voice.play.pan);
            let step = f64::from(voice.play.rate) / output_rate;
            let mut ended = false;
            for sum in &mut sums {
                let Some(value) = voice.value() else {
                    ended = true;
                    break;
                };
                sum[0] += value[0] * left;
                sum[1] += value[1] * right;
                voice.advance(step);
            }
            if ended || voice.value().is_none() {
                *slot = None;
            }
        }
        self.strays.extend(strays.into_iter().flatten());
        let held = |value: f32| value.round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
        for (frame, sum) in frames.iter_mut().zip(sums) {
            *frame = [0, 1].map(|side| held(f32::from(frame[side]) + sum[side]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Play = Play {
        rate: 1_000,
        volume: 127,
        pan: 64,
    };

    fn ramp() -> Arc<[i16]> {
        [1_000, 2_000, 3_000, 4_000].into()
    }

    #[test]
    fn the_gains_follow_the_master_volume_the_volume_and_a_straight_pan() {
        assert_eq!(gains(127, 127, 64), (1.0, 1.0));
        assert_eq!(gains(127, 127, 63), (1.0, 1.0), "63 of 63 on the right");
        assert_eq!(gains(127, 127, 0), (1.0, 0.0));
        assert_eq!(gains(127, 127, 127), (0.0, 1.0));
        let (left, right) = gains(95, 100, 96);
        let near = 74.0 / 127.0;
        assert!((right - near).abs() < 1e-6, "e is 95 × 100 / 127 rounded down");
        assert!((left - near * 31.0 / 63.0).abs() < 1e-6);
        assert_eq!(gains(0, 127, 64), (0.0, 0.0));
    }

    #[test]
    fn a_single_channel_plays_its_sample_once_at_its_rate_and_is_then_idle() {
        let mut mixer = Mixer::new(2_000);
        mixer.set_master(127);
        assert!(!mixer.is_playing(Channel::Single(0)));
        mixer.start(Channel::Single(0), &ramp(), PLAIN);
        let mut frames = [[0; 2]; 10];
        mixer.mix(&mut frames);
        let left: Vec<i16> = frames.iter().map(|frame| frame[0]).collect();
        assert_eq!(
            left,
            [1_000, 1_500, 2_000, 2_500, 3_000, 3_500, 4_000, 4_000, 0, 0],
            "half a sample a frame, on a straight line between two"
        );
        assert!(frames.iter().all(|frame| frame[0] == frame[1]));
        assert!(!mixer.is_playing(Channel::Single(0)));
    }

    #[test]
    fn a_looping_channel_goes_round_until_it_is_stopped_and_sums_are_held() {
        let mut mixer = Mixer::new(1_000);
        mixer.set_master(127);
        mixer.start(Channel::Looping(3), &ramp(), PLAIN);
        let mut frames = [[30_000, -30_000]; 6];
        mixer.mix(&mut frames);
        let left: Vec<i16> = frames.iter().map(|frame| frame[0]).collect();
        assert_eq!(left, [31_000, 32_000, 32_767, 32_767, 31_000, 32_000]);
        assert_eq!(frames[3][1], -26_000);
        assert!(mixer.is_playing(Channel::Looping(3)));

        mixer.set(Channel::Looping(3), Play { volume: 0, ..PLAIN });
        let mut frames = [[0; 2]; 2];
        mixer.mix(&mut frames);
        assert_eq!(frames, [[0; 2]; 2]);
        mixer.stop(Channel::Looping(3));
        assert!(!mixer.is_playing(Channel::Looping(3)));
    }

    #[test]
    fn a_held_mixer_plays_the_menu_s_channel_alone_and_the_rest_from_where_they_stood() {
        let mut mixer = Mixer::new(1_000);
        mixer.set_master(127);
        mixer.start(Channel::Speech, &ramp(), PLAIN);
        mixer.hold(true);
        mixer.start(Channel::Menu, &[500, 500].into(), PLAIN);
        let mut frames = [[0; 2]; 3];
        mixer.mix(&mut frames);
        assert_eq!(
            frames.map(|frame| frame[0]),
            [500, 500, 0],
            "the menu's sound alone"
        );
        assert!(mixer.is_playing(Channel::Speech) && !mixer.is_playing(Channel::Menu));
        mixer.hold(false);
        let mut frames = [[0; 2]; 2];
        mixer.mix(&mut frames);
        assert_eq!(
            frames.map(|frame| frame[0]),
            [1_000, 2_000],
            "the speech from its start"
        );
    }

    #[test]
    fn a_stream_plays_once_at_the_centre_and_plays_on_when_another_starts() {
        let mut mixer = Mixer::new(1_000);
        mixer.set_master(127);
        let stereo = Wave {
            rate: 1_000,
            stereo: true,
            data: [100, -100, 200, -200].into(),
        };
        mixer.start_stream(&stereo, 127);
        let mono = Wave {
            rate: 500,
            stereo: false,
            data: [1_270, 2_540].into(),
        };
        mixer.start_stream(&mono, 100);
        let mut frames = [[0; 2]; 3];
        mixer.mix(&mut frames);
        assert_eq!(
            frames,
            [[1_100, 900], [1_700, 1_300], [2_000, 2_000]],
            "the mono stream at 100 of 127 on both sides, half a frame at a time, over the first"
        );
        assert!(mixer.is_playing(Channel::Stream), "the stream started last");
        let mut frames = [[0; 2]; 2];
        mixer.mix(&mut frames);
        assert_eq!(frames, [[2_000, 2_000], [0, 0]]);
        assert!(!mixer.is_playing(Channel::Stream));
    }

    #[test]
    fn the_master_volume_scales_every_channel_from_the_next_frame() {
        let mut mixer = Mixer::new(1_000);
        mixer.start(Channel::Speech, &ramp(), PLAIN);
        let mut frames = [[0; 2]; 2];
        mixer.mix(&mut frames);
        assert_eq!(frames, [[0; 2]; 2], "a master volume of 0");
        mixer.set_master(64);
        mixer.mix(&mut frames);
        let scaled = |value: f32| (value * 64.0 / 127.0).round();
        assert_eq!(f32::from(frames[0][0]), scaled(3_000.0));
        assert_eq!(f32::from(frames[1][0]), scaled(4_000.0));
    }
}
