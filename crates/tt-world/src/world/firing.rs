//! What each weapon fires (the firing routine of each weapon): the projectile it
//! makes, where on the weapon the projectile starts, and which of the two aimers throws it,
//! the lob or the straight shot.

mod after;

use tt_formats::Fixed;
use tt_formats::objects::{Projectile, Weapon, WeaponNumber, WeaponRecord};
use tt_formats::trig::TrigTable;
use tt_maths::{Matrix, NO_ANGLE, angle_between, float_term, length, rounded};

use super::{Tables, World, turned_about_y};
use crate::animation::shared;
use crate::drawing::{BRIGHT_LIT, CUT_OUT, GLOW, GLOW_LIT};
use crate::effect::{Smoke, model};
use crate::object::{Bounds, Flags, Kind, Pose, TeamColour};
use crate::shot;
use crate::weapon::{Target, WeaponState};

/// The steps a flame lasts.
const FLAME_STEPS: u16 = 12;

/// The heat hazes a flame makes.
const HAZES: usize = 8;

/// The strength and reach of the shake the Large Cannon and the Heap Launcher start under
/// their tank.
const RECOIL: u16 = 16;

/// The share of the weapon's box that the Machine Gun fires from, about 0.8.
const BARREL_SHARE: i32 = 52_428;

/// The share of the weapon's box that the Twin Autocannon fires from, about 0.4.
const INNER_SHARE: i32 = 26_214;

/// What the Grenade Launcher turns the velocity of each of its four projectiles by.
const SPREAD: [i16; 4] = [3_925, 4_050, 45, 170];

/// The fans of the Ice Blaster and the ABC Cannon: the angle the first projectile is turned
/// by and what each one after it adds, 15 and 11.25 degrees as the routines work them out.
const ICE_BLASTER_FAN: (i16, i16) = (3_583, 170);
const ABC_CANNON_FAN: (i16, i16) = (3_845, 128);

/// The colour the Ice Blaster gives each of its projectiles.
const ICE_BLASTER_COLOUR: u8 = 126;

/// The steps the Hunter Killer gives its projectile to fly.
const HUNTER_KILLER_FLIGHT: u16 = 160;

/// How much higher than its target the Plasma Cannon aims: 0.3 of a map point.
const RAISED: i32 = 19_660;

/// What the Homing Rocks add to their tank's speed for their projectile's, and
/// the steps the projectile flies.
const HOMING_ROCKS_PUSH: i32 = 32_768;
const HOMING_ROCKS_FLIGHT: u16 = 80;

/// A vector of a weapon's own frame turned by its world matrix, with nothing added.
fn turned(world: &Matrix, vector: [i32; 3]) -> [i32; 3] {
    shot::start(&world.with_translation([0; 3]), Some(vector), 0)
}

/// The aimer a weapon throws its projectile with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aimer {
    Lob,
    Straight,
}

/// One row of what the firing routines do.
#[derive(Clone, Copy)]
struct Row {
    projectile: Projectile,
    aimer: Aimer,
    /// The projectile is pointed along its velocity.
    points: bool,
    /// The aim is not moved by random numbers.
    exact: bool,
    /// How many projectiles one firing makes.
    count: u8,
}

impl Row {
    const fn new(projectile: Projectile, aimer: Aimer, points: bool, exact: bool) -> Self {
        Self {
            projectile,
            aimer,
            points,
            exact,
            count: 1,
        }
    }

    /// The row of `weapon`, standing for the firing routine of its own each of the 34
    /// weapons with an aimer has. The Homing Rocks throw without one
    /// ([`World::fire_unaimed`]).
    fn of(weapon: Weapon) -> Option<Self> {
        use Aimer::{Lob, Straight};
        Some(match weapon {
            Weapon::StalagBlaster => Self::new(Projectile::StalagBlaster, Lob, true, true),
            Weapon::StoneAgeCatapult => Self::new(Projectile::StoneAgeCatapult, Lob, false, true),
            Weapon::LavaThrower => Self::new(Projectile::LavaThrower, Straight, false, true),
            Weapon::StoneAgeFlamethrower => {
                Self::new(Projectile::StoneAgeFlamethrower, Straight, false, true)
            }
            Weapon::RockCannon => Self::new(Projectile::RockCannon, Straight, false, false),
            Weapon::IceBlaster => Self {
                count: 7,
                ..Self::new(Projectile::IceBlaster, Lob, true, true)
            },
            Weapon::SmallCannon => Self::new(Projectile::SmallCannon, Straight, false, true),
            Weapon::LargeCannon => Self::new(Projectile::LargeCannon, Straight, false, true),
            Weapon::MedievalFlamethrower => {
                Self::new(Projectile::MedievalFlamethrower, Straight, false, true)
            }
            Weapon::FlechetteGun => Self::new(Projectile::FlechetteGun, Straight, true, false),
            Weapon::Ballista => Self::new(Projectile::Ballista, Lob, true, true),
            Weapon::MedievalCatapult => Self {
                count: 2,
                ..Self::new(Projectile::MedievalCatapult, Lob, false, false)
            },
            Weapon::LightningRod => Self::new(Projectile::LightningRod, Straight, false, true),
            Weapon::ModernFlamethrower => Self::new(Projectile::ModernFlamethrower, Straight, false, true),
            Weapon::MachineGun => Self::new(Projectile::MachineGun, Straight, true, false),
            Weapon::GrenadeLauncher => Self {
                count: 4,
                ..Self::new(Projectile::GrenadeLauncher, Lob, true, false)
            },
            Weapon::Cannon => Self::new(Projectile::Cannon, Straight, true, true),
            Weapon::IncendiaryCannon => Self::new(Projectile::IncendiaryCannon, Lob, false, true),
            Weapon::HeapLauncher => Self::new(Projectile::HeapLauncher, Straight, true, true),
            Weapon::HeavyMachineGun => Self::new(Projectile::HeavyMachineGun, Straight, true, false),
            Weapon::FutureFlamethrower => Self::new(Projectile::FutureFlamethrower, Straight, false, true),
            Weapon::Ripper => Self::new(Projectile::Ripper, Straight, true, true),
            Weapon::BlastCannon => Self::new(Projectile::BlastCannon, Straight, false, true),
            Weapon::TwinAutocannon => Self::new(Projectile::TwinAutocannon, Straight, true, false),
            Weapon::PlasmaCannon => Self::new(Projectile::PlasmaCannon, Straight, true, true),
            Weapon::RippleRocket => Self::new(Projectile::RippleRocket, Straight, true, false),
            Weapon::ElectroBeam => Self::new(Projectile::ElectroBeam, Straight, true, true),
            Weapon::PersuaderBeam => Self::new(Projectile::PersuaderBeam, Straight, false, true),
            Weapon::HunterKiller => Self::new(Projectile::HunterKiller, Straight, false, true),
            Weapon::Roton => Self::new(Projectile::Roton, Straight, false, true),
            Weapon::VortexCannon => Self::new(Projectile::VortexCannon, Straight, false, true),
            Weapon::RubberDartGun => Self::new(Projectile::RubberDartGun, Straight, false, false),
            Weapon::AbcCannon => Self {
                count: 5,
                ..Self::new(Projectile::AbcCannon, Lob, false, false)
            },
            Weapon::PinballGun => Self::new(Projectile::PinballGun, Lob, false, false),
            Weapon::HomingRocks => return None,
        })
    }

    /// The angle the velocity of the projectile made after `made` others is turned about
    /// y by, for the weapons that fan theirs out.
    fn fan(weapon: Weapon, made: u8) -> Option<i16> {
        let (first, step) = match weapon {
            Weapon::IceBlaster => ICE_BLASTER_FAN,
            Weapon::AbcCannon => ABC_CANNON_FAN,
            _ => return None,
        };
        Some(first + step * i16::from(made))
    }
}

/// The lowest and highest x, y and z of a box, as the firing routines name them.
#[derive(Clone, Copy)]
struct BoxCopy {
    x: (i32, i32),
    y: (i32, i32),
    z: (i32, i32),
}

impl BoxCopy {
    fn of(bounds: &Bounds) -> Self {
        let pair = |axis: usize| (bounds.lowest[axis].0, bounds.highest[axis].0);
        Self {
            x: pair(0),
            y: pair(1),
            z: pair(2),
        }
    }
}

/// Where on `weapon` projectile `k` of a firing starts, as a point in the weapon's own
/// frame: x across, y up, z forward. `None` for the weapons that fire from the front of
/// their box. `draw` is the random number the Flechette Gun takes. The Ripple Rocket fires
/// from each of its three barrels in turn, from the first at the start of a burst; for a
/// barrel past the third the original leaves x as its stack had it, and here it is 0.
fn muzzle(weapon: Weapon, k: u8, w: BoxCopy, p: BoxCopy, state: &WeaponState, draw: u16) -> Option<[i32; 3]> {
    let (top, front) = (w.y.1, w.z.1);
    Some(match weapon {
        Weapon::StalagBlaster => [0, 6_553, 0],
        Weapon::StoneAgeCatapult => [w.x.0 - p.x.0, 0, 0],
        Weapon::LavaThrower => [0, top - 3_276, front + 3_276],
        Weapon::IceBlaster => [0, top + 6_553, front],
        Weapon::SmallCannon => [0, top, 78_643],
        Weapon::LargeCannon => [0, top + 6_553, 98_304],
        Weapon::FlechetteGun => [0, top - 9_830, i32::from(draw % 13_107) + front - p.z.0 - 6_553],
        Weapon::Ballista => [0, top - 6_553, 0],
        Weapon::MedievalCatapult if k == 0 => [w.x.0 - p.x.0, 0, 0],
        Weapon::MedievalCatapult => [w.x.1 - p.x.1, 0, 0],
        Weapon::MachineGun => {
            let side = if state.time_left % 2 == 1 { w.x.0 } else { w.x.1 };
            [float_term(side, BARREL_SHARE), 0, front]
        }
        Weapon::GrenadeLauncher => match k {
            0 => [w.x.0 + 13_107, w.y.0 + 26_214, front - 19_660],
            1 => [w.x.0 + 13_107, top - 19_660, front - 26_214],
            2 => [w.x.1 - 13_107, top - 19_660, front - 26_214],
            _ => [w.x.1 - 13_107, w.y.0 + 26_214, front - 19_660],
        },
        Weapon::Cannon => [0, top - 13_107, 81_920],
        Weapon::IncendiaryCannon => [0, top - 36_044, -13_107],
        Weapon::HeapLauncher => [0, top - 3_276, 91_750],
        Weapon::HeavyMachineGun => [0, 0, front],
        Weapon::Ripper => [0, top - 16_384, front - 36_044],
        Weapon::TwinAutocannon => {
            let side = if state.time_left % 2 == 1 { w.x.0 } else { w.x.1 };
            [float_term(side, INNER_SHARE), 0, front]
        }
        Weapon::PlasmaCannon => [-9_830, top - 22_937, front - 19_660],
        Weapon::RippleRocket => {
            let across = match state.barrel {
                0 => w.x.0 + 29_491,
                1 => 6_553,
                2 => w.x.1 - 16_384,
                _ => 0,
            };
            [across, top - 3_276, front - 13_107]
        }
        Weapon::ElectroBeam => [0, -3_276, front - 32_768],
        Weapon::PersuaderBeam => [0, top - 19_660, front - 26_214],
        Weapon::HunterKiller => {
            let across = if matches!(state.step, 1 | 5) {
                w.x.0 - p.x.0
            } else {
                w.x.1 - p.x.1
            };
            [across, 0, front - p.z.0]
        }
        Weapon::AbcCannon => [0, top - 6_553, front - 32_768],
        Weapon::PinballGun => [-4_259, top - 1_966, front],
        _ => return None,
    })
}

impl World {
    /// Where the weapon at `w` throws at: its target's place, moved at random on each axis,
    /// x first, unless the aim is `exact`. With a target that cannot be found it is the
    /// point the weapon faces at its longest range.
    fn aim_point(&mut self, w: usize, record: &WeaponRecord, exact: bool) -> [i32; 3] {
        let Some(place) = self.target_place(self.sim.objects[w].weapon.target) else {
            let world = &self.sim.objects[w].world;
            return world.rows().map(|[_, _, forward, at]| {
                let ahead = float_term(forward, record.longest_range.0);
                at.wrapping_add(ahead)
            });
        };
        if exact {
            return place;
        }
        place.map(|part| part.wrapping_add(self.sim.random.far_either_way()))
    }

    /// Fires weapon `number`, the part at `w` of the tank at `tank`.
    ///
    /// Each projectile is made from the weapon and thrown at the weapon's target from a
    /// point of the weapon's own frame ([`muzzle`]). What a weapon does besides is in
    /// [`World::before_throw`], [`World::after_throw`] and [`World::fire_effects`]. The Plasma
    /// Cannon aims [`RAISED`] above a target that is found. A number that is none of the 35
    /// weapons fires nothing, and is warned of.
    pub(super) fn fire(&mut self, tank: usize, w: usize, number: WeaponNumber, tables: &Tables<'_>) {
        let Ok(weapon) = Weapon::try_from(number) else {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                called "weapon",
                number.get(),
                key = w,
                stage = "fired",
                tank,
                part = w,
                owner = ?self.sim.objects[tank].owner,
                type_number = ?self.sim.objects[w].type_number
            );
            return;
        };
        if weapon == Weapon::HomingRocks {
            self.fire_unaimed(tank, w, tables);
            return;
        }
        let Some(row) = Row::of(weapon) else {
            return;
        };
        let projectile = row.projectile.number();
        let record = *tables.weapons.get(number);
        let limit = tables.projectiles.get(projectile).step_limit;
        if matches!(weapon, Weapon::LargeCannon | Weapon::HeapLauncher) {
            let [x, _, z] = self.sim.objects[tank].pose.position;
            self.sim
                .shakes
                .queue(RECOIL, x.0 / Fixed::ONE.0, z.0 / Fixed::ONE.0);
        }
        self.before_firing(weapon, w);
        let mut made = 0;
        for k in 0..row.count {
            let Some(p) = self.make_shot(w, projectile, tables) else {
                continue;
            };
            self.before_throw(weapon, p);
            let draw = if weapon == Weapon::FlechetteGun {
                self.sim.random.draw()
            } else {
                0
            };
            let thrower = &self.sim.objects[w];
            let (w_box, p_box) = (
                BoxCopy::of(&thrower.model_bounds),
                BoxCopy::of(&self.sim.objects[p].model_bounds),
            );
            let offset = muzzle(weapon, k, w_box, p_box, &thrower.weapon, draw);
            let start = shot::start(&thrower.world, offset, w_box.z.1);
            let found = self.target_place(thrower.weapon.target).is_some();
            let mut target = self.aim_point(w, &record, row.exact);
            if weapon == Weapon::PlasmaCannon && found {
                target[1] = target[1].wrapping_add(RAISED);
            }
            if weapon == Weapon::RippleRocket {
                let barrel = &mut self.sim.objects[w].weapon.barrel;
                *barrel = if *barrel >= 2 { 0 } else { *barrel + 1 };
            }
            let thrown = match row.aimer {
                Aimer::Lob => shot::lob(start, target, limit),
                Aimer::Straight => shot::straight(start, target, limit, record.longest_range, p_box.z.0),
            };
            self.launch(p, thrown, row.aimer == Aimer::Lob, tables.trig);
            if row.points {
                self.point(p, tables.trig);
            }
            self.after_throw(weapon, k, p, tables);
            if let Some(angle) = Row::fan(weapon, made) {
                self.fan_out(p, angle, tables);
            }
            self.fire_effects(weapon, w, p);
            self.more_effects(weapon, w, offset);
            made += 1;
        }
        if matches!(
            weapon,
            Weapon::StoneAgeFlamethrower
                | Weapon::MedievalFlamethrower
                | Weapon::ModernFlamethrower
                | Weapon::FutureFlamethrower
        ) {
            self.flame(w);
        }
    }

    /// What a firing routine makes before its projectiles: [`Smoke::Slow`] at the muzzle
    /// for the Lava Thrower, and [`Smoke::Quick`] drawn glowing for the Ice Blaster.
    fn before_firing(&mut self, weapon: Weapon, w: usize) {
        match weapon {
            Weapon::LavaThrower => self.muzzle_smoke(w),
            Weapon::IceBlaster => {
                if let Some(smoke) = self.make_smoke(Smoke::Quick) {
                    let (at, forward) = self.muzzle_of(w);
                    self.send_effect(smoke, at, forward);
                    self.change_effect(smoke, |effect| effect.drawing = GLOW);
                }
            }
            _ => {}
        }
    }

    /// Turns the velocity of the projectile at `p` about y by `angle`, as the Ice Blaster
    /// and the ABC Cannon fan theirs out.
    fn fan_out(&mut self, p: usize, angle: i16, tables: &Tables<'_>) {
        let object = &mut self.sim.objects[p];
        let [x, y, z] = object.velocity.map(|part| part.0);
        let (x, z) = turned_about_y((x, z), angle, tables.trig);
        object.velocity = [x, y, z].map(Fixed);
    }

    /// The Homing Rocks, which throw without an aimer.
    ///
    /// The projectile starts ahead of the weapon by the reaches of the two plus the tank's
    /// speed along its heading, and flies the way the weapon points at that speed plus half
    /// a map point a step, for 80 steps, after the weapon's target. [`Smoke::Slow`] is left
    /// at the muzzle.
    fn fire_unaimed(&mut self, tank: usize, w: usize, tables: &Tables<'_>) {
        let Some(p) = self.make_shot(w, Projectile::HomingRocks.number(), tables) else {
            return;
        };
        let speed = self.speed_ahead(tank, tables.trig);
        let weapon = &self.sim.objects[w];
        let ahead = weapon
            .reaches
            .sphere
            .0
            .wrapping_add(self.sim.objects[p].reaches.sphere.0)
            .wrapping_add(speed);
        let position = shot::start(&weapon.world, Some([0, 0, ahead]), 0);
        let velocity = turned(&weapon.world, [0, 0, speed.wrapping_add(HOMING_ROCKS_PUSH)]);
        let object = &mut self.sim.objects[p];
        object.velocity = velocity.map(Fixed);
        let pose = Pose {
            position: position.map(Fixed),
            ..object.pose
        };
        self.place(p, pose, tables.trig);
        self.muzzle_smoke(w);
        let target = self.sim.objects[w].weapon.target;
        self.change_shot(p, |shot| {
            shot.timed = true;
            shot.steps_left = HOMING_ROCKS_FLIGHT;
            shot.target = target;
        });
    }

    /// The speed of the object at `index` along the way it faces, across the ground: below 0
    /// for an object going backwards.
    #[must_use]
    pub fn speed_ahead(&self, index: usize, trig: &TrigTable) -> i32 {
        let object = &self.sim.objects[index];
        let rows = object.world.rows();
        let (x, z) = (rows[0][2], rows[2][2]);
        let velocity = object.velocity.map(|part| part.0);
        let whole = length(velocity);
        match angle_between([x, 0, z], [velocity[0], 0, velocity[2]], trig) {
            0 => whole,
            NO_ANGLE => 0,
            angle => float_term(trig.cos(usize::from(angle)).0, whole),
        }
    }

    /// The effects a firing routine makes once its projectile is thrown: smoke at the
    /// muzzle for the Small Cannon, the Large Cannon and the Cannon; smoke that goes with
    /// the projectile for the Cannon, and for the Flechette Gun drawn glowing; and a spark of
    /// 8 steps at the front of the Lightning Rod.
    fn fire_effects(&mut self, weapon: Weapon, w: usize, p: usize) {
        if matches!(weapon, Weapon::SmallCannon | Weapon::LargeCannon | Weapon::Cannon) {
            self.muzzle_smoke(w);
        }
        if matches!(weapon, Weapon::FlechetteGun | Weapon::Cannon) {
            let shot = &self.sim.objects[p];
            let (at, velocity) = (
                shot.pose.position.map(|part| part.0),
                shot.velocity.map(|part| part.0),
            );
            if let Some(smoke) = self.make_smoke(Smoke::Quick) {
                self.send_effect(smoke, at, velocity);
                if weapon == Weapon::FlechetteGun {
                    self.change_effect(smoke, |effect| effect.drawing = GLOW);
                }
            }
        }
        if weapon == Weapon::LightningRod
            && let Some(spark) = self.make_fading(-1, 8)
        {
            let (at, _) = self.muzzle_of(w);
            self.send_effect(spark, at, [0; 3]);
        }
    }

    /// The flame of the four flamethrowers: an animated flame model for 12 steps, and then
    /// eight heat hazes, each moving up to a quarter of a map point either way at random.
    /// The random numbers are drawn only for a haze that is made. The flame and the hazes
    /// stand at the front of the weapon's box, turned with it, with the offset worked out in
    /// single-precision floats as the original does.
    fn flame(&mut self, w: usize) {
        let weapon = &self.sim.objects[w];
        let reach = f64::from(weapon.model_bounds.highest[2].0);
        let forward = weapon.world.rows().map(|row| row[2]);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the original stores the product as a 32-bit float"
        )]
        let ahead = forward.map(|part| {
            rounded(f64::from(
                (f64::from(part) * reach / f64::from(Fixed::ONE.0)) as f32,
            ))
        });
        let mut matrix = weapon.world;
        let [x, y, z] = matrix.translation();
        let at = [
            x.wrapping_add(ahead[0]),
            y.wrapping_add(ahead[1]),
            z.wrapping_add(ahead[2]),
        ];
        matrix = matrix.with_translation(at);
        if let Some(flame) = self.make_model(model::FLAME, FLAME_STEPS, None) {
            self.change_effect(flame, |effect| {
                effect.matrix = matrix;
                effect.no_shadow = true;
                effect.drawing = BRIGHT_LIT;
                effect.animate(shared::FLAME);
            });
        }
        for _ in 0..HAZES {
            if let Some(haze) = self.make_haze() {
                self.change_effect(haze, |effect| effect.matrix = matrix);
                let velocity = [(); 3].map(|()| self.sim.random.either_way());
                self.change_effect(haze, |effect| effect.velocity = velocity);
            }
        }
    }

    /// What a firing routine does to its projectile before the aimer: the Incendiary
    /// Cannon's gets an `extra` of 8, the Ripper's a strength of 4, the machine guns' are
    /// drawn glowing, and the Twin Autocannon's and the Plasma Cannon's cut out.
    fn before_throw(&mut self, weapon: Weapon, p: usize) {
        match weapon {
            Weapon::IncendiaryCannon => self.change_shot(p, |shot| shot.extra = 8),
            Weapon::Ripper => self.sim.objects[p].strength = 4,
            Weapon::MachineGun | Weapon::HeavyMachineGun => self.sim.objects[p].drawing = GLOW,
            Weapon::TwinAutocannon | Weapon::PlasmaCannon => self.sim.objects[p].drawing = CUT_OUT,
            _ => {}
        }
    }

    /// The target of the weapon that threw the projectile at `shot`, which the Hunter Killer
    /// and the Roton hand on to their projectiles.
    fn thrower_target(&self, shot: usize) -> Target {
        let thrower = match self.sim.objects[shot].kind {
            Kind::Shot(record) => record.thrower,
            _ => None,
        };
        thrower.map_or_else(Target::default, |thrower| {
            self.sim.objects[thrower.index()].weapon.target
        })
    }

    /// What a firing routine does to its projectile after the aimer.
    ///
    /// - The Grenade Launcher: the velocity of projectile `nth` is turned about y
    ///   ([`SPREAD`]) and its flight set at random to 40 to 59 steps.
    /// - The Cannon: pointed along its velocity once more.
    /// - The Incendiary Cannon: its flight is halved.
    /// - The Ripper: it moves on by its velocity, its flight grows by half and it is
    ///   pointed again.
    /// - The Electro Beam and the Persuader Beam: it moves on by its velocity.
    /// - The Hunter Killer: it takes the weapon's target and flies for 160 steps by a count
    ///   of its own in place of the usual one.
    /// - The Roton: it takes the weapon's target, flies for 80 steps, has a strength of 20
    ///   and can be harmed.
    /// - The Rubber Dart Gun, the ABC Cannon and the Pinball Gun: it flies for 60 steps.
    /// - The Ice Blaster: it is drawn glowing in [`ICE_BLASTER_COLOUR`].
    /// - The Twin Autocannon: its z angle becomes its y angle less an eighth of a turn.
    /// - The Ripple Rocket: its flight doubles, wrapping at 16 bits.
    fn after_throw(&mut self, weapon: Weapon, nth: u8, shot: usize, tables: &Tables<'_>) {
        match weapon {
            Weapon::GrenadeLauncher => {
                let object = &mut self.sim.objects[shot];
                let [x, y, z] = object.velocity.map(|part| part.0);
                let (x, z) = turned_about_y((x, z), SPREAD[usize::from(nth % 4)], tables.trig);
                object.velocity = [x, y, z].map(Fixed);
                let flight = self.sim.random.draw() % 20 + 40;
                self.change_shot(shot, |record| record.steps_left = flight);
            }
            Weapon::Cannon => self.point(shot, tables.trig),
            Weapon::IncendiaryCannon => self.change_shot(shot, |record| record.steps_left /= 2),
            Weapon::Ripper => {
                self.move_on(shot, tables);
                self.change_shot(shot, |record| record.steps_left += record.steps_left / 2);
                self.point(shot, tables.trig);
            }
            Weapon::ElectroBeam | Weapon::PersuaderBeam => self.move_on(shot, tables),
            Weapon::HunterKiller => {
                let target = self.thrower_target(shot);
                self.change_shot(shot, |record| {
                    record.timed = false;
                    record.target = target;
                    record.hunter_killer.flight = HUNTER_KILLER_FLIGHT;
                });
            }
            Weapon::Roton => {
                let target = self.thrower_target(shot);
                self.change_shot(shot, |record| record.target = target);
                let object = &mut self.sim.objects[shot];
                object.strength = 20;
                object.flags.remove(Flags::INVULNERABLE);
                self.change_shot(shot, |record| record.steps_left = 80);
            }
            Weapon::RubberDartGun | Weapon::AbcCannon | Weapon::PinballGun => {
                self.change_shot(shot, |record| record.steps_left = 60);
            }
            Weapon::IceBlaster => {
                let object = &mut self.sim.objects[shot];
                object.colour = Some(TeamColour::Entry(ICE_BLASTER_COLOUR));
                object.drawing = GLOW_LIT;
            }
            Weapon::TwinAutocannon => {
                let mut turn = self.sim.objects[shot].pose.turn;
                turn.z = turn.y.wrapping_sub(512);
                self.turn(shot, turn, tables.trig);
            }
            Weapon::RippleRocket => self.change_shot(shot, |record| {
                record.steps_left = record.steps_left.wrapping_mul(2);
            }),
            _ => {}
        }
    }
}
