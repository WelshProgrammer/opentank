//! What a tank does with the item it carries: the use-item order and the countdown that
//! stands in for it, and the delivery of a resource block to its owner's part-o-matic.

use tt_formats::Fixed;
use tt_formats::objects::ObjectClass;
use tt_maths::{Matrix, Turn, TurnOrder, float_term, length, rounded, single, unit};

use super::attack::Acting;
use super::{Tables, World};
use crate::drive::DriveFlags;
use crate::effect::{EffectFlags, Routine};
use crate::object::ObjectNumber;

/// The count the countdown of a carried item starts from and starts again from, and the
/// six bits it is kept in.
const ITEM_COUNT: u8 = 20;
const COUNT_BITS: u8 = 63;

/// The squared distance in x and z, over 65,536, under which a resource block is close
/// enough to its owner's part-o-matic to be delivered: 10 map points.
const DELIVERY_REACH: i32 = 6_553_600;

/// The length in x and z a thrown block covers in a step of its life.
const THROWN_PER_STEP: i32 = 32_768;

/// The scale on each axis of the thrown block's turn each step, and that turn's y angle.
const THROWN_SCALE: i32 = 63_569;
const THROWN_SPIN: i16 = 193;

/// What the thrown block's velocity is scaled by, and the factor of its rise.
const THROWN_SPEED: i32 = 32_768;
const RISE: i32 = 8_192;

impl World {
    /// Takes in and carries out the use of the item the tank would put down next, the first
    /// of the orders looked at each step.
    ///
    /// With nothing carried the use ends. A carried item that is gone keeps the use going,
    /// so it runs again on the next step. Otherwise a resource block is delivered when it is
    /// close enough to its owner's part-o-matic, anything else is put down, and the use
    /// ends. The original's look for a nearby switch for a transmitter changes nothing.
    pub(super) fn step_item(&mut self, tank: Acting<'_>, tables: &Tables<'_>) {
        use DriveFlags as F;
        let flags = &mut self.sim.driving.tanks[tank.number.index()].1.flags;
        if flags.contains(F::ITEM_ASKED) {
            flags.remove(F::ITEM_ASKED);
            flags.insert(F::USING_ITEM);
        }
        if !flags.contains(F::USING_ITEM) {
            return;
        }
        let Some(item) = self.sim.objects[tank.index]
            .cargo()
            .last()
            .copied()
            .map(ObjectNumber::index)
        else {
            self.sim.driving.tanks[tank.number.index()]
                .1
                .flags
                .remove(F::USING_ITEM);
            return;
        };
        if self.sim.objects[item].gone {
            return;
        }
        if self.kind_of(item) == ObjectClass::Crate {
            self.deliver(tank.index, item, tables);
        } else {
            self.unload(tank.index, tables.trig);
        }
        self.sim.driving.tanks[tank.number.index()]
            .1
            .flags
            .remove(F::USING_ITEM);
    }

    /// While the tank carries an item other than a transmitter, a countdown loses 1 a step,
    /// wrapping from 0 to 63, and each time it reaches 0 it starts again from 20 and asks
    /// for the item to be used. The maker leaves 20, and a new load does not set it back.
    pub(super) fn count_item(&mut self, tank: Acting<'_>) {
        let carried = self.sim.objects[tank.index]
            .cargo()
            .last()
            .copied()
            .map(ObjectNumber::index);
        if carried.is_none_or(|item| self.kind_of(item) == ObjectClass::Transmitter) {
            return;
        }
        let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
        driver.item_count = driver.item_count.wrapping_sub(1) & COUNT_BITS;
        if driver.item_count == 0 {
            driver.item_count = ITEM_COUNT;
            driver.flags.insert(DriveFlags::ITEM_ASKED);
        }
    }

    /// Delivers the resource block at `block` carried by the tank at `tank`.
    ///
    /// Nothing happens unless the part-o-matic of the tank's owner is live and less than 10
    /// map points from the block in x and z. Then the block is put down, swallowed by the
    /// part-o-matic, which frees it and adds its worth to the stock, and an
    /// effect of its model is thrown from where it was to the part-o-matic.
    fn deliver(&mut self, tank: usize, block: usize, tables: &Tables<'_>) {
        let Some(owner) = self.sim.objects[tank].owner else {
            return;
        };
        let Some(machine) = self.part_o_matic(owner).map(ObjectNumber::index) else {
            return;
        };
        let [x, _, z] = self.sim.objects[machine].world.translation();
        let [bx, _, bz] = self.sim.objects[block].world.translation();
        let (dx, dz) = (bx.wrapping_sub(x), bz.wrapping_sub(z));
        if float_term(dx, dx).wrapping_add(float_term(dz, dz)) >= DELIVERY_REACH {
            return;
        }
        self.unload(tank, tables.trig);
        let from = self.sim.objects[block].world.translation();
        let model = self.sim.objects[block].model;
        self.swallow(machine, block, tables);
        if let Some(model) = model {
            self.throw_block(model.get(), from, machine, tables);
        }
    }

    /// Throws model `model` from `from` to the part-o-matic at `machine`.
    ///
    /// It lands on top of the hopper, or on the machine itself without a live hopper, and
    /// lives a step for each half map point it has to cross. It falls under gravity without
    /// drag, spins and shrinks a little each step, and leaves at half a map point a step
    /// towards the target, rising as [`rise`] gives. When it is freed it plays the sound of
    /// [`Routine::Thrown`] where it is.
    fn throw_block(&mut self, model: u16, from: [i32; 3], machine: usize, tables: &Tables<'_>) {
        let hopper = self
            .machine_at(machine)
            .and_then(|record| record.hopper)
            .map(|hopper| &self.sim.objects[hopper.index()])
            .filter(|hopper| !hopper.gone);
        let to = hopper.map_or_else(
            || self.sim.objects[machine].world.translation(),
            |hopper| {
                let [x, y, z] = hopper.world.translation();
                [x, y.wrapping_add(hopper.model_bounds.highest[1].0), z]
            },
        );
        let d = [0, 1, 2].map(|axis| to[axis].wrapping_sub(from[axis]));
        let across = length([d[0], 0, d[2]]);
        let life = u16::try_from(across / THROWN_PER_STEP).unwrap_or(u16::MAX);
        let Some(made) = self.make_model(model, life, None) else {
            return;
        };
        let turn = Turn {
            order: TurnOrder::Zxy,
            x: 0,
            y: THROWN_SPIN,
            z: 0,
        };
        let scale = Matrix::new([
            [THROWN_SCALE, 0, 0, 0],
            [0, THROWN_SCALE, 0, 0],
            [0, 0, THROWN_SCALE, 0],
        ]);
        let spin = scale.product(&turn.matrix(tables.trig));
        let (unit, _) = unit(d);
        let mut velocity = unit.map(|part| float_term(part, THROWN_SPEED));
        velocity[1] = rise(life, d[1]);
        self.change_effect(made, |effect| {
            effect.flags.remove(EffectFlags::NO_GRAVITY);
            effect.matrix = effect.matrix.with_translation(from);
            effect.velocity = velocity;
            effect.when_freed = Some(Routine::Thrown);
        });
        self.set_spinning(made, spin);
    }
}

/// The y velocity of a block thrown for `life` steps to a target `dy` above it:
/// (4,096 × n² + dy) / n for a life of n, worked in floats as the original does. A life of 0
/// divides by 0 and gives the integer indefinite, −2,147,483,648.
fn rise(life: u16, dy: i32) -> i32 {
    if life == 0 {
        return i32::MIN;
    }
    let n = i32::from(life) << 16;
    let g = float_term(RISE, float_term(n, n));
    let top = single((g >> 1).wrapping_add(dy));
    rounded(top / single(n) * f64::from(Fixed::ONE.0))
}
