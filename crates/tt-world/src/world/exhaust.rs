//! What an engine shows at its exhaust points while its tank's engines run:
//! smoke for the stone age, medieval and modern engines and a glow for the future's. Also
//! the dust a turning tank's wheels throw up.

use tt_formats::Fixed;
use tt_formats::objects::{EngineNumber, ExhaustPoint, Part};
use tt_formats::trig::TrigTable;
use tt_maths::{TurnUnits as _, float_term};

use super::World;
use crate::drawing::{DARKEN_LIT, GLOW};
use crate::drive::squares::classes;
use crate::drive::{DriveFlags, wheel_class};
use crate::effect::{EffectFlags, Smoke, model};
use crate::object::{Drawn, Kind};
use crate::shade::ShadeTable;

/// What a puff's flags are masked with and then gain: it loses
/// [`EffectFlags::NO_GRAVITY`], [`EffectFlags::NO_DRAG`] and
/// [`EffectFlags::ENDS_ON_LANDING`], and gains [`EffectFlags::UNUSED_0`] and
/// [`EffectFlags::GROUND_TEST`].
const PUFF_KEEPS: u16 = 65_483;
const PUFF_SETS: u16 = 3;

/// How the engines of each era make their effects, by the engine's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exhaust {
    /// The stone age engines, 0 to 2.
    Puffs,
    /// The medieval engines, 3 to 5.
    BlendedSmoke,
    /// The modern engines, 6 to 8.
    Smoke,
    /// The future engines, 9 to 11.
    Glow,
}

/// The Omnigen (engine 12), which has no exhaust.
const OMNIGEN: u8 = 12;

impl Exhaust {
    fn of(engine: EngineNumber) -> Option<Self> {
        match engine.get() {
            0..=2 => Some(Self::Puffs),
            3..=5 => Some(Self::BlendedSmoke),
            6..=8 => Some(Self::Smoke),
            9..=11 => Some(Self::Glow),
            OMNIGEN => None,
            unknown => {
                tt_formats::unknown_id!(tt_formats::report::Scope::Level, wanted "engine", unknown, key = (), stage = "exhaust");
                None
            }
        }
    }
}

impl World {
    /// The step of the engine at `index`, numbered `engine`.
    ///
    /// It shows only while it sits on a live tank whose engines run, was on the picture when
    /// last drawn, and has exhaust points. By era:
    ///
    /// - Stone age: on 2 steps in 10, a puff of size 0.25 to 0.5 for 5 to 9 steps, with no
    ///   shadow, that falls under gravity and lands ([`PUFF_KEEPS`]).
    /// - Medieval: on the same steps, quick smoke, drawn glowing and free of drag.
    /// - Modern: as medieval, not glowing.
    /// - Future: on every step, a one-step glow at every point, last first, dimmed by the
    ///   pulse, red while the tank attacks, yellow while it moves and blue otherwise.
    ///
    /// Puffs and smoke come out of one exhaust point picked at random, moving the way the
    /// point gives ([`World::exhaust_at`]).
    pub(super) fn step_engine(&mut self, index: usize, engine: EngineNumber, trig: &TrigTable) {
        let Some(exhaust) = Exhaust::of(engine) else {
            return;
        };
        let object = &self.sim.objects[index];
        let Some(tank) = object.parent.filter(|tank| {
            let tank = &self.sim.objects[tank.index()];
            !tank.gone && tank.kind == Kind::Tank
        }) else {
            return;
        };
        let Some(flags) = self
            .driver(tank)
            .filter(|driver| driver.engines_started())
            .map(|driver| driver.flags)
        else {
            return;
        };
        let points = self
            .sim
            .driving
            .exhausts
            .get(usize::from(engine.get()))
            .cloned()
            .unwrap_or_default();
        if object.drawn != Drawn::OnPicture || points.is_empty() {
            return;
        }
        if exhaust == Exhaust::Glow {
            self.glow_at_exhausts(index, &points, flags, trig);
            return;
        }
        if self.sim.random.draw() % 10 <= 7 {
            return;
        }
        let made = if exhaust == Exhaust::Puffs {
            let life = (self.sim.random.draw() % 20 + 20) >> 2;
            let size = i32::from(self.sim.random.draw() & 16_383) + 16_384;
            self.make_growing(model::ENGINE_PUFF, size, Fixed::ONE.0, life, 0)
        } else {
            self.make_smoke(Smoke::Quick)
        };
        let Some(made) = made else {
            return;
        };
        self.change_effect(made, |effect| match exhaust {
            Exhaust::Puffs => {
                effect.flags = EffectFlags::from_bits_retain((effect.flags.bits() & PUFF_KEEPS) | PUFF_SETS);
                effect.no_shadow = true;
            }
            Exhaust::BlendedSmoke => {
                effect.flags.insert(EffectFlags::NO_DRAG);
                effect.drawing = GLOW;
            }
            Exhaust::Smoke | Exhaust::Glow => effect.flags.insert(EffectFlags::NO_DRAG),
        });
        let count = u16::try_from(points.len()).unwrap_or(u16::MAX);
        let point = if count == 1 {
            0
        } else {
            self.sim.random.draw() % count
        };
        let (position, velocity) = self.exhaust_at(index, &points[usize::from(point)]);
        self.send_effect(made, position, velocity);
    }

    /// The dust the wheels at `wheels` may throw up as the tank at `tank` turns by more
    /// than 5 degrees, before the turn is made.
    ///
    /// On 3 steps in 4, while the wheels were on the picture when last drawn and the tank
    /// goes forward at a tenth of a map point a step or more, wheels of class 0 throw up one
    /// dust model and classes 1 to 3 another, as do amphibious wheels out of a liquid. The
    /// dust is as wide as the wheels, lasts 40 to 79 steps and then fades, and lies at the
    /// bottom of the tank's box, turned with the tank and drawn darkened.
    pub(super) fn throw_dust(&mut self, tank: usize, wheels: usize, trig: &TrigTable) {
        const FAST_ENOUGH: i32 = 6_554;
        const LIFE: u16 = 40;
        const FADE: i8 = -1;
        let Kind::Part(Part::Wheels(number)) = self.sim.objects[wheels].kind else {
            return;
        };
        if self.sim.objects[wheels].drawn != Drawn::OnPicture
            || self.sim.random.draw().is_multiple_of(4)
            || self.speed_ahead(tank, trig) < FAST_ENOUGH
        {
            return;
        }
        let in_liquid = self.sim.objects[wheels].soak.in_liquid;
        let model = match wheel_class(number.get()) {
            Some(0) => model::DUST_CLASS_0,
            Some(1..=3) => model::DUST,
            Some(classes::AMPHIBIOUS) if !in_liquid => model::DUST,
            _ => return,
        };
        let bounds = self.sim.objects[wheels].bounds;
        let width = bounds.highest[0].0.wrapping_sub(bounds.lowest[0].0);
        let life = self.sim.random.draw() % LIFE + LIFE;
        let Some(made) = self.make_growing(model, width, Fixed::ONE.0, life, FADE) else {
            return;
        };
        let tank = &self.sim.objects[tank];
        let [x, y, z] = tank.world.translation();
        let lowered = [x, y.wrapping_add(tank.bounds.lowest[1].0), z];
        let matrix = tank.world;
        self.change_effect(made, |effect| {
            effect.matrix = matrix.with_translation(lowered);
            effect.drawing = DARKEN_LIT;
        });
    }

    /// The glow of a future engine at each of `points`, the last first.
    fn glow_at_exhausts(
        &mut self,
        index: usize,
        points: &[ExhaustPoint],
        flags: DriveFlags,
        trig: &TrigTable,
    ) {
        let sine = i64::from(trig.sin(usize::from(self.sim.pulse_angle) & usize::ANGLE_MASK).0);
        let [light, ..] = (16 * sine / i64::from(Fixed::ONE.0)).to_le_bytes();
        let ambient = light.cast_signed().min(0);
        let shade_row = if flags.contains(DriveFlags::ATTACKING) {
            ShadeTable::Red
        } else if flags.contains(DriveFlags::MOVING) {
            ShadeTable::Yellow
        } else {
            ShadeTable::Blue
        }
        .number();
        for point in points.iter().rev() {
            let Some(made) = self.make_fading(0, 1) else {
                continue;
            };
            let (position, _) = self.exhaust_at(index, point);
            self.change_effect(made, |effect| {
                effect.ambient = ambient;
                effect.shade_row = shade_row;
                effect.place(position);
            });
        }
    }

    /// Where exhaust `point` of the part at `index` is in the world, and the way the exhaust
    /// leaves. The point gives both in fractions of the part's box (its greatest x and the
    /// size of its least z), turned with the part; the way comes out at a quarter of that
    /// size. The y of each is not used.
    pub(super) fn exhaust_at(&self, index: usize, point: &ExhaustPoint) -> ([i32; 3], [i32; 3]) {
        let object = &self.sim.objects[index];
        let (across, back) = (
            object.model_bounds.highest[0].0,
            object.model_bounds.lowest[2].0.wrapping_abs(),
        );
        let m = object.world.rows();
        let turned = |x: i32, z: i32| {
            [0, 1, 2].map(|row| float_term(m[row][2], z).wrapping_add(float_term(m[row][0], x)))
        };
        let place = turned(float_term(across, point[0].0), float_term(back, point[2].0));
        let world = object.world.translation();
        let position = [0, 1, 2].map(|axis| place[axis].wrapping_add(world[axis]));
        let way = turned(
            float_term(across, point[3].0) >> 2,
            float_term(back, point[5].0) >> 2,
        );
        (position, way)
    }
}
