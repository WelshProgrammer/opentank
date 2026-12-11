//! The object the panel's picture window shows: the object the pointer was last over or
//! chose and the one before it, and the panel calls that follow them.

use tt_formats::objects::{Eras, Part};
use tt_formats::player::Player;

use super::{LOCAL_PLAYER, NO_OWNER, Setting, World};

use crate::local::panel::{BarTank, Bars, Length, PanelCall, PartBar};
use crate::object::{Boulder, Kind, ObjectNumber};

/// The chain the picture window gives another player's tank with a radar: that player's
/// last slot, slot 6 of the 7 each player has.
const OTHER_SLOT: u8 = 6;
const CHAINS_PER_PLAYER: u8 = 7;

/// The era a part of no era is given.
const SHARED_ERA: u8 = 4;

/// The pointer's object and the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Pointed {
    now: Option<ObjectNumber>,
    before: Option<ObjectNumber>,
}

impl World {
    /// The object the panel's picture window shows.
    #[must_use]
    pub fn pointed(&self) -> Option<ObjectNumber> {
        self.local.pointed.now
    }

    /// With an object other than the pointer's, the pointer's becomes the one before and
    /// `object` the pointer's, and the panel is told. With none, when the
    /// one before differs, it becomes the pointer's again and the panel is told.
    pub(super) fn point_panel_at(&mut self, object: Option<ObjectNumber>) {
        match object {
            Some(object) if Some(object) == self.local.pointed.now => {}
            Some(object) => {
                self.local.pointed.before = self.local.pointed.now;
                self.local.pointed.now = Some(object);
                self.tell_panel(PanelCall::Refresh);
            }
            None if self.local.pointed.before != self.local.pointed.now => {
                self.local.pointed.now = self.local.pointed.before;
                self.tell_panel(PanelCall::Refresh);
            }
            None => {}
        }
    }

    /// Unless `object` is the pointer's object already, it becomes it and the panel is
    /// told. The one before is left as it was.
    pub(super) fn pick_for_panel(&mut self, object: usize) {
        let object = ObjectNumber::new(object);
        if object != self.local.pointed.now {
            self.local.pointed.now = object;
            self.tell_panel(PanelCall::Picked);
        }
    }

    /// `]` for group `g`, the group shown. When the keyboard player's chain
    /// `g` has tanks, the one before becomes the chain's head when it is
    /// none, and then the pointer's object and the one before both become the tank after
    /// the one before on whatever chain it is on, or the head when there is none. So the
    /// group is walked from the newest to the oldest, round again. With no tanks the
    /// pointer's object is dropped. Either way the panel is told.
    pub fn next_in_group(&mut self, group: u8) {
        let Some(head) = self.group(group).first().copied() else {
            self.drop_pointed();
            self.tell_panel(PanelCall::Refresh);
            return;
        };
        let before = *self.local.pointed.before.get_or_insert(head);
        let next = self.after_on_chain(before).unwrap_or(head);
        self.local.pointed = Pointed {
            now: Some(next),
            before: Some(next),
        };
        self.tell_panel(PanelCall::Refresh);
    }

    /// `[` for group `g`, the group shown. With no tanks on the keyboard
    /// player's chain `g` nothing happens. Otherwise the pointer's object, or the chain's
    /// head when there is none, gives way to the tank before it on whatever chain it is
    /// on, or to the last tank of chain `g` when there is none, and the panel is told.
    /// The one before is left alone, so the next `]` steps on from wherever
    /// `]` last left it.
    pub fn previous_in_group(&mut self, group: u8) {
        let chain = self.group(group);
        let (Some(head), Some(last)) = (chain.first().copied(), chain.last().copied()) else {
            return;
        };
        let from = self.local.pointed.now.unwrap_or(head);
        self.local.pointed.now = Some(self.before_on_chain(from).unwrap_or(last));
        self.tell_panel(PanelCall::Refresh);
    }

    /// Drops the pointer's object and tells the panel.
    pub(super) fn drop_pointed(&mut self) {
        self.local.pointed.now = None;
        self.tell_panel(PanelCall::Refresh);
    }

    /// What choosing `tank` does to the pointer's object: the tank becomes
    /// both the pointer's object and the one before, with nothing told to the panel.
    pub(super) fn point_at_chosen(&mut self, tank: ObjectNumber) {
        self.local.pointed = Pointed {
            now: Some(tank),
            before: Some(tank),
        };
    }

    /// What `tank` leaving the selection does to the pointer's object: the pointer's
    /// object is dropped when it is the tank. The one before keeps the tank, so a later
    /// `point_panel_at(None)` brings it back.
    pub(super) fn unpoint_chosen(&mut self, tank: ObjectNumber) {
        if self.local.pointed.now == Some(tank) {
            self.drop_pointed();
        }
    }

    /// Whether the pointer's object is among the chosen tanks.
    #[must_use]
    pub fn pointed_is_chosen(&self) -> bool {
        self.local
            .pointed
            .now
            .is_some_and(|object| self.local.selection.contains(object))
    }

    /// What the picture window reads when the pointer's object is a tank, `None` for any other
    /// object or none. A tank on no chain gives chain 255.
    #[must_use]
    pub fn bar_tank(&self) -> Option<BarTank> {
        let index = self.local.pointed.now?.index();
        let object = self
            .sim
            .objects
            .get(index)
            .filter(|object| object.kind == Kind::Tank)?;
        Some(match object.owner.filter(|owner| *owner != NO_OWNER) {
            None => BarTank::Nobodys,
            Some(LOCAL_PLAYER) => BarTank::Owned(self.chain_of(index).unwrap_or(u8::MAX)),
            Some(owner) if self.radar_of(index).is_some() => BarTank::Owned(
                CHAINS_PER_PLAYER
                    .wrapping_mul(owner.raw())
                    .wrapping_add(OTHER_SLOT),
            ),
            Some(_) => BarTank::Owned(u8::MAX),
        })
    }

    /// The strength bars of the pointer's object, by its kind, `None` for a
    /// kind that has none.
    ///
    /// A part, a boulder and a sheep give their own strength out of 1,024, and the crystal
    /// no length. A receiver gives the strength of its first child out of 2,048, and a
    /// turret that of its top piece at a tenth of a pixel each, or 0 once the top has gone.
    /// A tank gives a bar for each part, with the era of each from `eras`.
    #[must_use]
    pub fn bars(&self, eras: &Eras) -> Option<Bars> {
        let index = self.local.pointed.now?.index();
        let object = self.sim.objects.get(index)?;
        let one = match object.kind {
            Kind::Part(_) | Kind::Sheep(_) | Kind::Boulder(Boulder { number: 0, .. }) => {
                Length::OutOf1024(object.strength)
            }
            Kind::Boulder(_) => Length::Nothing,
            Kind::Receiver(_) => {
                let child = object.children().first();
                Length::OutOf2048(child.map_or(0, |child| self.sim.objects[child.index()].strength))
            }
            Kind::TurretHolder(turret) => {
                let top = turret.top.and_then(|top| self.sim.objects.get(top.index()));
                Length::Tenth(top.filter(|top| !top.gone).map_or(0, |top| top.strength))
            }
            Kind::Tank => {
                let own = self
                    .player_era(LOCAL_PLAYER)
                    .map_or(SHARED_ERA, tt_formats::era::EraSet::raw);
                let parts = object.parts().iter().map(|part| {
                    let part = &self.sim.objects[part.index()];
                    let era = match part.kind {
                        Kind::Part(kind) => self.era_by(kind, eras),
                        _ => SHARED_ERA,
                    };
                    PartBar {
                        strength: part.strength,
                        halved: self.sim.setting == Setting::Standard && era != own,
                    }
                });
                return Some(Bars::Parts(parts.collect()));
            }
            _ => return None,
        };
        Some(Bars::One(one))
    }

    /// The era of a part of kind `part`: a radar dish's player's era, or the era table's.
    fn era_by(&self, part: Part, eras: &Eras) -> u8 {
        let set = match part {
            Part::Radar(player) => self.player_era(Player::new(player)),
            other => eras.set_of(other),
        };
        set.map_or(SHARED_ERA, tt_formats::era::EraSet::raw)
    }

    /// The start of the picture window's frame: the object before is dropped when the last
    /// step freed it.
    pub(crate) fn forget_freed_pointed(&mut self) {
        if self
            .local
            .pointed
            .before
            .is_some_and(|before| self.was_freed(before))
        {
            self.local.pointed.before = None;
        }
    }

    /// Drops the pointer's object without telling the panel, as the picture window's frame
    /// does while the keyboard player has a flyer and the stock gauge is marked to draw.
    pub(crate) fn clear_pointed(&mut self) {
        self.local.pointed.now = None;
    }

    /// From a hit: the panel is told when `object` is the pointer's object.
    pub(super) fn tell_hit(&mut self, object: usize) {
        if ObjectNumber::new(object).is_some_and(|object| Some(object) == self.local.pointed.now) {
            self.tell_panel(PanelCall::Hit);
        }
    }

    /// From a hit on a part of the keyboard player's tank and from a tank losing a part:
    /// the panel is told when `object` is the pointer's object.
    pub(super) fn tell_lost(&mut self, object: usize) {
        if ObjectNumber::new(object).is_some_and(|object| Some(object) == self.local.pointed.now) {
            self.tell_panel(PanelCall::Lost);
        }
    }

    /// Before a receiver or one of its pieces is hit: the panel is told when the holder or
    /// one of its three pieces is the pointer's object.
    pub(super) fn tell_receiver_hit(&mut self, piece: usize) {
        let holder = match self.sim.objects[piece].kind {
            Kind::Receiver(_) => Some(piece),
            _ => self.sim.objects[piece].parent.map(ObjectNumber::index),
        };
        let Some(holder) = holder else {
            return;
        };
        let mut four = vec![holder];
        four.extend(self.receiver_pieces(holder).into_iter().flatten());
        let pointed = self.local.pointed.now.map(ObjectNumber::index);
        if four.iter().any(|piece| Some(*piece) == pointed) {
            self.tell_panel(PanelCall::PieceHit);
        }
    }
}
