//! What the radar map plots over its picture of the ground: a dot for each
//! object it shows, picked by the object's kind, owner and group.

mod ground;

use tt_formats::Fixed;
use tt_formats::player::Player;

use super::{CAMPAIGN_PLAYER, LOCAL_PLAYER, NO_OWNER, World};
use crate::local::panel::PanelCall;
use crate::machine::Sheep;
use crate::object::Kind;
use crate::sound::Sample;

pub use ground::QuicksandShifts;

/// What a dot of the radar map stands for. [`DotKind::number`] gives the dot's number in
/// the original's table of dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DotKind {
    /// Dots 0 to 3: a keyboard player's tank whose chain is neither 0 to 5 nor 255. The dot
    /// is its owner's number.
    Ungrouped(Player),
    /// Dots 4 to 7, 4 + the owner: a part-o-matic. The plotter takes an owner above 3 as the
    /// dot itself.
    Machine(Player),
    /// Dots 8 to 11, 8 + the owner: another player's flyer, and the keyboard player's eye at
    /// a zoom of 65,536.
    Flyer(Player),
    /// Dots 12 to 15, 12 + the owner: another player's tank.
    Tank(Player),
    /// Dots 16 to 21, 16 + the chain: a keyboard player's tank in group 0 to 5. The chain
    /// number is the group only for player 0, whose chains come first.
    OwnTank(u8),
    /// Dots 22 to 31, 22 + the count: another player's tank beaming in, 3 × 3 up to 15 × 15
    /// and back.
    Beaming(u8),
    /// Dot 32: a chosen tank, on alternate redraws.
    Chosen,
    /// Dot 33: a part-o-matic whose hopper strength fell, on alternate redraws.
    MachineFell,
    /// Dot 34: a receiver.
    Receiver,
    /// Dot 35: the turret's holder.
    Turret,
    /// Dot 36: a sheep.
    Sheep,
    /// Dot 37: a black sheep, whose blackness is 32,767.
    BlackSheep,
    /// Dot 255: a keyboard player's tank on chain 255, which reads past the table and draws
    /// nothing.
    NoChain,
}

impl DotKind {
    /// The dot's number in the original's table of dots, which the size picks a row of.
    #[must_use]
    pub fn number(self) -> u8 {
        const MACHINES: u8 = 4;
        const FLYERS: u8 = 8;
        const TANKS: u8 = 12;
        const OWN_TANKS: u8 = 16;
        const BEAMING: u8 = 22;
        match self {
            Self::Machine(owner) if owner.raw() < MACHINES => MACHINES + owner.raw(),
            Self::Ungrouped(owner) | Self::Machine(owner) => owner.raw(),
            Self::Flyer(owner) => FLYERS.wrapping_add(owner.raw()),
            Self::Tank(owner) => TANKS.wrapping_add(owner.raw()),
            Self::OwnTank(chain) => OWN_TANKS.wrapping_add(chain),
            Self::Beaming(count) => BEAMING.wrapping_add(count),
            Self::Chosen => 32,
            Self::MachineFell => 33,
            Self::Receiver => 34,
            Self::Turret => 35,
            Self::Sheep => 36,
            Self::BlackSheep => 37,
            Self::NoChain => 255,
        }
    }
}

/// The beaming-in dot's count runs from 0 to this.
const LAST_BLINK: u8 = 9;

/// A dot for the radar map: what it stands for and the map point it stands on, x and z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dot {
    /// What the dot stands for, which gives its number.
    pub kind: DotKind,
    /// The x of the position, in whole map points toward 0.
    pub x: i32,
    /// The z, the same way.
    pub z: i32,
}

/// The two bytes the plotters flip on each redraw: the part-o-matic's and the chosen
/// tanks'.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Blinks {
    machine: bool,
    chosen: bool,
}

impl World {
    /// The dots of one redraw of the radar map, in the order they are drawn, oldest object
    /// first within each kind:
    ///
    /// 1. the turrets;
    /// 2. the sheep no trigger has marked;
    /// 3. the owned part-o-matics, each watched as it goes; one whose hopper's strength
    ///    fell tells the panel and blinks [`DotKind::MachineFell`] on alternate redraws;
    /// 4. the receivers;
    /// 5. the owned tanks ([`World::plot_tanks`]);
    /// 6. the flyers of the other players.
    ///
    /// Whoever draws the dots then adds the keyboard player's eye, at a zoom of 65,536. The
    /// two blinks start each level off, where the original carries them over from the last
    /// level.
    pub(crate) fn radar_dots(&mut self) -> Vec<Dot> {
        let mut dots = Vec::new();
        let at = |object: &crate::Object| {
            let [x, _, z] = object.world.translation();
            (x / Fixed::ONE.0, z / Fixed::ONE.0)
        };
        for object in self.sim.objects.iter().filter(|object| !object.gone) {
            if let (Kind::TurretHolder(_), (x, z)) = (object.kind, at(object)) {
                dots.push(Dot {
                    kind: DotKind::Turret,
                    x,
                    z,
                });
            }
        }
        for object in self.sim.objects.iter().filter(|object| !object.gone) {
            if let Kind::Sheep(sheep) = object.kind
                && sheep.byte_0 == 0
            {
                let kind = if sheep.blackness == Sheep::BLACK {
                    DotKind::BlackSheep
                } else {
                    DotKind::Sheep
                };
                let (x, z) = at(object);
                dots.push(Dot { kind, x, z });
            }
        }
        let hopper = self.hopper(CAMPAIGN_PLAYER);
        let mut playing = self.local.speech.is_playing();
        for index in 0..self.sim.objects.len() {
            let Kind::Machine(machine) = self.sim.objects[index].kind else {
                continue;
            };
            if self.sim.objects[index].gone || machine.owner == NO_OWNER {
                continue;
            }
            let fell = self.watch_machine(index, hopper, &mut playing);
            let own = DotKind::Machine(machine.owner);
            let kind = if fell {
                self.tell_panel(PanelCall::Hopper(hopper));
                if self.local.radar_blinks.machine {
                    DotKind::MachineFell
                } else {
                    own
                }
            } else {
                own
            };
            let (x, z) = at(&self.sim.objects[index]);
            dots.push(Dot { kind, x, z });
        }
        self.local.radar_blinks.machine = !self.local.radar_blinks.machine;
        for object in self.sim.objects.iter().filter(|object| !object.gone) {
            if let Kind::Receiver(_) = object.kind {
                let (x, z) = at(object);
                dots.push(Dot {
                    kind: DotKind::Receiver,
                    x,
                    z,
                });
            }
        }
        self.plot_tanks(&mut dots, &mut playing);
        for object in self.sim.objects.iter().filter(|object| !object.gone) {
            if object.kind == Kind::Flyer
                && let Some(owner) = object
                    .owner
                    .filter(|owner| *owner != NO_OWNER && *owner != LOCAL_PLAYER)
            {
                let (x, z) = at(object);
                dots.push(Dot {
                    kind: DotKind::Flyer(owner),
                    x,
                    z,
                });
            }
        }
        self.local.speech.set_playing(playing);
        dots
    }

    /// The tanks' dots for [`World::radar_dots`], in the order of the tank records.
    ///
    /// The keyboard player's tanks show by group. Another player's tank beaming in grows
    /// through [`DotKind::Beaming`]'s sizes, and the start of each cycle sounds
    /// [`Sample::BEAMING_WARNING`] if nothing is speaking. The chosen tanks are then plotted
    /// again, as [`DotKind::Chosen`] on alternate redraws.
    fn plot_tanks(&mut self, dots: &mut Vec<Dot>, playing: &mut bool) {
        let mut sound = false;
        for slot in 0..self.sim.driving.tanks.len() {
            let Some(tank) = self.sim.driving.tanks[slot].0 else {
                continue;
            };
            let object = &self.sim.objects[tank.index()];
            let Some(owner) = object.owner.filter(|owner| *owner != NO_OWNER) else {
                continue;
            };
            if object.gone {
                continue;
            }
            let [x, _, z] = object.world.translation().map(|value| value / Fixed::ONE.0);
            let kind = if owner == LOCAL_PLAYER {
                self.own_dot(tank.index(), owner)
            } else if self.sim.driving.tanks[slot].1.beaming_in {
                let driver = &mut self.sim.driving.tanks[slot].1;
                let count = driver.radar_blink;
                if count == 0 && !*playing {
                    sound = true;
                    *playing = true;
                }
                driver.radar_blink = if count >= LAST_BLINK { 0 } else { count + 1 };
                DotKind::Beaming(count)
            } else {
                DotKind::Tank(owner)
            };
            dots.push(Dot { kind, x, z });
        }
        if sound {
            self.warn(Sample::BEAMING_WARNING, None);
        }
        if self.local.selection.tanks().is_empty() {
            return;
        }
        for tank in self.local.selection.tanks().to_vec() {
            let Some(object) = self.sim.objects.get(tank.index()) else {
                continue;
            };
            if object.kind != Kind::Tank || object.owner != Some(LOCAL_PLAYER) {
                continue;
            }
            let [x, _, z] = object.world.translation().map(|value| value / Fixed::ONE.0);
            let kind = if self.local.radar_blinks.chosen {
                DotKind::Chosen
            } else {
                self.own_dot(tank.index(), LOCAL_PLAYER)
            };
            dots.push(Dot { kind, x, z });
        }
        self.local.radar_blinks.chosen = !self.local.radar_blinks.chosen;
    }

    /// The dot of the keyboard player's tank at `tank` by its chain.
    fn own_dot(&self, tank: usize, owner: Player) -> DotKind {
        match self.chain_of(tank) {
            Some(chain @ 0..=5) => DotKind::OwnTank(chain),
            Some(_) => DotKind::Ungrouped(owner),
            None => DotKind::NoChain,
        }
    }
}
