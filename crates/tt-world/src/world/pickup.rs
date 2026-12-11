//! Pickups: the step of one, its drift onto a tank as it falls, and what happens when a
//! tank touches it.

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::pickup::PickupType;
use tt_formats::report::Scope;
use tt_maths::{Matrix, length_2d};

use super::handlers::Hit;
use super::power::PickupEffect;

use super::{CAMPAIGN_PLAYER, Tables, World, turned_about_y};
use crate::effect::{EffectFlags, Growth, Sort};
use crate::object::{Kind, Pickup};
use crate::sound::Sample;

/// The count below which a timed pickup blinks.
const BLINKS_BELOW: u16 = 100;

/// How near across the ground a tank must be to draw a falling pickup: under 2 map points,
/// and more than none.
const NEAR: (i32, i32) = (0, 2 * Fixed::ONE.0);

/// The types of pickup that do not drift onto a tank: the four of the part-o-matic.
const NEVER_DRIFT: [PickupType; 4] = [
    PickupType::PartoFrenzy,
    PickupType::Freeze,
    PickupType::PartoShield,
    PickupType::PartoHealth,
];

impl World {
    /// The tank of the player at the keyboard nearest across the ground to the object at
    /// `index`, among those further than `least` and nearer than `most`. Of two as near,
    /// the one made first wins.
    pub(super) fn nearest_tank(&self, index: usize, (least, most): (i32, i32)) -> Option<usize> {
        let [x, _, z] = self.sim.objects[index].world.translation();
        let apart = |tank: usize| {
            let [tank_x, _, tank_z] = self.sim.objects[tank].world.translation();
            length_2d(tank_x.wrapping_sub(x), tank_z.wrapping_sub(z))
        };
        self.tanks()
            .filter(|tank| {
                let object = &self.sim.objects[*tank];
                !object.gone && object.owner == Some(CAMPAIGN_PLAYER)
            })
            .map(|tank| (apart(tank), tank))
            .filter(|(apart, _)| least < *apart && *apart < most)
            .min_by_key(|(apart, _)| *apart)
            .map(|(_, tank)| tank)
    }

    /// One step of the pickup at `index`.
    ///
    /// It is hidden in any liquid but acid. A pickup hanging from a carrier is armed. A
    /// timed one is destroyed when its time runs out, and blinks over its last 100 steps.
    /// A pickup in the air, other than the part-o-matic's four, drifts half the way towards
    /// the nearest of the keyboard player's tanks within 2 map points.
    pub(super) fn step_pickup(&mut self, index: usize) {
        let object = &self.sim.objects[index];
        let Kind::Pickup(mut pickup) = object.kind else {
            return;
        };
        let on_carrier = object
            .parent
            .is_some_and(|parent| self.sim.objects[parent.index()].kind == Kind::Carrier);
        let soak = object.soak;
        let mut hidden = soak.in_liquid && soak.liquid.is_some_and(|liquid| liquid != Liquid::Acid);
        pickup.armed |= on_carrier;
        match pickup.steps_left {
            Some(0) => self.destroy(index),
            Some(left) => {
                let left = left - 1;
                pickup.steps_left = Some(left);
                if left < BLINKS_BELOW {
                    hidden = left % 2 == 0;
                }
            }
            None => {}
        }
        let drifts = self.sim.objects[index].aloft && !NEVER_DRIFT.contains(&pickup.kind);
        let towards = drifts.then(|| self.nearest_tank(index, NEAR)).flatten();
        let towards = towards.map(|tank| self.sim.objects[tank].world.translation());
        let object = &mut self.sim.objects[index];
        object.kind = Kind::Pickup(pickup);
        object.hidden = hidden;
        if let Some([tank_x, _, tank_z]) = towards {
            let [x, _, z] = object.world.translation();
            let half = |to: i32, from: i32| to.wrapping_sub(from) / 2;
            object.velocity[0].0 = object.velocity[0].0.wrapping_add(half(tank_x, x));
            object.velocity[2].0 = object.velocity[2].0.wrapping_add(half(tank_z, z));
        }
    }

    /// Arms the object at `index` when it is a pickup, as hanging from the crane and the
    /// magnet's first pull do.
    pub(super) fn arm(&mut self, index: usize) {
        if let Kind::Pickup(pickup) = &mut self.sim.objects[index].kind {
            pickup.armed = true;
        }
    }

    /// A tank that touches a pickup, with the pickup first in `hit`.
    ///
    /// A pickup that is not armed, or whose type does nothing to a tank, bounces off the
    /// tank and is pushed apart from it. An armed one is used up: it is destroyed and the
    /// tank gets what its type gives, after it throws off its ring of five. Slow Down,
    /// Increase Tank Health, Triple Damage, Pacify and Repair All first play
    /// [`Sample::PICKUP_USED`].
    pub(super) fn use_pickup(&mut self, hit: Hit, tables: &Tables<'_>) {
        const HEARD: [PickupType; 5] = [
            PickupType::SlowDown,
            PickupType::IncreaseTankHealth,
            PickupType::TripleDamage,
            PickupType::Pacify,
            PickupType::RepairAll,
        ];
        let Hit {
            a: pickup, b: tank, ..
        } = hit;
        let used = match self.sim.objects[pickup].kind {
            Kind::Pickup(Pickup {
                kind, armed: true, ..
            }) => {
                match kind {
                    PickupType::PartoShield => tt_formats::no_op_id!(
                        Scope::Level,
                        "pickup type",
                        kind.raw(),
                        name = kind,
                        key = tank,
                        stage = "used",
                        pickup,
                        tank,
                        owner = ?self.sim.objects[tank].owner
                    ),
                    PickupType::Other(raw) => tt_formats::unknown_id!(
                        Scope::Level,
                        called "pickup type",
                        raw,
                        key = tank,
                        stage = "used",
                        pickup,
                        tank,
                        owner = ?self.sim.objects[tank].owner
                    ),
                    _ => {}
                }
                PickupEffect::of(kind).map(|effect| (kind, effect))
            }
            _ => None,
        };
        if let Some((kind, effect)) = used {
            if HEARD.contains(&kind) {
                self.play_placed(Sample::PICKUP_USED, pickup);
            }
            self.pickup_ring(pickup, tables);
            self.destroy(pickup);
            self.power_up(tank, effect, tables);
        } else {
            self.bounce(
                Hit {
                    part_a: pickup,
                    ..hit
                },
                tables.trig,
            );
            self.push_apart(pickup, tank);
        }
    }

    /// The ring a used pickup throws off: five copies of its model, a fifth of a turn apart,
    /// flying up and out under gravity for 12 steps. Each step every copy shrinks to 0.8 of
    /// its size and turns a little about y; the original's spin keeps only the sine of its
    /// angle, with 0.8 in place of the cosine.
    pub(super) fn pickup_ring(&mut self, pickup: usize, tables: &Tables<'_>) {
        const COPIES: i16 = 5;
        const APART: i16 = 819;
        const LIFE: u16 = 12;
        const SHRINKS: i32 = 52_428;
        const SPIN: usize = 113;
        const OUT: (i32, i32) = (0, 8_192);
        let object = &self.sim.objects[pickup];
        let Some(model) = object.type_number else {
            return;
        };
        let world = object.world;
        let sine = tables.trig.sin(SPIN).0;
        let spin = Matrix::new([[SHRINKS, 0, sine, 0], [0, SHRINKS, 0, 0], [-sine, 0, SHRINKS, 0]]);
        for copy in 0..COPIES {
            let Some(made) = self.make_model(model.get(), LIFE, None) else {
                continue;
            };
            let (x, z) = turned_about_y(OUT, copy * APART, tables.trig);
            self.change_effect(made, |effect| {
                effect.flags.remove(EffectFlags::NO_GRAVITY);
                effect.velocity = [x, Fixed::ONE.0, z];
                effect.matrix = world;
                if let Sort::Model(model) = &mut effect.sort {
                    model.growth = Some(Growth {
                        matrix: spin,
                        rate: 0,
                    });
                }
            });
        }
    }
}
