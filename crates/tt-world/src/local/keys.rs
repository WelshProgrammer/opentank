//! The queue of key presses that hands the key handler one code a step.
//!
//! The poll at the end of each pass of the level loop puts the scan code of every key that
//! went down on a ring of 32 bytes, and repeats the key pressed last while it is held. The
//! step takes one code off the ring as it starts and gives it to the key handler near its
//! end.

#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use crate::local::steer::Keys;

/// The scan codes the queue and the key handler's built cases read, by the key of a US
/// keyboard.
pub mod scan {
    /// Escape.
    pub const ESCAPE: u8 = 1;
    /// The 1 key, the first of the six group keys, 1 to 6, whose codes run on to 7.
    pub const ONE: u8 = 2;
    /// Backspace.
    pub const BACKSPACE: u8 = 14;
    /// Tab.
    pub const TAB: u8 = 15;
    /// T.
    pub const T: u8 = 20;
    /// Y.
    pub const Y: u8 = 21;
    /// P.
    pub const P: u8 = 25;
    /// `[`.
    pub const LEFT_BRACKET: u8 = 26;
    /// `]`.
    pub const RIGHT_BRACKET: u8 = 27;
    /// S.
    pub const S: u8 = 31;
    /// The apostrophe, right of the semicolon: `'` and `"` on a US keyboard, `'` and `@` on a
    /// UK one.
    pub const APOSTROPHE: u8 = 40;
    /// The backslash: `\` and `|` on a US keyboard, where a UK one has `#` and `~` left of
    /// Enter.
    pub const BACKSLASH: u8 = 43;
    /// N.
    pub const N: u8 = 49;
    /// The comma.
    pub const COMMA: u8 = 51;
    /// The full stop.
    pub const FULL_STOP: u8 = 52;
    /// Space.
    pub const SPACE: u8 = 57;
    /// F5.
    pub const F5: u8 = 63;
    /// F8.
    pub const F8: u8 = 66;
    /// F9.
    pub const F9: u8 = 67;
    /// Home on the keypad.
    pub const HOME: u8 = 71;
    /// The up arrow on the keypad.
    pub const UP: u8 = 72;
    /// The left arrow on the keypad.
    pub const LEFT: u8 = 75;
    /// The right arrow on the keypad.
    pub const RIGHT: u8 = 77;
    /// The down arrow on the keypad.
    pub const DOWN: u8 = 80;
    /// The key a European keyboard has beside the left Shift.
    pub const EXTRA: u8 = 86;
    /// Home off the keypad.
    pub const EXTENDED_HOME: u8 = 199;
    /// The up arrow off the keypad.
    pub const EXTENDED_UP: u8 = 200;
    /// The left arrow off the keypad.
    pub const EXTENDED_LEFT: u8 = 203;
    /// The right arrow off the keypad.
    pub const EXTENDED_RIGHT: u8 = 205;
    /// The down arrow off the keypad.
    pub const EXTENDED_DOWN: u8 = 208;
}

/// A key code as [`KeyCode::of_scan`] makes it of a scan code, for the codes the key
/// handler's built cases act on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum KeyCode {
    /// Code 71, of Home and of Home on the keypad: the crane goes back to its
    /// part-o-matic.
    Home,
    /// Code 25, of P: the level loop's pause.
    Pause,
    /// Code 57, of Space: the selection is emptied.
    Space,
    /// Code 31, of S: each chosen tank is told to stop.
    Stop,
    /// Code 20, of T: the panel is shown or hidden.
    Panel,
    /// Code 15, of Tab: the panel's stock gauge and picture window take turns.
    Tab,
    /// Codes 2 to 7, of 1 to 6: the group buttons, holding the group, 0 to 5.
    Group(u8),
    /// Code 51, of the comma: the radar map zooms out.
    ZoomOut,
    /// Code 52, of the full stop: the radar map zooms in.
    ZoomIn,
    /// Code 1, of Escape: "Quit Level? Y/N".
    Escape,
    /// Yes to a prompt: code 21, of Y, in language 3, the one on the disc. Languages 2 and
    /// 4 take code 24 (O) and code 36 (J) by the language number.
    Yes,
    /// Code 49, of N, in every language: no to a prompt.
    No,
    /// Code 14, of Backspace: the chosen tanks leave their groups.
    Backspace,
    /// Code 26, of `[`: the tank before the one shown, in the group shown.
    Previous,
    /// Code 27, of `]`: the next tank of the group shown.
    Next,
    /// Code 67, of F9: the mouse switches between its counts and the cursor, which the
    /// original gives code 66, F8.
    MouseMode,
    /// Code 63, of F5: the level's state goes to the quicksave. The original has no case
    /// for it.
    Quicksave,
    /// Code 66, of F8: the quicksave is loaded. The original has no case for it.
    Quickload,
    /// Codes 72, 75, 77 and 80, of the arrows and of 8, 4, 6 and 2 on the keypad: the
    /// direction of the arrow is added to the direction code for this step. The value is
    /// the arrow's bit of the code.
    Arrow(Keys),
    /// Any other code. It takes its place on the ring and its step, and does nothing.
    Other,
    /// A code given by its number, as the front end reads every key.
    Scan(u8),
    /// Code 40, of the apostrophe: with Shift, cheat mode's cycle key. The original has no
    /// case for it.
    NextCheat,
    /// Code 43, of the backslash: cheat mode's key that makes the cheat reached. The
    /// original has no case for it.
    Cheat,
}

bitflags::bitflags! {
    /// The keys read as a step takes its code, each by its scan code.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct ModifierKeys: u8 {
        /// The left Shift, scan code 42.
        const LEFT_SHIFT = 1;
        /// The right Shift, scan code 54.
        const RIGHT_SHIFT = 1 << 1;
        /// The left Ctrl, scan code 29.
        const LEFT_CTRL = 1 << 2;
        /// The right Ctrl, scan code 157.
        const RIGHT_CTRL = 1 << 3;
        /// The left Alt, scan code 56. The right Alt is not read.
        const LEFT_ALT = 1 << 4;
        /// Scan code 86, the key a European keyboard has beside the left Shift.
        const EXTRA = 1 << 5;
    }
}

bitflags::bitflags! {
    /// The modifier bits in the high byte of the code a step takes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct Modifiers: u8 {
        /// Either Shift is down.
        const SHIFT = 1;
        /// Either Ctrl is down.
        const CTRL = 1 << 2;
        /// The left Alt is down.
        const LEFT_ALT = 1 << 3;
    }
}

impl ModifierKeys {
    /// The bits these keys put in the high byte of a code. The extra key gives none: the
    /// bit it sets, 32, is cleared again as the step takes the code.
    #[must_use]
    pub fn modifiers(self) -> Modifiers {
        let mut modifiers = Modifiers::empty();
        modifiers.set(
            Modifiers::SHIFT,
            self.intersects(Self::LEFT_SHIFT | Self::RIGHT_SHIFT),
        );
        modifiers.set(
            Modifiers::CTRL,
            self.intersects(Self::LEFT_CTRL | Self::RIGHT_CTRL),
        );
        modifiers.set(Modifiers::LEFT_ALT, self.contains(Self::LEFT_ALT));
        modifiers
    }
}

impl KeyCode {
    /// The code made of scan code `code` for language 3, the disc's: its own number, but Home (199)
    /// and the arrows (200, 203, 205 and 208) give the keypad's 71, 72, 75, 77 and 80.
    #[must_use]
    pub fn of_scan(code: u8) -> Self {
        Self::Scan(match code {
            scan::EXTENDED_HOME => scan::HOME,
            scan::EXTENDED_UP => scan::UP,
            scan::EXTENDED_LEFT => scan::LEFT,
            scan::EXTENDED_RIGHT => scan::RIGHT,
            scan::EXTENDED_DOWN => scan::DOWN,
            own => own,
        })
    }

    /// The code in the low byte, for the codes that have one here.
    #[must_use]
    pub fn number(self) -> Option<u8> {
        match self {
            Self::Home => Some(scan::HOME),
            Self::Pause => Some(scan::P),
            Self::Space => Some(scan::SPACE),
            Self::Stop => Some(scan::S),
            Self::Panel => Some(scan::T),
            Self::Tab => Some(scan::TAB),
            Self::Group(group) => Some(group + scan::ONE),
            Self::ZoomOut => Some(scan::COMMA),
            Self::ZoomIn => Some(scan::FULL_STOP),
            Self::Escape => Some(scan::ESCAPE),
            Self::Yes => Some(scan::Y),
            Self::No => Some(scan::N),
            Self::Backspace => Some(scan::BACKSPACE),
            Self::Previous => Some(scan::LEFT_BRACKET),
            Self::Next => Some(scan::RIGHT_BRACKET),
            Self::MouseMode => Some(scan::F9),
            Self::Quicksave => Some(scan::F5),
            Self::Quickload => Some(scan::F8),
            Self::Arrow(Keys::LEFT) => Some(scan::LEFT),
            Self::Arrow(Keys::RIGHT) => Some(scan::RIGHT),
            Self::Arrow(Keys::UP) => Some(scan::UP),
            Self::Arrow(Keys::DOWN) => Some(scan::DOWN),
            Self::Scan(code) => Some(code),
            Self::NextCheat => Some(scan::APOSTROPHE),
            Self::Cheat => Some(scan::BACKSLASH),
            Self::Arrow(_) | Self::Other => None,
        }
    }
}

/// What a step takes off the ring: a key code in the low byte and the modifier bits in the
/// high byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Taken {
    /// The low byte.
    pub code: KeyCode,
    /// The high byte.
    pub modifiers: Modifiers,
}

impl Taken {
    /// The whole 16-bit code, for a key whose low byte is known.
    #[must_use]
    pub fn whole(self) -> Option<u16> {
        let low = self.code.number()?;
        Some(u16::from_le_bytes([low, self.modifiers.bits()]))
    }
}

/// The key that repeats: the one that went down last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Repeating {
    key: u32,
    code: KeyCode,
    /// When its code next goes on the ring, in milliseconds.
    due: u64,
}

/// The ring of key codes and the repeating key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct KeyQueue {
    ring: VecDeque<KeyCode>,
    repeating: Option<Repeating>,
}

impl KeyQueue {
    /// How many codes the ring holds before it drops the next: one fewer than its 32 bytes.
    pub const ROOM: usize = 31;

    /// How long a held key waits before its first repeat, and between repeats after it,
    /// in milliseconds.
    pub const FIRST_REPEAT: u64 = 250;
    pub const REPEAT: u64 = 125;

    /// The key `key`, whose code is `code`, went down and the poll at `now` milliseconds
    /// found it: the code goes on the ring, and the key becomes the repeating key, due
    /// again 250 ms later.
    pub fn press(&mut self, key: u32, code: KeyCode, now: u64) {
        self.put(code);
        self.repeating = Some(Repeating {
            key,
            code,
            due: now + Self::FIRST_REPEAT,
        });
    }

    /// The key `key` came up: nothing repeats any more when it was the repeating key.
    pub fn release(&mut self, key: u32) {
        if self.repeating.is_some_and(|repeating| repeating.key == key) {
            self.repeating = None;
        }
    }

    /// The poll at `now` milliseconds: the repeating key's code goes on the ring once for
    /// each time it has fallen due, each 125 ms after the one before.
    pub fn poll(&mut self, now: u64) {
        while let Some(repeating) = self.repeating.filter(|repeating| repeating.due <= now) {
            self.put(repeating.code);
            self.repeating = Some(Repeating {
                due: repeating.due + Self::REPEAT,
                ..repeating
            });
        }
    }

    /// Takes the oldest code off the ring, as a step does when it starts, with the modifier bits of
    /// the keys `held` then. With the ring empty and the extra key held the step takes that key's
    /// own code, 86, so the key gives a code every step. `None` when the low byte is 0, whatever
    /// the modifier bits.
    pub fn take(&mut self, held: ModifierKeys) -> Option<Taken> {
        let extra = held
            .contains(ModifierKeys::EXTRA)
            .then_some(KeyCode::of_scan(scan::EXTRA));
        let code = self.ring.pop_front().or(extra)?;
        Some(Taken {
            code,
            modifiers: held.modifiers(),
        })
    }

    /// Empties the ring and forgets the repeating key, as the level's set-up and the start of the
    /// level loop do.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn put(&mut self, code: KeyCode) {
        if self.ring.len() < Self::ROOM {
            self.ring.push_back(code);
        }
    }
}
