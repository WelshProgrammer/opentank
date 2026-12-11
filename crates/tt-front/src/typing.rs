//! Typing a name, for a save slot or a high score, and the key map that gives each key code
//! its character.

use crate::font::TextStyle;
use crate::key::{BACKSPACE, ENTER, ESCAPE};
use crate::picture::PLAIN;
use crate::{FrontEnd, Request};

/// The entries of the key map, each two 16-bit characters.
pub(crate) const KEY_MAP_ENTRIES: usize = 501;

/// The key map of US English, the language the disc's settings pick.
const KEY_MAP: &str = "usamap.txt";

/// The text cursor kept at the end of a name while it is typed.
pub(crate) const TEXT_CURSOR: u16 = b'*' as u16;

/// What a name is typed for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// Save slot `slot`, item `item`, whose name was `old`.
    Save { item: usize, slot: usize, old: Vec<u16> },
    /// The name cell of row `row` of the high score table, item `item`.
    Score { item: usize, row: usize },
}

/// A name being typed: the 16-bit text, ending at its first 0, with the text cursor at its
/// end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Typing {
    pub(crate) target: Target,
    pub(crate) name: Vec<u16>,
}

/// The characters of `text` up to its first 0.
pub(crate) fn visible(text: &[u16]) -> &[u16] {
    &text[..length(text)]
}

/// The length of `text` up to its first 0.
pub(crate) fn length(text: &[u16]) -> usize {
    text.iter()
        .position(|character| *character == 0)
        .unwrap_or(text.len())
}

/// Sets character `at` of `text`, which grows to hold it.
pub(crate) fn set(text: &mut Vec<u16>, at: usize, character: u16) {
    if text.len() <= at {
        text.resize(at + 1, 0);
    }
    text[at] = character;
}

/// Appends `characters` to `text` at its first 0.
pub(crate) fn append(text: &mut Vec<u16>, characters: &[u16]) {
    for character in characters {
        let at = length(text);
        set(text, at, *character);
    }
}

impl FrontEnd<'_> {
    /// Reads the first 2,004 bytes of the key map file over the table as the menus start. A
    /// missing file leaves the table as it was.
    pub(crate) fn read_key_map(&mut self) {
        let Some(bytes) = self.storage.read(KEY_MAP) else {
            return;
        };
        for (entry, pair) in self.key_map.iter_mut().zip(bytes.as_chunks::<2>().0) {
            *entry = u16::from_le_bytes(*pair);
        }
    }

    /// The characters key code `code` types: entry `code` of the key map up to
    /// its first 0, when the code is below 501 and the entry's first character is not 0.
    /// Shift puts the code at 256 more, and Ctrl and Alt put it past the table.
    fn character(&self, code: u16) -> &[u16] {
        let at = usize::from(code) * 2;
        match self.key_map.get(at..at + 2) {
            Some(entry) if entry[0] != 0 => visible(entry),
            _ => &[],
        }
    }

    /// One round of typing with `key`, then the name drawn again. Escape and Enter end it, and
    /// Backspace removes the character before the cursor. Any other code adds its characters
    /// before the cursor while the name and cursor, in the lit font, are narrower than the
    /// item less one cursor. A save's name also stays under 21 characters counting the cursor
    /// and one more.
    pub(crate) fn type_key(&mut self, key: Option<u16>) {
        let Some(mut typing) = self.typing.take() else {
            return;
        };
        let item = match typing.target {
            Target::Save { item, .. } | Target::Score { item, .. } => item,
        };
        let length = length(&typing.name);
        match key.unwrap_or(0) {
            0 => {}
            ESCAPE => return self.end_typing(typing, false),
            ENTER => {
                if length > 0 {
                    typing.name[length - 1] = 0;
                }
                return self.end_typing(typing, true);
            }
            BACKSPACE => {
                if length > 1 {
                    typing.name[length - 1] = 0;
                    typing.name[length - 2] = TEXT_CURSOR;
                }
            }
            code => {
                let font = self.assets.font(TextStyle::Lit.font());
                let width = i32::from(font.width(visible(&typing.name)));
                let room = i32::from(self.items[item].place.w) - i32::from(font.width(&[TEXT_CURSOR]));
                let short =
                    matches!(typing.target, Target::Score { .. }) || length + 1 < crate::saves::NAME_LIMIT;
                if width < room && short {
                    let characters = self.character(code).to_vec();
                    if length > 0 {
                        typing.name[length - 1] = 0;
                    }
                    append(&mut typing.name, &characters);
                    append(&mut typing.name, &[TEXT_CURSOR]);
                }
            }
        }
        self.write(item, visible(&typing.name).to_vec(), TextStyle::Lit, PLAIN);
        self.typing = Some(typing);
    }

    /// The end of the typing loop, by Enter when `entered`, else by Escape, with the
    /// system's cursor put back where the pointer was held.
    fn end_typing(&mut self, typing: Typing, entered: bool) {
        self.requests
            .push(Request::WarpPointer(self.pointer.0, self.pointer.1));
        match typing.target {
            Target::Save { item, slot, old } => {
                let name = if entered { typing.name } else { old };
                self.end_save(item, slot, name, entered);
            }
            Target::Score { row, .. } => {
                let name = if entered { typing.name } else { Vec::new() };
                self.end_score(row, &name);
            }
        }
    }
}
