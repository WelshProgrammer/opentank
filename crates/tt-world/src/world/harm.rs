//! Hits: the routine every source of harm calls, the hand-on by kind, a part's shield, the
//! armour with what each kind does once it is harmed, and a boulder against a tank.

use tt_formats::trig::TrigTable;

use super::{LOCAL_PLAYER, World};
use crate::armour::{ArmourClass, HitSlot};
use crate::effect::Explosion;
use crate::liquid::record::Hit;
use crate::local::panel::PanelCall;
use crate::local::speech::Message;
use crate::machine::{Sheep, SheepState};
use crate::object::{Boulder, Flags, Kind, ObjectNumber, PartBits};
use crate::shade::ShadeTable;

/// What a flashing object's first two hit values are multiplied by.
const FLASHING_SCALE: [i16; 2] = [4, 2];

/// The count a flash is left with by a hit of fire, so that the next step ends it.
const FLASH_ENDS: u16 = 1;

/// The most the glow of a hit lasts, and the shade row the hit gives.
const LONGEST_GLOW: i16 = 31;
const HIT_SHADE_ROW: ShadeTable = ShadeTable::Grey;

/// What a total is divided by for the steps of glow, for the effects a boulder throws off
/// and, as a sum of a hit's values, for the steps of a shield's pulse.
const PER_GLOW_STEP: i16 = 32;
const PER_EFFECT: i16 = 64;

/// What each axis of the velocity of an explosion off a harmed boulder is drawn below,
/// and what is taken off it.
const CHIP_SPREAD: u32 = 13_107;
const CHIP_SPREAD_HALF: i32 = 6_553;

/// What a boulder that has fallen on a tank is hit for.
const BOULDER_ON_TANK: i16 = 4_096;

impl World {
    /// Hands a hit to the object at `index` and says whether the object is
    /// destroyed afterwards.
    ///
    /// An [`Flags::INVULNERABLE`] object takes none. A flashing object takes the hit's
    /// first value four times and its second twice, and a fire hit ends its flash on the
    /// next step. A part takes the hit through [`World::hurt_part`], and anything else on
    /// its armour. A part-o-matic's hopper, ring and funnel then share the least strength of
    /// the three, after the panel is told the keyboard player's hopper strength. A
    /// receiver's pieces share theirs the same way, after the panel is told of a hit on the
    /// pointer's receiver.
    pub(super) fn hurt(&mut self, index: usize, hit: Hit, trig: &TrigTable) -> bool {
        let object = &mut self.sim.objects[index];
        if !object.flags.contains(Flags::INVULNERABLE) {
            let mut hit = hit;
            if object.flags.contains(Flags::FLASHING) {
                for (value, scale) in hit.0.iter_mut().zip(FLASHING_SCALE) {
                    *value = value.wrapping_mul(scale);
                }
                if hit.fire() != 0 {
                    object.flash = FLASH_ENDS;
                }
            }
            match object.kind {
                Kind::Part(_) => self.hurt_part(index, hit, trig),
                Kind::Hopper | Kind::Ring | Kind::Funnel => {
                    self.harm(index, hit, trig);
                    self.tell_hopper();
                    self.share_strength(index);
                }
                Kind::Receiver(_) | Kind::ReceiverPiece(_) => {
                    self.tell_receiver_hit(index);
                    self.harm(index, hit, trig);
                    self.share_receiver_strength(index);
                }
                _ => self.harm(index, hit, trig),
            }
        }
        self.sim.objects[index].flags.contains(Flags::DESTROYED)
    }

    /// A hit on a part. A shielded part loses the sum of the hit's values from its shield,
    /// whatever its armour, and pulses for a 32nd of the sum in steps (its low byte). Any
    /// other part takes the hit on its armour. Either way a keyboard player's tank says
    /// [`Message::Hit`].
    fn hurt_part(&mut self, part: usize, hit: Hit, trig: &TrigTable) {
        let tank = self.tank_of(part);
        self.take_on_part(part, hit, trig);
        if let Some(tank) = tank.filter(|tank| self.sim.objects[*tank].owner == Some(LOCAL_PLAYER)) {
            self.speak(tank, Message::Hit);
        }
    }

    fn take_on_part(&mut self, part: usize, hit: Hit, trig: &TrigTable) {
        let marks = &mut self.sim.objects[part].marks;
        if !marks.bits.contains(PartBits::SHIELDED) {
            self.harm(part, hit, trig);
            return;
        }
        let sum = hit.sum();
        if sum != 0 {
            marks.shield = marks.shield.wrapping_sub(sum);
            let [steps, _] = sum.div_euclid(PER_GLOW_STEP).to_le_bytes();
            self.pulse(part, steps);
        }
    }

    /// Warns, once in the level for each object type, of a hit on an armour class past 6,
    /// which has no row in the table of shares.
    fn warn_of_unknown_harm(&self, index: usize, hit: Hit) {
        let object = &self.sim.objects[index];
        let unknown = ArmourClass::try_from(object.armour.class).is_err();
        if unknown && hit.0.iter().any(|value| *value != 0) {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "armour class",
                object.armour.class,
                key = object.type_number,
                object = index,
                kind = ?object.kind,
                type_number = ?object.type_number,
                hit = ?hit.0,
                strength = object.strength
            );
        }
    }

    /// Takes a hit on the armour of the object at `index`.
    ///
    /// Each value that is not 0 takes its share by the armour off the strength, when the
    /// share is above 0, and the shares add up to a total. A total above 0 lights the
    /// object up and has it answer by its kind. Then an object whose strength is below 0 is
    /// destroyed, but for a sheep, which starts dying unless it already is.
    ///
    /// Cheat mode's Stronks and Babanks multiply each share as it comes off the strength
    /// ([`World::cheat_scale`]), and nothing else: the total stays the original's.
    fn harm(&mut self, index: usize, hit: Hit, trig: &TrigTable) {
        let shares = self.sim.cheats.shares;
        let scale = self.cheat_scale(index);
        let object = &mut self.sim.objects[index];
        if object.flags.contains(Flags::INVULNERABLE) {
            return;
        }
        self.warn_of_unknown_harm(index, hit);
        let object = &mut self.sim.objects[index];
        let mut total: i16 = 0;
        for (slot, value) in hit.0.into_iter().enumerate() {
            let taken = object.armour.taken_by(&shares, slot, value);
            if value != 0 && taken > 0 {
                object.strength = object.strength.wrapping_sub(taken.wrapping_mul(scale));
                total = total.wrapping_add(taken);
            }
        }
        if total > 0 {
            self.light_up(index, total);
            self.answer_harm(index, total);
        }
        let object = &self.sim.objects[index];
        if object.strength >= 0 {
            return;
        }
        match object.kind {
            Kind::Sheep(Sheep { dying: true, .. }) => {}
            Kind::Sheep(_) => self.start_dying(index),
            _ => self.wreck(index, trig),
        }
    }

    /// Lights up the object at `index` for a hit that took `total`: it glows for a 32nd of
    /// the total plus 1 steps, [`LONGEST_GLOW`] at most, shaded grey.
    fn light_up(&mut self, index: usize, total: i16) {
        let steps = (total / PER_GLOW_STEP + 1).min(LONGEST_GLOW);
        let object = &mut self.sim.objects[index];
        object.glow.hit = u8::try_from(steps).unwrap_or_default();
        object.shade_row = Some(HIT_SHADE_ROW.number());
    }

    /// What an object does by its kind once a hit has taken `total` off it.
    ///
    /// A boulder no trigger has marked throws off an explosion for every 64 of the total and
    /// one more, each at up to a tenth of a map point a step either way on each axis, less
    /// the boulder's own velocity. A white sheep no trigger has marked is knocked into
    /// [`SheepState::Hit`]. A turret's top piece starts its hit animation. The panel shows
    /// the hit when the part or its tank, the boulder, the sheep or the top piece's holder
    /// is the pointer's object. Last, a part on a keyboard player's tank tells the panel what
    /// was lost, and an object the keyboard player's carrier holds tells it its strength.
    ///
    /// The original also takes the total off a count in the tank's record that every step
    /// zeroes and nothing reads, which is not kept.
    fn answer_harm(&mut self, index: usize, total: i16) {
        self.answer_kind(index, total);
        let parent = self.sim.objects[index].parent;
        let tank = parent.filter(|parent| self.sim.objects[parent.index()].kind == Kind::Tank);
        let carrier = self.crane(LOCAL_PLAYER).map(|crane| crane.carrier);
        if tank.is_some_and(|tank| self.sim.objects[tank.index()].owner == Some(LOCAL_PLAYER)) {
            self.tell_lost(index);
        } else if carrier.is_some() && parent == carrier {
            self.tell_panel(PanelCall::Carrier(Some(self.sim.objects[index].strength)));
        }
    }

    fn answer_kind(&mut self, index: usize, total: i16) {
        match self.sim.objects[index].kind {
            Kind::Part(_) => {
                self.tell_hit(index);
                let parent = self.sim.objects[index].parent;
                if let Some(tank) =
                    parent.filter(|parent| self.sim.objects[parent.index()].kind == Kind::Tank)
                {
                    self.tell_hit(tank.index());
                }
            }
            Kind::Boulder(Boulder { byte_0: 0, number: 0 }) => {
                self.tell_hit(index);
                let object = &self.sim.objects[index];
                let (at, moving) = (object.world.translation(), object.velocity.map(|part| part.0));
                for _ in 0..=total / PER_EFFECT {
                    let Some(chip) = self.make_explosion(Explosion(0)) else {
                        continue;
                    };
                    let velocity = moving.map(|part| {
                        let thrown = i32::try_from(self.sim.random.below(CHIP_SPREAD)).unwrap_or(0);
                        (thrown - CHIP_SPREAD_HALF).wrapping_sub(part)
                    });
                    self.send_effect(chip, at, velocity);
                }
            }
            Kind::Sheep(sheep) if sheep.byte_0 == 0 => {
                self.tell_hit(index);
                if sheep.blackness == Sheep::WHITE {
                    self.change_sheep(index, |record| {
                        record.state = SheepState::Hit;
                        record.just_hit = true;
                    });
                }
            }
            Kind::TurretTop(_) => {
                self.hit_top(index);
                if let Some(parent) = self.sim.objects[index].parent {
                    self.tell_hit(parent.index());
                }
            }
            _ => {}
        }
    }

    /// Gives the hopper, the ring and the funnel of the part-o-matic that the piece at `piece`
    /// belongs to the least strength of the three.
    fn share_strength(&mut self, piece: usize) {
        let record = self.holder_of(piece).and_then(|holder| self.machine_at(holder));
        let Some(record) = record else {
            return;
        };
        let pieces: Vec<usize> = [record.hopper, record.ring, record.funnel]
            .into_iter()
            .flatten()
            .map(ObjectNumber::index)
            .filter(|piece| !self.sim.objects[*piece].gone)
            .collect();
        let least = pieces.iter().map(|piece| self.sim.objects[*piece].strength).min();
        for piece in pieces {
            self.sim.objects[piece].strength = least.unwrap_or_default();
        }
    }

    /// A boulder against a tank: each part, last first, is hit for the boulder's strength
    /// shared among the parts, and one the hit destroys is flattened. The boulder is then
    /// hit for [`BOULDER_ON_TANK`]. The original leaves each hit's seventh value as its stack
    /// held it; here it is 0.
    pub(super) fn boulder_on_tank(&mut self, boulder: usize, tank: usize, trig: &TrigTable) {
        let parts: Vec<usize> = self.sim.objects[tank]
            .parts()
            .iter()
            .map(|part| part.index())
            .collect();
        let count = i16::try_from(parts.len()).unwrap_or(i16::MAX);
        let each = self.sim.objects[boulder]
            .strength
            .checked_div(count)
            .unwrap_or_default();
        for part in parts.into_iter().rev() {
            if self.hurt(part, Hit::of(HitSlot::Impact.raw(), each), trig) {
                self.flatten(part);
            }
        }
        self.hurt(boulder, Hit::of(HitSlot::Impact.raw(), BOULDER_ON_TANK), trig);
    }
}
