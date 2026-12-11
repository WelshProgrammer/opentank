//! What a projectile does each step by its number, for the numbers that throw
//! effects, chase a target or wait for a tank.

use tt_formats::Fixed;
use tt_formats::objects::Projectile;
use tt_formats::report::Scope;
use tt_formats::trig::TrigTable;
use tt_maths::{float_term, length, over, rounded, unit};

use crate::drawing;
use crate::effect::model;
use crate::effect::picture;
use crate::effect::{EffectFlags, EffectNumber, Explosion, Smoke};
use crate::material::MaterialNumber;
use crate::object::{Flags, Kind, NOBODY};
use crate::seen;
use crate::shade::ShadeTable;
use crate::shot::Shot;
use crate::sound::Sample;
use crate::world::{Tables, World, lean, turned_about_y};

/// How far a scattered spark may start from its point on each axis: up to a tenth of a map
/// point either way.
const SCATTER: u16 = 13_107;
const SCATTER_BACK: i32 = 6_553;

/// What the Homing Rocks' shot adds to its velocity on each axis a step, and its extra
/// climb while it is on the ground below its target.
const HOMING: i32 = 4_096;
const CLIMB: i32 = 32_768;

/// How far along world y and z the flame of the Ripple Rocket's shot is moved.
const FLAME_OFF: [i32; 3] = [0, 7_864, 4_587];

/// The angle between two sparks of the ring of the Ripper's shot and of the Electro
/// Beam's: 30 degrees and 22.5 degrees, as the original rounds them.
const RIPPER_TURN: i16 = 341;
const ELECTRO_TURN: i16 = 255;

/// The first sparks of the two rings, in the projectile's own frame.
const RIPPER_RING: [i32; 3] = [13_107, 0, 0];
const ELECTRO_RING: [i32; 3] = [13_107, 0, 26_214];

/// What the Roton's shot turns by about y each step, and its tilt of 16 degrees for each
/// map point a step of its speed, as a shift.
const ROTON_SPIN: i16 = 193;
const TILT_SHIFT: u32 = 4;

/// The sparks of a ring or a trail, and the shift that gives a ring spark an eighth of its
/// offset as its velocity.
const SPARKS: i32 = 16;
const OUTWARD_SHIFT: u32 = 3;

/// How fast a spark of the turret's main shot is drawn to its point: a tenth of a map point
/// a step.
const DRAWN_IN: i32 = 6_553;

/// The furthest tank the turret's side shot chases, across the ground: 12 map points.
const CHASE: i32 = 786_432;

/// The count from which the Rubber Dart Gun's shot blinks and smokes, and the count a Mine
/// is given when a tank comes within its blast radius.
const LAST_STEPS: u16 = 20;
const MINE_COUNT: u16 = 20;

/// A value times the original's single-precision twentieth, 0.04998779296875, rounded.
pub(super) fn twentieth(value: i32) -> i32 {
    rounded(f64::from(value) * 0.049_987_792_968_75)
}

/// A value times the float 1.25, rounded.
fn and_a_quarter(value: i32) -> i32 {
    rounded(f64::from(value) * 1.25)
}

pub(super) fn sum(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|axis| a[axis].wrapping_add(b[axis]))
}

pub(super) fn difference(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|axis| a[axis].wrapping_sub(b[axis]))
}

/// The square of how far apart two places are, in map units, each axis's square rounded
/// as the original does.
pub(super) fn square_apart(a: [i32; 3], b: [i32; 3]) -> i32 {
    difference(a, b)
        .iter()
        .fold(0_i32, |sum, part| sum.wrapping_add(float_term(*part, *part)))
}

impl World {
    /// The step of the projectile at `index` for the projectiles that throw effects, chase
    /// a target or wait for a tank. `Projectile26` and the Plasma Cannon's shot do nothing.
    pub(super) fn step_by_number(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        let trig = tables.trig;
        match shot.projectile() {
            Projectile::StoneAgeCatapult => self.puff(index),
            Projectile::HomingRocks => self.home_in(index, shot),
            Projectile::Ballista => self.leave_copy(index, trig),
            Projectile::MedievalCatapult => self.smoke_and_light(index),
            Projectile::Ripper => self.helix(index, trig),
            Projectile::RippleRocket => self.speed_up(index),
            Projectile::ElectroBeam => {
                self.ring(index, trig);
                self.trail(index, |_| ShadeTable::Green, Trail::Back);
            }
            Projectile::RubberDartGun => self.blink(index, shot, trig),
            Projectile::Mine => self.wait_for_a_tank(index, shot, tables),
            Projectile::PersuaderBeam => self.trail(
                index,
                |world| {
                    if world.sim.random.draw() & 1 == 1 {
                        ShadeTable::Green
                    } else {
                        ShadeTable::Yellow
                    }
                },
                Trail::Back,
            ),
            Projectile::HunterKiller => self.step_hunter_killer(index, shot, tables),
            Projectile::Roton => self.fly_at(index, shot, tables),
            Projectile::VortexCannon => self.strike_tanks(index, shot),
            Projectile::TurretMainShot => self.trail(index, |_| ShadeTable::Red, Trail::Ahead),
            Projectile::TurretSideShot => self.chase(index, shot, tables),
            crate::shot::numbered!() => self.warn_of_numbered_shot(index, shot, "stepped"),
            _ => {}
        }
    }

    /// Warns, once in the level for each projectile number, `stage` and thrower, that the
    /// projectile at `index` is one of those that keep their numbers, which nothing makes.
    pub(in crate::world) fn warn_of_numbered_shot(&self, index: usize, shot: Shot, stage: &'static str) {
        let object = &self.sim.objects[index];
        let thrown_by = shot.thrower.map(|thrower| &self.sim.objects[thrower.index()]);
        tt_formats::unknown_id!(
            Scope::Level,
            called "projectile",
            shot.number.get(),
            key = (stage, shot.thrower),
            stage,
            object = index,
            side = ?object.side,
            thrower = ?shot.thrower,
            thrower_kind = ?thrown_by.map(|object| object.kind),
            thrower_type = ?thrown_by.and_then(|object| object.type_number),
            tank = ?shot.thrower.and_then(|thrower| self.tank_of(thrower.index())),
            multiplier = shot.multiplier,
            steps_left = shot.steps_left,
            extra = shot.extra
        );
    }

    /// The stone age Catapult's shot: six times in ten an explosion where it is, rising as
    /// fast as the shot moves up or down, which falls, is dragged and ends where it lands.
    fn puff(&mut self, index: usize) {
        if self.sim.random.draw() % 10 <= 3 {
            return;
        }
        let Some(explosion) = self.make_explosion(Explosion(0)) else {
            return;
        };
        let object = &self.sim.objects[index];
        let rise = object.velocity[1].0.wrapping_abs();
        self.send_effect(explosion, object.world.translation(), [0, rise, 0]);
        self.change_effect(explosion, |effect| {
            effect
                .flags
                .remove(EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG);
            effect
                .flags
                .insert(EffectFlags::GROUND_TEST | EffectFlags::ENDS_ON_LANDING);
        });
    }

    /// The Homing Rocks' shot: it is destroyed when its target cannot be found. Otherwise
    /// its velocity leans [`HOMING`] towards the target on each axis, measured from its
    /// position within its parent, and climbs [`CLIMB`] more while it is on the ground below
    /// the target.
    fn home_in(&mut self, index: usize, shot: Shot) {
        let Some(target) = self.target_place(shot.target) else {
            self.destroy(index);
            return;
        };
        let object = &mut self.sim.objects[index];
        let at = object.pose.position.map(|part| part.0);
        for axis in [0, 2, 1] {
            let toward = match at[axis].cmp(&target[axis]) {
                std::cmp::Ordering::Greater => -HOMING,
                std::cmp::Ordering::Less => HOMING,
                std::cmp::Ordering::Equal => 0,
            };
            object.velocity[axis].0 = object.velocity[axis].0.wrapping_add(toward);
        }
        if !object.aloft && at[1] < target[1] {
            object.velocity[1].0 = object.velocity[1].0.wrapping_add(CLIMB);
        }
    }

    /// The Ballista's shot: it is pointed along its velocity and leaves a copy of its model
    /// a step ahead for 5 steps, with no shadow.
    fn leave_copy(&mut self, index: usize, trig: &TrigTable) {
        const LIFE: u16 = 5;
        self.point(index, trig);
        let object = &self.sim.objects[index];
        let (Some(model), matrix) = (object.model, object.world) else {
            return;
        };
        let ahead = sum(matrix.translation(), object.velocity.map(|part| part.0));
        if let Some(copy) = self.make_model(model.get(), LIFE, None) {
            self.change_effect(copy, |effect| {
                effect.matrix = matrix.with_translation(ahead);
                effect.drawing = drawing::WASH_LIT;
                effect.no_shadow = true;
            });
        }
    }

    /// The medieval Catapult's shot: half the time slow smoke where it is. Once it falls,
    /// a shot not already burning loses [`Flags::FIREPROOF`] and is set burning for 2 hits
    /// of 0, 40 steps apart.
    fn smoke_and_light(&mut self, index: usize) {
        if self.sim.random.draw() % 10 > 4
            && let Some(smoke) = self.make_smoke(Smoke::Slow)
        {
            let at = self.sim.objects[index].world.translation();
            self.change_effect(smoke, |effect| effect.place(at));
        }
        let object = &mut self.sim.objects[index];
        if object.velocity[1].0 < 0 && !object.flags.contains(Flags::BURNING) {
            object.flags.remove(Flags::FIREPROOF);
            self.set_burning(index, (2, 40, 0));
        }
    }

    /// A spark that fades for `life` steps, with [`picture::SPARK`] and no shadow.
    fn flight_spark(&mut self, life: u8) -> Option<EffectNumber> {
        let spark = self.make_fading(-1, life)?;
        self.change_effect(spark, |effect| {
            effect.show_picture(picture::SPARK);
            effect.no_shadow = true;
        });
        Some(spark)
    }

    /// A spark whose life is `least` and a random number below `spread` steps. The
    /// number is drawn whether or not the spark can be made.
    fn step_spark(&mut self, spread: u16, least: u16) -> Option<EffectNumber> {
        let life = u8::try_from(self.sim.random.draw() % spread + least).unwrap_or(u8::MAX);
        self.flight_spark(life)
    }

    /// A place up to a tenth of a map point from `about` on each axis, at random.
    fn scattered(&mut self, about: [i32; 3]) -> [i32; 3] {
        about.map(|part| {
            let off = i32::from(self.sim.random.draw() % SCATTER);
            part.wrapping_add(off).wrapping_sub(SCATTER_BACK)
        })
    }

    /// Puts `spark` at `angle` round a ring about the flight line of the projectile at
    /// `index`, `offset` out from `about`. It flies outward at an eighth of its offset a
    /// step and is dragged.
    fn on_ring(
        &mut self,
        spark: EffectNumber,
        index: usize,
        (offset, angle): ([i32; 3], i16),
        (about, row): ([i32; 3], ShadeTable),
        trig: &TrigTable,
    ) {
        let turn = self.sim.objects[index].pose.turn;
        let [x, y, z] = offset;
        let (x, y) = seen::turned((x, y), angle, trig);
        let (y, z) = seen::turned((y, z), turn.x, trig);
        let (x, z) = turned_about_y((x, z), turn.y, trig);
        let out = [x, y, z];
        self.send_effect(spark, sum(about, out), out.map(|part| part >> OUTWARD_SHIFT));
        self.change_effect(spark, |effect| {
            effect.flags.remove(EffectFlags::NO_DRAG);
            effect.shade_row = row.number();
        });
    }

    /// The Ripper's shot: at twelve points along the stretch it covers in a step, a spark
    /// scattered about the point and a blue spark on a ring about the flight line, a
    /// twelfth of a turn further round each time, so the sparks wind a helix.
    fn helix(&mut self, index: usize, trig: &TrigTable) {
        const POINTS: i32 = 12;
        const RING_LIFE: u8 = 11;
        let object = &self.sim.objects[index];
        let step = over(object.velocity.map(|part| part.0), POINTS * Fixed::ONE.0);
        let (mut point, mut angle) = (object.world.translation(), 0_i16);
        for _ in 0..POINTS {
            if let Some(spark) = self.step_spark(7, 5) {
                let at = self.scattered(point);
                self.send_effect(spark, at, [0; 3]);
            }
            if let Some(spark) = self.flight_spark(RING_LIFE) {
                self.on_ring(
                    spark,
                    index,
                    (RIPPER_RING, angle),
                    (point, ShadeTable::Blue),
                    trig,
                );
            }
            angle = angle.wrapping_add(RIPPER_TURN);
            point = sum(point, step);
        }
    }

    /// The Ripple Rocket's shot: while it is slower than a map point a step it speeds up by
    /// a twentieth of a map point a step along its nose. Then a flame
    /// ([`model::TRAIL_FLAME`]) shows for a step at its tail, a step ahead.
    fn speed_up(&mut self, index: usize) {
        let object = &mut self.sim.objects[index];
        let forward = object.world.rows().map(|row| row[2]);
        let mut velocity = object.velocity.map(|part| part.0);
        if length(velocity) < Fixed::ONE.0 {
            velocity = sum(velocity, forward.map(twentieth));
            object.velocity = velocity.map(Fixed);
        }
        let back = object.model_bounds.lowest[2].0;
        let behind = forward.map(|part| float_term(part, back));
        let at = sum(sum(behind, object.world.translation()), sum(velocity, FLAME_OFF));
        if let Some(flame) = self.make_model(model::TRAIL_FLAME, 1, None) {
            self.change_effect(flame, |effect| {
                effect.place(at);
                effect.drawing = drawing::BRIGHT_LIT;
            });
        }
    }

    /// The ring of the Electro Beam's shot: sixteen yellow sparks about it, each
    /// [`ELECTRO_TURN`] further round than the last one made.
    fn ring(&mut self, index: usize, trig: &TrigTable) {
        let about = self.sim.objects[index].world.translation();
        let mut angle = 0_i16;
        for _ in 0..SPARKS {
            if let Some(spark) = self.step_spark(7, 5) {
                self.on_ring(
                    spark,
                    index,
                    (ELECTRO_RING, angle),
                    (about, ShadeTable::Yellow),
                    trig,
                );
                angle = angle.wrapping_add(ELECTRO_TURN);
            }
        }
    }

    /// Sixteen sparks scattered along a step's length from where the projectile at `index`
    /// will be next step. `row` gives the shade of each spark that is made, before its
    /// place is drawn.
    ///
    /// A trail that runs back leaves its sparks still. One that runs ahead draws each spark
    /// to its point at [`DRAWN_IN`], with drag.
    fn trail(&mut self, index: usize, row: impl Fn(&mut Self) -> ShadeTable, way: Trail) {
        let object = &self.sim.objects[index];
        let velocity = object.velocity.map(|part| part.0);
        let step = over(velocity, SPARKS * Fixed::ONE.0);
        let mut point = sum(object.world.translation(), velocity);
        for _ in 0..SPARKS {
            if let Some(spark) = self.step_spark(5, 7) {
                let row = row(self);
                let at = self.scattered(point);
                let (toward, _) = unit(difference(point, at));
                let velocity = match way {
                    Trail::Back => [0; 3],
                    Trail::Ahead => toward.map(|part| float_term(part, DRAWN_IN)),
                };
                self.send_effect(spark, at, velocity);
                self.change_effect(spark, |effect| {
                    effect.shade_row = row.number();
                    if way == Trail::Ahead {
                        effect.flags.remove(EffectFlags::NO_DRAG);
                    }
                });
            }
            point = match way {
                Trail::Back => difference(point, step),
                Trail::Ahead => sum(point, step),
            };
        }
    }

    /// The Rubber Dart Gun's shot: over its last 20 steps it blinks red and three times in
    /// ten leaves slow smoke rising at 0.15 of a map point a step. It points along its
    /// velocity every step.
    fn blink(&mut self, index: usize, shot: Shot, trig: &TrigTable) {
        const RISE: i32 = 9_830;
        if shot.steps_left < LAST_STEPS {
            let object = &mut self.sim.objects[index];
            object.shade_row = Some(
                if shot.steps_left & 1 == 1 {
                    ShadeTable::Red
                } else {
                    ShadeTable::Plain
                }
                .number(),
            );
            let at = object.world.translation();
            if self.sim.random.draw() % 10 > 6
                && let Some(smoke) = self.make_smoke(Smoke::Slow)
            {
                self.change_effect(smoke, |effect| {
                    effect.place(at);
                    effect.velocity[1] = RISE;
                });
            }
        }
        self.point(index, trig);
    }

    /// A Mine before its fuse is lit. A tank, anyone's, within its blast radius lights a
    /// 20-step fuse with [`Sample::PART_FITTED`] and the mine shakes hard. A tank within 1.25
    /// times the radius makes it shake, and with none that near it stops.
    fn wait_for_a_tank(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        if shot.timed {
            return;
        }
        let radius = tables.projectiles.get(shot.number).blast_radius.0;
        let wide = and_a_quarter(radius);
        let at = self.sim.objects[index].world.translation();
        let within = |square: i32| {
            self.tanks().any(|tank| {
                let tank = &self.sim.objects[tank];
                !tank.gone && square_apart(at, tank.world.translation()) < square
            })
        };
        let (near, nearer) = (within(float_term(wide, wide)), within(float_term(radius, radius)));
        if !near {
            self.sim.objects[index].material.stop();
        } else if nearer {
            self.change_shot(index, |shot| {
                shot.timed = true;
                shot.steps_left = MINE_COUNT;
            });
            self.start_material(index, MaterialNumber::SHAKES_HARD);
            self.play(Sample::PART_FITTED, index);
        } else if !self.sim.objects[index].material.runs() {
            self.start_material(index, MaterialNumber::SHAKES);
        }
    }

    /// The Roton's shot: it is destroyed when its target cannot be found. Otherwise it
    /// flies straight at the target, measured from its position within its parent, at its
    /// top speed. It spins about y and tilts into its flight, 16 degrees for each map point
    /// a step. Its matrix is not rebuilt here.
    fn fly_at(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        let Some(target) = self.target_place(shot.target) else {
            self.destroy(index);
            return;
        };
        let speed = tables.projectiles.get(shot.number).step_limit.0;
        let object = &mut self.sim.objects[index];
        let (toward, _) = unit(difference(target, object.pose.position.map(|part| part.0)));
        let velocity = toward.map(|part| float_term(part, speed));
        object.velocity = velocity.map(Fixed);
        let turn = &mut object.pose.turn;
        turn.y = turn.y.wrapping_add(ROTON_SPIN);
        turn.x = lean::fine_angle_of(velocity[2].wrapping_shl(TILT_SHIFT));
        turn.z = lean::fine_angle_of(velocity[0].wrapping_neg().wrapping_shl(TILT_SHIFT));
    }

    /// The Vortex Cannon's shot: a bolt to each tank within 8 map points. The keyboard
    /// player's tanks and those of nobody's side are spared whoever threw the shot, since
    /// the original reads the owner from a field the shot never has written. The bolts only
    /// draw: the shot's hit is what harms a tank.
    fn strike_tanks(&mut self, index: usize, shot: Shot) {
        const REACH: i32 = 4_194_304;
        const STRETCHES: u32 = 6;
        let from = self.sim.objects[index].world.translation();
        for other in 0..self.sim.objects.len() {
            let object = &self.sim.objects[other];
            let spared = matches!(object.owner, Some(owner) if owner == shot.owner() || owner == NOBODY);
            if other == index || object.gone || object.parent.is_some() || object.kind != Kind::Tank || spared
            {
                continue;
            }
            let to = object.world.translation();
            if square_apart(from, to) < REACH {
                self.bolt(from, to, STRETCHES);
            }
        }
    }

    /// The turret's side shot, once it is down: it runs across the ground at its top speed
    /// towards the keyboard player's nearest tank within [`CHASE`], or is destroyed when
    /// there is none. Then it points along its velocity.
    fn chase(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        if self.sim.objects[index].aloft {
            return;
        }
        match self.nearest_tank(index, (0, CHASE)) {
            None => self.destroy(index),
            Some(tank) => {
                let speed = tables.projectiles.get(shot.number).step_limit.0;
                let [x, _, z] = difference(
                    self.sim.objects[tank].world.translation(),
                    self.sim.objects[index].world.translation(),
                );
                let ([x, y, z], _) = unit([x, 0, z]);
                self.sim.objects[index].velocity = [float_term(speed, x), y, float_term(speed, z)].map(Fixed);
            }
        }
        self.point(index, tables.trig);
    }
}

/// Which way a trail of sparks runs from the point a step ahead of its projectile.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Trail {
    /// Back to the projectile, as the Electro Beam's shot and the Persuader Beam's leave
    /// theirs.
    Back,
    /// On along the next step's path, as the turret's main shot leaves its own.
    Ahead,
}
