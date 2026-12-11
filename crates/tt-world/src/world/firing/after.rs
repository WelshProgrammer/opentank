//! The effects the firing routines of the Rock Cannon, the Heap Launcher, the Heavy Machine
//! Gun, the Blast Cannon, the Twin Autocannon, the Plasma Cannon and the Ripple Rocket make
//! once their projectile is thrown.

use tt_formats::Fixed;
use tt_formats::objects::Weapon;

use super::turned;
use crate::drawing::{BRIGHT, GLOW};
use crate::effect::{EffectFlags, Explosion, picture};
use crate::shot;
use crate::world::World;

/// The spent case the Heavy Machine Gun throws out, and how long it lasts at least.
const CASE_MODEL: u16 = 330;
const CASE_STEPS: u16 = 10;

/// Where on the weapon the case leaves along z, and what it rises by.
const CASE_BACK: i32 = -13_107;
const CASE_RISE: i32 = 32_768;

/// The flash the Blast Cannon leaves at its muzzle, and the steps it lasts.
const FLASH_MODEL: u16 = 470;
const FLASH_STEPS: u16 = 8;

/// How far above its barrel the spark of the Twin Autocannon starts: a tenth of a map
/// point.
const SPARK_RISE: i32 = 6_553;

/// Where across the weapon the heat haze of the Plasma Cannon starts.
const HAZE_ACROSS: i32 = -9_830;

impl World {
    /// What the routine of `weapon` makes after its aimer, for the weapon at `w` that threw
    /// from `offset` in its own frame.
    ///
    /// - The Rock Cannon: explosion 0 at the muzzle.
    /// - The Heap Launcher: [`Smoke::Slow`](crate::effect::Smoke::Slow) and explosion 7 at the
    ///   muzzle, the explosion drawn bright.
    /// - The Heavy Machine Gun: now and then a spent case ([`World::throw_case`]).
    /// - The Blast Cannon: an animated flash for 8 steps at the muzzle, drawn glowing.
    /// - The Twin Autocannon: a glowing spark for one step, [`SPARK_RISE`] above where the
    ///   projectile started.
    /// - The Plasma Cannon: a heat haze at the front of the weapon, to one side.
    /// - The Ripple Rocket: explosion 2 at the front of the barrel that fired, drawn
    ///   glowing.
    pub(super) fn more_effects(&mut self, weapon: Weapon, w: usize, offset: Option<[i32; 3]>) {
        let thrower = &self.sim.objects[w];
        let world = thrower.world;
        let front = thrower.model_bounds.highest[2].0;
        let across = offset.map_or(0, |[x, _, _]| x);
        let at_front = |x: i32| shot::start(&world, Some([x, 0, front]), front);
        match weapon {
            Weapon::RockCannon => {
                if let Some(made) = self.make_explosion(Explosion(0)) {
                    self.send_effect(made, at_front(0), [0; 3]);
                }
            }
            Weapon::HeapLauncher => {
                self.muzzle_smoke(w);
                if let Some(made) = self.make_explosion(Explosion(7)) {
                    self.send_effect(made, at_front(0), [0; 3]);
                    self.change_effect(made, |effect| effect.drawing = BRIGHT);
                }
            }
            Weapon::HeavyMachineGun => self.throw_case(w),
            Weapon::BlastCannon => {
                if let Some(made) = self.make_model(FLASH_MODEL, FLASH_STEPS, None) {
                    self.send_effect(made, at_front(0), [0; 3]);
                    self.change_effect(made, |effect| {
                        effect.show_picture(picture::FLASH);
                        effect.drawing = GLOW;
                    });
                }
            }
            Weapon::TwinAutocannon => {
                if let Some(made) = self.make_fading(0, 1) {
                    let [x, y, z] = at_front(across);
                    self.send_effect(made, [x, y.wrapping_add(SPARK_RISE), z], [0; 3]);
                    self.change_effect(made, |effect| effect.drawing = GLOW);
                }
            }
            Weapon::PlasmaCannon => {
                if let Some(made) = self.make_haze() {
                    self.send_effect(made, at_front(HAZE_ACROSS), [0; 3]);
                }
            }
            Weapon::RippleRocket => {
                if let Some(made) = self.make_explosion(Explosion(2)) {
                    self.send_effect(made, at_front(across), [0; 3]);
                    self.change_effect(made, |effect| effect.drawing = GLOW);
                }
            }
            _ => {}
        }
    }

    /// The spent case the Heavy Machine Gun throws out on half its shots, for 10 to 15
    /// steps. It shows one of two animations, the commoner 8 times in 10, and flies out of
    /// the weapon's side at a quarter to half a map point a step, rising half a map point a
    /// step. It falls, is dragged, lands and bounces. The random numbers after the first
    /// two are drawn only when the case is made.
    fn throw_case(&mut self, w: usize) {
        if self.sim.random.draw().is_multiple_of(2) {
            return;
        }
        let life = self.sim.random.draw() % 6 + CASE_STEPS;
        let Some(made) = self.make_model(CASE_MODEL, life, None) else {
            return;
        };
        let [seldom, often] = picture::CASES;
        let animation = if self.sim.random.draw() % 10 <= 7 {
            often
        } else {
            seldom
        };
        let weapon = &self.sim.objects[w];
        let world = weapon.world;
        let side = weapon.model_bounds.highest[0].0;
        let at = shot::start(&world, Some([side, 0, CASE_BACK]), 0);
        let out = i32::from(self.sim.random.draw() & 16_383) + Fixed::ONE.0 / 4;
        let velocity = turned(&world, [out, CASE_RISE, 0]);
        self.send_effect(made, at, velocity);
        self.change_effect(made, |effect| {
            effect.show_picture(animation);
            effect.drawing = 0;
            effect.no_shadow = true;
            effect
                .flags
                .remove(EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG | EffectFlags::ENDS_ON_LANDING);
            effect.flags.insert(EffectFlags::GROUND_TEST);
        });
    }
}
