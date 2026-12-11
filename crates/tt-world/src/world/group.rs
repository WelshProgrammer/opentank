//! The keyboard player's groups of tanks: the chains tanks are filed on and taken off,
//! the radar colour of each, and the panel's group keys.

use super::{LOCAL_PLAYER, World};
use crate::local::panel::PanelCall;
use crate::local::speech::Message;
use crate::marker::MarkerAnimation;
use crate::object::{ObjectNumber, TeamColour};

/// The chains a player files tanks on: groups 0 to 5, then slot 6, where a tank in no
/// group goes.
pub(crate) const SLOTS: usize = 7;

/// The slot of a tank in no group.
pub(crate) const UNGROUPED: u8 = 6;

/// The radar colour of each slot of the keyboard player's tanks, as palette entries.
pub(super) const SLOT_COLOURS: [u8; SLOTS] = [54, 103, 114, 66, 138, 78, 0];

impl World {
    /// The tanks of the keyboard player's chain `slot`, the one filed last first.
    #[must_use]
    pub fn group(&self, slot: u8) -> &[ObjectNumber] {
        self.local
            .groups
            .get(usize::from(slot))
            .map_or(&[], Vec::as_slice)
    }

    /// The slot of the chain the tank at `tank` is on. A tank with a radar is always on a
    /// chain, and one without shows no marker, so the [`UNGROUPED`] given for a tank on no
    /// chain is never used.
    pub(super) fn slot_of(&self, tank: usize) -> u8 {
        let on = |chain: &Vec<ObjectNumber>| chain.iter().any(|filed| filed.index() == tank);
        let slot = self
            .local
            .groups
            .iter()
            .position(on)
            .unwrap_or(usize::from(UNGROUPED));
        u8::try_from(slot).unwrap_or(UNGROUPED)
    }

    /// The chain the tank at `tank` is on, or `None` for one on no chain.
    pub(super) fn chain_of(&self, tank: usize) -> Option<u8> {
        let on = |chain: &Vec<ObjectNumber>| chain.iter().any(|filed| filed.index() == tank);
        self.local
            .groups
            .iter()
            .position(on)
            .and_then(|slot| u8::try_from(slot).ok())
    }

    /// Takes `tank` off the chain it is on.
    pub(super) fn unfile(&mut self, tank: usize) {
        for chain in &mut self.local.groups {
            chain.retain(|filed| filed.index() != tank);
        }
    }

    /// Files `tank` in `slot`: a tank of the keyboard player has its radar take the slot's
    /// colour and goes at the head of the slot's chain; any other tank's radar takes its
    /// owner's colour and the tank goes on its own player's chains, which are not kept.
    ///
    /// The original files a tank without taking it off a chain it is already on, which
    /// leaves both chains joined through it. Here it is taken off first.
    pub(super) fn file(&mut self, tank: ObjectNumber, slot: u8) {
        let owner = self.sim.objects[tank.index()].owner;
        let colour = if owner == Some(LOCAL_PLAYER) {
            SLOT_COLOURS
                .get(usize::from(slot))
                .map(|colour| TeamColour::Entry(*colour))
        } else {
            owner.map(TeamColour::Player)
        };
        if let Some(radar) = self.radar_of(tank.index()) {
            self.sim.objects[radar].colour = colour;
        }
        self.unfile(tank.index());
        if owner == Some(LOCAL_PLAYER) && usize::from(slot) < SLOTS {
            self.local.groups[usize::from(slot)].insert(0, tank);
        }
    }

    /// The key or panel button of `group`: the selection is emptied and every tank of the
    /// keyboard player's chain `group` is chosen, the one filed last first, and the panel is
    /// told.
    pub(crate) fn choose_group(&mut self, group: u8) {
        self.drop_all();
        for tank in self.group(group).to_vec() {
            self.choose_tank(tank);
        }
        self.tell_panel(PanelCall::Refresh);
    }

    /// Shift with 1 to 6 for `group`: every tank of the group leaves it, then each chosen
    /// tank, in the order of the selection, joins it and shows the group's chosen marker.
    /// The panel is told and the last chosen tank says [`Message::Grouped`].
    pub fn fill_group(&mut self, group: u8) {
        for tank in self.group(group).to_vec() {
            self.file(tank, UNGROUPED);
        }
        let chosen = self.local.selection.tanks().to_vec();
        for tank in &chosen {
            if self
                .sim
                .objects
                .get(tank.index())
                .is_none_or(|object| object.gone)
            {
                continue;
            }
            self.file(*tank, group);
            self.mark_chosen(tank.index());
        }
        self.tell_panel(PanelCall::Refresh);
        if let Some(last) = chosen.last().filter(|tank| !self.sim.objects[tank.index()].gone) {
            self.speak(last.index(), Message::Grouped);
        }
    }

    /// Backspace: each chosen tank, in the order of the selection, leaves its group, and
    /// then the selection is emptied.
    pub fn leave_groups(&mut self) {
        for tank in self.local.selection.tanks().to_vec() {
            if self
                .sim
                .objects
                .get(tank.index())
                .is_some_and(|object| !object.gone)
            {
                self.file(tank, UNGROUPED);
            }
        }
        self.drop_all();
    }

    /// The tank after `tank` on the chain it is on, towards the oldest, or `None` at the
    /// chain's end or for an object on no chain.
    pub(super) fn after_on_chain(&self, tank: ObjectNumber) -> Option<ObjectNumber> {
        self.local.groups.iter().find_map(|chain| {
            let at = chain.iter().position(|filed| *filed == tank)?;
            Some(chain.get(at + 1).copied())
        })?
    }

    /// The tank before `tank` on the chain it is on, towards the newest, or `None` at the
    /// chain's head or for an object on no chain.
    pub(super) fn before_on_chain(&self, tank: ObjectNumber) -> Option<ObjectNumber> {
        self.local.groups.iter().find_map(|chain| {
            let at = chain.iter().position(|filed| *filed == tank)?;
            Some(at.checked_sub(1).map(|before| chain[before]))
        })?
    }

    /// Starts the chosen marker on the radar of the tank at `tank`: the marker animation of
    /// its slot as the group, and its rank.
    pub(super) fn mark_chosen(&mut self, tank: usize) {
        let slot = self.slot_of(tank);
        self.mark_radar(tank, |rank| MarkerAnimation::Group { group: slot, rank });
    }
}
