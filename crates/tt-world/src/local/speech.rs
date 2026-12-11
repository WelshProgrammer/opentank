//! The messages spoken about the keyboard player's tanks: one at a time, with a queue of
//! five kept in message order and its step.

#[cfg(test)]
mod tests;

use crate::object::ObjectNumber;
use crate::sound::Sample;

tt_formats::raw_enum! {
    /// A message the engine's routines speak. Message m is sample 67 + m of bank 4. The
    /// queue keeps them in the order of their numbers. Message 2 is never spoken.
    pub enum Message(u8) as "spoken message" {
        /// The tank goes into the selection (message 0).
        Chosen = 0,
        /// The chosen tanks are sent at a target (message 1).
        Attack = 1,
        /// The chosen tanks are sent to a place (message 3).
        Move = 3,
        /// A group is filled (message 4).
        Grouped = 4,
        /// The tank is freed after it lost a part (message 5).
        TankLost = 5,
        /// A part of the tank is destroyed (message 6).
        PartLost = 6,
        /// A part of the tank is hit (message 7): the tank's scream.
        Hit = 7,
        /// A radar is taken off a tank (message 8).
        RadarOff = 8,
        /// The tank comes out of the selection (message 9).
        Dropped = 9,
        /// A radar fitted (message 10).
        RadarOn = 10,
    }
}

impl Message {
    /// The sample of bank 4 that holds the message.
    #[must_use]
    pub fn sample(self) -> Sample {
        Sample::shared(Sample::FIRST_MESSAGE.number.wrapping_add(self.raw()))
    }
}

/// The number an empty entry of the queue holds, past every message.
const EMPTY: u8 = 11;

/// What the count of hits starts at, what it is set to once a hit has been spoken, and
/// the steps a [`Message::Grouped`] keeps the next one away for.
const FIRST_HITS: u8 = 4;
const LATER_HITS: u8 = 10;
const GROUPED_WAIT: u8 = 15;

/// A message that would be played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Spoken {
    /// The message.
    pub message: Message,
    /// The tank's rank, which the rate is worked out with.
    pub rank: u8,
    /// The rank the volume is worked out with: 0 for a [`Message::RadarOn`] spoken at once.
    pub volume_rank: u8,
}

impl Spoken {
    /// The sample of bank 4 that holds the message.
    #[must_use]
    pub fn sample(self) -> Sample {
        self.message.sample()
    }

    /// The rate it plays at, from the rate R of sample 67: R less the rank times a 24th
    /// of R, so a higher rank is spoken lower.
    #[must_use]
    pub fn rate(self, base: u32) -> u32 {
        base.wrapping_sub(u32::from(self.rank).wrapping_mul(base / 24))
    }

    /// The volume it plays at: the rank plus 20, times 4, as a byte.
    #[must_use]
    pub fn volume(self) -> u8 {
        self.volume_rank.wrapping_add(20).wrapping_mul(4)
    }
}

/// One entry of the queue, which hashes its message as the number the original keeps, 11
/// for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    tank: Option<ObjectNumber>,
    message: Option<Message>,
    rank: u8,
}

impl Entry {
    const NONE: Self = Self {
        tank: None,
        message: None,
        rank: 0,
    };

    /// The number the queue orders by: the message's, or 11 for an empty entry.
    fn order(self) -> u8 {
        self.message.map_or(EMPTY, Message::raw)
    }
}

impl std::hash::Hash for Entry {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.tank.hash(state);
        self.order().hash(state);
        self.rank.hash(state);
    }
}

/// The speech channel as the world sees it: what waits to be spoken and what a step has
/// spoken. Whether a message is still playing is the sound layer's to say.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Speech {
    queue: [Entry; 5],
    /// The hits left before one is spoken.
    hits: u8,
    /// The count a [`Message::Grouped`] sets to 15 and the step runs down; the next one is
    /// dropped while it is not 0.
    grouped_wait: u8,
    playing: bool,
    spoken: Vec<Spoken>,
}

impl Default for Speech {
    fn default() -> Self {
        Self {
            queue: [Entry::NONE; 5],
            hits: FIRST_HITS,
            grouped_wait: 0,
            playing: false,
            spoken: Vec::new(),
        }
    }
}

impl Speech {
    /// Says whether the channel is still playing a message. While it is, a new message is
    /// queued.
    pub fn set_playing(&mut self, playing: bool) {
        self.playing = playing;
    }

    /// Whether the channel is playing, as last said.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// The messages spoken and not yet forgotten, in order.
    #[must_use]
    pub fn spoken(&self) -> &[Spoken] {
        &self.spoken
    }

    /// The messages that wait, the next to be spoken first.
    pub fn waiting(&self) -> impl Iterator<Item = (Option<ObjectNumber>, Message)> + '_ {
        self.queue
            .iter()
            .filter_map(|entry| entry.message.map(|message| (entry.tank, message)))
    }

    /// Forgets the first `count` of the messages spoken.
    pub fn forget(&mut self, count: usize) {
        self.spoken.drain(..count.min(self.spoken.len()));
    }

    /// Asks for `message` about `tank`, of rank `rank`, for a tank the caller has found to be
    /// the keyboard player's, or for a [`Message::TankLost`] or [`Message::RadarOff`].
    ///
    /// A [`Message::Grouped`] is dropped while the count of 15 it sets runs. A
    /// [`Message::TankLost`] takes the tank's queued part losses and hits out, and a
    /// [`Message::PartLost`] its queued hits. A [`Message::Hit`] is dropped unless the count
    /// of hits reaches 0; the count then starts again at 10 and the tank's queued hits are
    /// taken out. A [`Message::RadarOn`] is as loud as rank 0. The message is then spoken at
    /// once, or queued while another plays.
    pub fn say(&mut self, tank: ObjectNumber, message: Message, rank: u8) {
        let mut said = Spoken {
            message,
            rank,
            volume_rank: rank,
        };
        match message {
            Message::Grouped if self.grouped_wait != 0 => return,
            Message::Grouped => self.grouped_wait = GROUPED_WAIT,
            Message::TankLost => self.take_out(tank, &[Message::PartLost, Message::Hit]),
            Message::PartLost => self.take_out(tank, &[Message::Hit]),
            Message::Hit => {
                self.hits = self.hits.wrapping_sub(1);
                if self.hits != 0 {
                    return;
                }
                self.hits = LATER_HITS;
                self.take_out(tank, &[Message::Hit]);
            }
            Message::RadarOn => said.volume_rank = 0,
            _ => {}
        }
        if self.playing {
            self.insert(Entry {
                tank: Some(tank),
                message: Some(message),
                rank,
            });
        } else {
            self.spoken.push(said);
        }
    }

    /// Puts `entry` in the queue: the first place whose message is above its own takes it, each
    /// entry from there on moves to the next place and the last is lost. An entry with the tank and
    /// message of the one being placed ends it there.
    fn insert(&mut self, entry: Entry) {
        let mut carried = entry;
        let mut placed = false;
        for place in &mut self.queue {
            if (place.tank, place.message) == (carried.tank, carried.message) {
                return;
            }
            if placed || place.order() > carried.order() {
                std::mem::swap(place, &mut carried);
                placed = true;
            }
        }
    }

    /// Takes the entries of `tank` with one of `messages` out of places 0 to 3. The places after a
    /// match move down one and the look goes on at the next place, so an entry moved into the
    /// match's place is not looked at.
    fn take_out(&mut self, tank: ObjectNumber, messages: &[Message]) {
        for place in 0..self.queue.len() - 1 {
            let entry = self.queue[place];
            if entry.tank == Some(tank) && entry.message.is_some_and(|message| messages.contains(&message)) {
                self.queue.copy_within(place + 1.., place);
                self.queue[4] = Entry::NONE;
            }
        }
    }

    /// The step of the queue.
    ///
    /// The [`Message::Grouped`] count runs down. Then, unless a message plays or nothing
    /// waits, the first entry is spoken with its own rank; a hit first drops the count of hits
    /// and waits unless that reached 0. A spoken [`Message::TankLost`] takes its tank's queued
    /// part losses and hits out, and a spoken part loss or hit its queued hits. Last the queue
    /// moves up a place: the messages and ranks do and the tanks stay where they were, as the
    /// original has it.
    pub fn step(&mut self) {
        self.grouped_wait = self.grouped_wait.saturating_sub(1);
        let first = self.queue[0];
        let Some(message) = first.message.filter(|_| !self.playing) else {
            return;
        };
        if message == Message::Hit {
            self.hits = self.hits.wrapping_sub(1);
            if self.hits != 0 {
                return;
            }
            self.hits = LATER_HITS;
        }
        self.spoken.push(Spoken {
            message,
            rank: first.rank,
            volume_rank: first.rank,
        });
        if let Some(tank) = first.tank {
            match message {
                Message::TankLost => {
                    self.take_out(tank, &[Message::PartLost, Message::Hit]);
                    self.take_out(tank, &[Message::Hit]);
                }
                Message::PartLost | Message::Hit => self.take_out(tank, &[Message::Hit]),
                _ => {}
            }
        }
        for place in 0..self.queue.len() - 1 {
            let next = self.queue[place + 1];
            self.queue[place].message = next.message;
            self.queue[place].rank = next.rank;
        }
        self.queue[4] = Entry::NONE;
    }
}
