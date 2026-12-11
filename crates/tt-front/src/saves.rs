//! The load and save screens: the slots' names, loading a slot and saving to one.

use tt_formats::frontend::ItemKind;
use tt_formats::report::{self, Scope};
use tt_formats::sound::MenuMusic;

use crate::campaign::{Campaign, Name, original_file, save_file};
use crate::font::TextStyle;
use crate::id;
use crate::picture::PLAIN;
use crate::strings::ARE_YOU_SURE;
use crate::typing::{TEXT_CURSOR, Target, Typing, append, length, visible};
use crate::{Asking, FrontEnd, Request};

/// The slots of each screen.
pub(crate) const SLOTS: usize = 10;

/// A name typed for a save stays shorter than this, with the text cursor and one more.
pub(crate) const NAME_LIMIT: usize = 21;

/// The name a save given no name takes.
const UNNAMED: [u16; 5] = [b'?' as u16; 5];

impl FrontEnd<'_> {
    /// The slot of item `index`, a slot of the load or the save screen.
    fn slot_of(&self, index: usize) -> Option<usize> {
        let item = &self.items[index];
        let first = match item.kind {
            ItemKind::LoadSlot => *id::LOAD_SLOTS.start(),
            ItemKind::SaveSlot => *id::SAVE_SLOTS.start(),
            _ => return None,
        };
        let slot = usize::from(item.id.checked_sub(first)?);
        (slot < SLOTS).then_some(slot)
    }

    /// The save in slot `slot`: opentank's file when the slot has one, else the original's
    /// file imported, which writes it out as opentank's and leaves the original's as it is.
    /// A file that is refused gives nothing, and is warned of once a screen.
    fn read_save(&mut self, slot: usize) -> Option<Campaign> {
        let first = || report::first(Scope::Screen, file!(), line!(), &slot);
        if let Some(bytes) = self.storage.read(&save_file(slot)) {
            return Campaign::open(&bytes)
                .inspect_err(|refused| {
                    if first() {
                        tracing::warn!(slot, "the save is not loaded: {refused}");
                    }
                })
                .ok();
        }
        let bytes = self.storage.read(&original_file(slot))?;
        match Campaign::from_original(&bytes) {
            Ok(campaign) => {
                tracing::info!(slot, "the original game's save is imported");
                self.write_save(slot, &campaign);
                Some(campaign)
            }
            Err(why) => {
                if first() {
                    tracing::warn!(slot, "the original game's save is not imported: {why}");
                }
                None
            }
        }
    }

    /// Writes `campaign` as the save in slot `slot`.
    fn write_save(&mut self, slot: usize, campaign: &Campaign) {
        match campaign.seal() {
            Ok(bytes) => self.storage.write(&save_file(slot), &bytes),
            Err(error) => tracing::warn!(slot, "the save is not written: {error}"),
        }
    }

    /// Draws each slot's name, read from its save ([`FrontEnd::read_save`]), centred in its
    /// slot in the plain style, with none for an empty slot. Runs on entering the load or the
    /// save screen and each time the screen is drawn.
    pub(crate) fn show_slot_names(&mut self) {
        for slot in 0..SLOTS {
            self.slot_names[slot] = self
                .read_save(slot)
                .map_or_default(|campaign| campaign.name.characters().to_vec());
        }
        for index in 0..self.items.len() {
            if let Some(slot) = self.slot_of(index) {
                let name = visible(&self.slot_names[slot]).to_vec();
                self.write(index, name, TextStyle::Plain, PLAIN);
            }
        }
    }

    /// Loads slot item `index`: whether the game is tough, the progress, the mode and whether
    /// the game has cheated from its save, then the mode's music (an era's own, or the menus'
    /// for training and the time trial) and its map. A run that forces cheat mode
    /// ([`FrontEnd::force_cheats`]) leaves the game one that has cheated whatever the save
    /// holds. A slot with no save, or one that is refused, does nothing.
    pub(crate) fn load(&mut self, index: usize) {
        let Some(slot) = self.slot_of(index) else {
            return;
        };
        let Some(campaign) = self.read_save(slot) else {
            return;
        };
        self.tough = campaign.tough;
        self.progress = campaign.progress;
        self.mode = campaign.mode;
        self.cheated = campaign.cheated || self.cheats_forced;
        let music = self.mode.era().map_or(MenuMusic::Menus, MenuMusic::Era);
        self.requests.push(Request::Music(music));
        self.open_map();
    }

    /// Starts a save to slot item `index`, emptying the key ring. "ARE YOU SURE? Y/N" comes
    /// before the name is typed when the slot holds a name, or a file of opentank's that is
    /// refused. A file of the original's alone asks nothing, as a save never writes over it.
    pub(crate) fn start_save(&mut self, index: usize) {
        let Some(slot) = self.slot_of(index) else {
            return;
        };
        self.requests.push(Request::EmptyKeyRing);
        if length(&self.slot_names[slot]) > 0 || self.storage.read(&save_file(slot)).is_some() {
            self.asking = Some(Asking::Overwrite { item: index, slot });
            self.write_string(ARE_YOU_SURE);
        } else {
            self.type_save_name(index, slot);
        }
    }

    /// The answer to saving over slot `slot`, item `index`: yes types the name, and no
    /// ends the save as Escape does.
    pub(crate) fn answer_overwrite(&mut self, index: usize, slot: usize, yes: bool) {
        if yes {
            self.type_save_name(index, slot);
        } else {
            let old = self.slot_names[slot].clone();
            self.end_save(index, slot, old, false);
        }
    }

    /// The text cursor after the slot's name, drawn centred in the lit style, and the typing
    /// loop started with a copy of the old name.
    fn type_save_name(&mut self, item: usize, slot: usize) {
        let old = self.slot_names[slot].clone();
        let mut name = old.clone();
        append(&mut name, &[TEXT_CURSOR]);
        self.write(item, visible(&name).to_vec(), TextStyle::Lit, PLAIN);
        self.typing = Some(Typing {
            target: Target::Save { item, slot, old },
            name,
        });
    }

    /// The end of a save to slot `slot`, item `item`, with `name`. When `entered`, an empty
    /// name becomes "?????" and the slot's save is written with whether the game is tough,
    /// the progress, the mode, the name and whether the game has cheated. The slot is drawn
    /// either way, in the lit style on its resting picture.
    pub(crate) fn end_save(&mut self, item: usize, slot: usize, mut name: Vec<u16>, entered: bool) {
        if entered {
            if length(&name) == 0 {
                append(&mut name, &UNNAMED);
            }
            let campaign = Campaign {
                tough: self.tough,
                progress: self.progress,
                mode: self.mode,
                name: Name::of(&name),
                cheated: self.cheated,
            };
            self.write_save(slot, &campaign);
        }
        self.write(item, visible(&name).to_vec(), TextStyle::Lit, PLAIN);
        self.slot_names[slot] = name;
    }
}
