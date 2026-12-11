//! The marker pictures of objects and the animations that change them: the table of 56
//! animations the original fills, and the routines that start, step and end one on an
//! object, each setting the marker the object shows.

#[cfg(test)]
mod tests;

/// How many animations the table holds.
pub const ANIMATIONS: u8 = 56;

/// The animations of the table by what they show.
/// [`TriggerAction::StartMarker`](tt_formats::level::TriggerAction::StartMarker) starts any
/// of 0 to 43 with a number from the level, and the engine starts the ranks of 8 to 55 on
/// radar dishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkerAnimation {
    /// 0 to 6: 8 markers from 19 + 8 × `n`, 3 steps each, made for the colours 3, 5, 4, 0, 2,
    /// 1 and 255 in that order. What the colour numbers stand for is not known.
    Cycle(u8),
    /// 7: markers 0 to 5, a step each. What it stands for is not known.
    Seven,
    /// 8 + 6 × `group` + `rank`, 8 to 43: marker 75 + 6 × `group` + `rank`, read as the
    /// selection marker of a rank in group 0 to 5 because markers 111 to 116 are group 6's.
    /// The engine starts it on the radar of a chosen tank, with the tank's slot of 6 (the k
    /// of [`BarTank::Owned`](crate::local::panel::BarTank::Owned)) as the group.
    Group { group: u8, rank: u8 },
    /// 44 + `rank`, 44 to 49: markers 111 to 116, the selection markers of group 6, on the
    /// radar of a keyboard player's tank after its rank changes, for good.
    Chosen(u8),
    /// 50 + `rank`, 50 to 55: markers 117 to 122, the enemy selection markers of group 6, on
    /// the radar of another player's tank under the crane.
    UnderTheCrane(u8),
}

impl MarkerAnimation {
    /// The animation's number in the table. A rank or group past the table's gives a
    /// number past its range, as the original works it out, and that starts nothing.
    #[must_use]
    pub fn number(self) -> u8 {
        const CYCLE: u8 = 0;
        const SEVEN: u8 = 7;
        const GROUP: u8 = 8;
        const RANKS: u8 = 6;
        const CHOSEN: u8 = 44;
        const UNDER_THE_CRANE: u8 = 50;
        match self {
            Self::Cycle(n) => CYCLE.wrapping_add(n),
            Self::Seven => SEVEN,
            Self::Group { group, rank } => (RANKS * group + GROUP).wrapping_add(rank),
            Self::Chosen(rank) => CHOSEN.wrapping_add(rank),
            Self::UnderTheCrane(rank) => UNDER_THE_CRANE.wrapping_add(rank),
        }
    }
}

/// One animation of the table: frames of one length, whose markers follow one another.
/// Every animation of the table loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Entry {
    frames: u8,
    length: u8,
    first: u8,
}

/// The low four bits of a length are the steps a frame is shown for.
const TIME_MASK: u8 = 0b1111;

/// Animation `n` of the table:
///
/// - 0 to 6: 8 frames of length 3, markers 19 + 8 × n onwards;
/// - 7: 6 frames of length 1, markers 0 to 5;
/// - 8 to 55: one frame of length 254, marker 67 + n.
///
/// Each maker takes the next entry of the table.
fn entry(n: u8) -> Option<Entry> {
    const CYCLES: u8 = 7;
    const CYCLE: Entry = Entry {
        frames: 8,
        length: 3,
        first: 19,
    };
    const SIX: Entry = Entry {
        frames: 6,
        length: 1,
        first: 0,
    };
    const ONE_FRAME: u8 = 254;
    const ONE_FIRST: u8 = 67;
    match n {
        0..CYCLES => Some(Entry {
            first: CYCLE.first + CYCLE.frames * n,
            ..CYCLE
        }),
        CYCLES => Some(SIX),
        n if n < ANIMATIONS => Some(Entry {
            frames: 1,
            length: ONE_FRAME,
            first: ONE_FIRST + n,
        }),
        _ => None,
    }
}

/// An object's marker: the animation that runs, if any, with its frame and the steps that
/// frame has left, and the marker picture shown, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Marker {
    animation: Option<u8>,
    time: u8,
    frame: u8,
    picture: Option<u8>,
}

impl Marker {
    /// The number of the animation that runs.
    #[must_use]
    pub fn animation(&self) -> Option<u8> {
        self.animation
    }

    /// The marker picture the object shows.
    #[must_use]
    pub fn picture(&self) -> Option<u8> {
        self.picture
    }

    /// Starts animation `n`: its first frame's marker shows for the steps a frame lasts. A
    /// number the table does not hold starts nothing and is warned of; the original reads
    /// past its table for one.
    pub fn start(&mut self, n: u8) {
        if let Some(entry) = entry(n) {
            *self = Self {
                animation: Some(n),
                time: entry.length & TIME_MASK,
                frame: 0,
                picture: Some(entry.first),
            };
        } else {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "marker animation",
                n,
                key = (),
                running = ?self.animation
            );
        }
    }

    /// Ends the animation and shows no marker.
    pub fn end(&mut self) {
        *self = Self::default();
    }

    /// One step of the animation: the time left drops while it is above 1, then the next
    /// frame shows, and after the last frame the animation starts again.
    pub fn step(&mut self) {
        let Some((n, entry)) = self.animation.and_then(|n| Some((n, entry(n)?))) else {
            return;
        };
        if self.time > 1 {
            self.time -= 1;
        } else if self.frame + 1 < entry.frames {
            self.frame += 1;
            self.time = entry.length & TIME_MASK;
            self.picture = Some(entry.first + self.frame);
        } else {
            self.start(n);
        }
    }
}
