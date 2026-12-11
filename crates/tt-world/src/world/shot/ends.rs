//! What a projectile leaves as it is freed, by its number.

use tt_formats::Fixed;
use tt_formats::objects::Projectile;
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, TurnOrder, float_term, over, rounded};

use super::steps::twentieth;
use crate::drawing;
use crate::effect::model;
use crate::effect::picture;
use crate::effect::{Effect, EffectFlags, EffectNumber, Explosion, Routine, Smoke, Sort};
use crate::object::{Flags, Kind, Pose, Reaches};
use crate::seen;
use crate::shade::ShadeTable;
use crate::shot::Shot;
use crate::sound::Sample;
use crate::world::{Tables, World, lean, turned_about_y};

/// The scorch mark the Grenade Launcher's shot, a Hidden Mine, a Bomb and the turret's main
/// shot leave on the ground: it lasts 30 to 89 steps.
const GROUND_SCORCH: (u16, u16, i32) = (60, 30, 58_982);

/// How far above itself the Plasma Cannon's shot puts its explosion, what a thrown piece
/// shrinks to each step (0.95), the size of the second scorch mark of the turret's main
/// shot, and what the blast radius of the Grenade Launcher's shot is divided by for its
/// pieces' speed (8).
const PLASMA_RAISED: i32 = 19_660;
const SHRINKS: i32 = 62_259;
const WIDE_SCORCH: i32 = 163_840;
const PIECES_SPEED_OVER: i32 = 8 * 65_536;

/// `part` of `parts` of a turn, worked through whole degrees as the original does.
fn part_of_a_turn(part: i32, parts: i32) -> i16 {
    let [fraction, _, _] = over([part * Fixed::ONE.0, 0, 0], parts * Fixed::ONE.0);
    let degrees = rounded(f64::from(fraction) * 360.0);
    lean::fine_angle_of(degrees)
}

impl World {
    /// The routine of the projectile at `index` as it is freed, before its blast. The
    /// projectiles nothing makes have none, and the Vortex Cannon's does nothing.
    pub(in crate::world) fn end_by_number(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        let at = self.sim.objects[index].world.translation();
        match shot.projectile() {
            Projectile::StalagBlaster => self.end_stalag_blaster(index, at, tables.trig),
            Projectile::StoneAgeCatapult => self.end_stone_age_catapult(index, at, tables.trig),
            Projectile::MedievalCatapult => self.end_medieval_catapult(index, shot, tables),
            Projectile::LightningRod => self.end_lightning_rod(shot, at),
            Projectile::BlastCannon => self.end_blast_cannon(index, at, tables.trig),
            Projectile::RubberDartGun => {
                self.explosion_at(Explosion(7), at);
                self.play(Sample::EXPLODE_LOUD_1, index);
                let part = shot
                    .stuck
                    .and_then(|(part, bounds)| Some((self.sim.objects.get_mut(part.index())?, bounds)));
                if let Some((part, bounds)) = part.filter(|(part, _)| !part.gone) {
                    part.bounds = bounds;
                    part.reaches = Reaches::of(&bounds);
                }
            }
            Projectile::HunterKiller if !shot.hunter_killer.came_home => self.end_hunter_killer(index, at),
            Projectile::StoneAgeFlamethrower
            | Projectile::MedievalFlamethrower
            | Projectile::ModernFlamethrower
            | Projectile::FutureFlamethrower => self.hazes(at),
            Projectile::HomingRocks => {
                let life = self.sim.random.draw() % 120 + 60;
                self.scorch_under(index, (life, Fixed::ONE.0), tables.trig);
                self.smoke_at(Smoke::Slow, at);
                self.play(Sample::EXPLODE_SOFT, index);
                self.explosion_at(Explosion(0), at);
            }
            Projectile::LargeCannon => self.end_large_cannon(index, at),
            Projectile::GrenadeLauncher => self.end_grenade_launcher(index, shot, tables),
            Projectile::IncendiaryCannon => self.end_incendiary_cannon(index, shot, tables),
            Projectile::ElectroBeam => {
                let life = self.sim.random.draw() % 20 + 20;
                if let Some(piece) = self.make_model(model::TRAIL_FLAME, life, None) {
                    self.change_effect(piece, |effect| {
                        effect.place(at);
                        effect.drawing = drawing::GLOW_LIT;
                        effect.no_shadow = true;
                        if let Sort::Model(model) = &mut effect.sort {
                            model.fade = -2;
                        }
                    });
                }
                self.smoke_at(Smoke::Slow, at);
            }
            Projectile::Mine => {
                self.play(Sample::EXPLODE_SOFT, index);
                self.ring_of_explosions(at, (16, Explosion(7)), tables.trig);
                self.shake_at(16, at);
            }
            Projectile::HiddenMine => self.end_hidden_mine(index, at, tables.trig),
            Projectile::Bomb => {
                self.ground_scorch(index, tables.trig);
                for follower in shot.followers.into_iter().flatten() {
                    if self.sim.effects.get(follower).is_some() {
                        self.sim.effects.queue(follower);
                    }
                }
                self.explosion_at(Explosion(1), at);
                self.play(Sample::EXPLODE_LOUD_2, index);
            }
            Projectile::PinballGun => {
                if let Some(spark) = self.make_fading(-1, 8) {
                    let row = u8::try_from(self.sim.random.draw() % 7).unwrap_or(0);
                    self.change_effect(spark, |effect| {
                        effect.place(at);
                        effect.shade_row = row;
                    });
                }
            }
            Projectile::PersuaderBeam => self.end_persuader_beam(index, at),
            Projectile::TurretMainShot => {
                self.ground_scorch(index, tables.trig);
                if let Some(made) = self.explosion_at(Explosion(1), at) {
                    self.change_effect(made, |effect| effect.no_shadow = true);
                }
                self.play(Sample::ROCK_CRASH, index);
                self.play(Sample::EXPLODE_LOUD_2, index);
                let life = (self.sim.random.draw() % 20) >> 2;
                if let Some(mark) = self.scorch_under(index, (life, WIDE_SCORCH), tables.trig) {
                    self.change_effect(mark, |effect| effect.each_step = Some(Routine::Flames));
                }
                self.shake_at(32, at);
            }
            Projectile::TurretSideShot => {
                self.explosion_at(Explosion(7), at);
                self.play(Sample::EXPLODE_SOFT, index);
                self.play(Sample::SHEEP_CRY, index);
                let life = (self.sim.random.draw() % 20) >> 2;
                self.scorch_under(index, (life, Fixed::ONE.0 / 4), tables.trig);
                self.shake_at(8, at);
            }
            projectile => self.plain_end(index, projectile, at),
        }
    }

    /// The ends that are an explosion, smoke or a spark at the world position, with a
    /// sample or a shake.
    fn plain_end(&mut self, index: usize, projectile: Projectile, at: [i32; 3]) {
        match projectile {
            Projectile::LavaThrower => {
                self.smoke_at(Smoke::Slow, at);
                self.explosion_at(Explosion(6), at);
                self.play(Sample::BURN, index);
            }
            Projectile::RockCannon => drop(self.explosion_at(Explosion(0), at)),
            Projectile::IceBlaster => drop(self.explosion_at(Explosion(5), at)),
            Projectile::SmallCannon => drop(self.explosion_at(Explosion(2), at)),
            Projectile::FlechetteGun | Projectile::TwinAutocannon => {
                if let Some(spark) = self.make_fading(-5, 3) {
                    self.change_effect(spark, |effect| effect.place(at));
                }
            }
            Projectile::Ballista => {
                self.explosion_at(Explosion(8), at);
                self.play(Sample::BALLISTA_SHOT_END, index);
            }
            Projectile::MachineGun => drop(self.explosion_at(Explosion(6), at)),
            Projectile::Cannon => {
                self.explosion_at(Explosion(7), at);
                if self.sim.objects[index].flags.contains(Flags::TOUCHED) {
                    self.smoke_at(Smoke::Quick, at);
                }
                self.play(Sample::EXPLODE_SOFT, index);
            }
            Projectile::IncendiaryFragment => {
                self.explosion_at(Explosion(7), at);
                self.play(Sample::BURN, index);
            }
            Projectile::HeapLauncher => {
                self.explosion_at(Explosion(1), at);
                self.shake_at(12, at);
                self.play(Sample::HEAP_SHOT_END, index);
            }
            Projectile::HeavyMachineGun => {
                if let Some(made) = self.explosion_at(Explosion(7), at) {
                    self.change_effect(made, |effect| effect.no_shadow = true);
                }
            }
            Projectile::Ripper => drop(self.explosion_at(Explosion(1), at)),
            Projectile::PlasmaCannon => {
                let raised = [at[0], at[1].wrapping_add(PLASMA_RAISED), at[2]];
                if let Some(made) = self.explosion_at(Explosion(10), raised) {
                    self.change_effect(made, |effect| effect.drawing = drawing::GLOW);
                }
            }
            Projectile::RippleRocket => {
                self.smoke_at(Smoke::Slow, at);
                if let Some(made) = self.explosion_at(Explosion(7), at) {
                    self.change_effect(made, |effect| {
                        effect.drawing = drawing::GLOW;
                        effect.shade_row = ShadeTable::Yellow.number();
                    });
                }
                self.play(Sample::EXPLODE_SOFT, index);
            }
            Projectile::AbcCannon => {
                if let Some(made) = self.explosion_at(Explosion(4), at) {
                    self.change_effect(made, |effect| effect.drawing = drawing::GLOW_LIT);
                }
                self.play(Sample::EXPLODE_LOUD_2, index);
            }
            Projectile::HunterKillerShot => {
                if let Some(made) = self.explosion_at(Explosion(10), at) {
                    self.change_effect(made, |effect| effect.drawing = drawing::BRIGHT_LIT);
                }
            }
            Projectile::Roton => {
                self.explosion_at(Explosion(0), at);
                self.play(Sample::EXPLODE_SOFT, index);
            }
            crate::shot::numbered!() => {
                if let Kind::Shot(shot) = self.sim.objects[index].kind {
                    self.warn_of_numbered_shot(index, shot, "ended");
                }
            }
            _ => {}
        }
    }

    /// Explosion `explosion` at `at`.
    pub(in crate::world) fn explosion_at(
        &mut self,
        explosion: Explosion,
        at: [i32; 3],
    ) -> Option<EffectNumber> {
        let made = self.make_explosion(explosion)?;
        self.change_effect(made, |effect| effect.place(at));
        Some(made)
    }

    /// Smoke `smoke` at `at`.
    fn smoke_at(&mut self, smoke: Smoke, at: [i32; 3]) {
        if let Some(made) = self.make_smoke(smoke) {
            self.change_effect(made, |effect| effect.place(at));
        }
    }

    /// A shake of `strength` at the map point of `at`.
    fn shake_at(&mut self, strength: u16, at: [i32; 3]) {
        self.sim
            .shakes
            .queue(strength, at[0] / Fixed::ONE.0, at[2] / Fixed::ONE.0);
    }

    /// The [`GROUND_SCORCH`] a projectile leaves when it is not in the air. Its random
    /// number is drawn only then.
    fn ground_scorch(&mut self, index: usize, trig: &TrigTable) {
        if !self.sim.objects[index].aloft {
            let (spread, least, size) = GROUND_SCORCH;
            let life = self.sim.random.draw() % spread + least;
            self.scorch_under(index, (life, size), trig);
        }
    }

    /// Six heat hazes, the end of a flamethrower's flame: each up to a map point from `at`
    /// on each axis, drifting up to a quarter of a map point a step either way across and
    /// up to an eighth upward. Random numbers are drawn only for a haze that is made.
    fn hazes(&mut self, at: [i32; 3]) {
        const HAZES: usize = 6;
        const RISE: u16 = 8_191;
        for _ in 0..HAZES {
            let Some(haze) = self.make_haze() else {
                continue;
            };
            let place = at.map(|part| part.wrapping_add(self.sim.random.far_either_way()));
            let x = self.sim.random.either_way();
            let y = i32::from(self.sim.random.draw() & RISE);
            let z = self.sim.random.either_way();
            self.send_effect(haze, place, [x, y, z]);
        }
    }

    /// A ring of `count` explosions `explosion` thrown out from `at`, evenly round: each
    /// rises at half a map point a step and flies outward at `count` twentieths of a map
    /// point a step, under gravity and stopping on the ground.
    fn ring_of_explosions(&mut self, at: [i32; 3], (count, explosion): (u8, Explosion), trig: &TrigTable) {
        const RISE: i32 = 32_768;
        let count = i32::from(count);
        let outward = twentieth(count * Fixed::ONE.0);
        for place in 0..count {
            let (x, z) = turned_about_y((0, outward), part_of_a_turn(place, count), trig);
            if let Some(made) = self.make_explosion(explosion) {
                self.send_effect(made, at, [x, RISE, z]);
                self.change_effect(made, |effect| {
                    effect.flags.remove(EffectFlags::NO_GRAVITY);
                    effect.flags.insert(EffectFlags::GROUND_TEST);
                });
            }
        }
    }

    /// The end of the Stalag Blaster's shot: explosion 0, slow smoke, three shrinking
    /// pieces of [`model::STALAG_PIECE`] and [`Sample::ROCK_CRASH`].
    ///
    /// Each piece lasts 15 to 20 steps and flies out at a tenth to a fifth of a map point a
    /// step. Its heading comes from turning the projectile itself by up to 256 either way,
    /// so the turns add up from piece to piece, as in the original.
    fn end_stalag_blaster(&mut self, index: usize, at: [i32; 3], trig: &TrigTable) {
        const PIECES: usize = 3;
        self.explosion_at(Explosion(0), at);
        self.smoke_at(Smoke::Slow, at);
        for _ in 0..PIECES {
            let life = self.sim.random.draw() % 6 + 15;
            let size = i32::from(self.sim.random.draw() % 26_214) + 26_214;
            let Some(piece) = self.make_growing(model::STALAG_PIECE, size, SHRINKS, life, 0) else {
                continue;
            };
            let mut turn = self.sim.objects[index].pose.turn;
            let jitter = (self.sim.random.draw() & 511).cast_signed().wrapping_sub(256);
            (turn.x, turn.y, turn.z) = (0, turn.y.wrapping_add(jitter), 0);
            self.turn(index, turn, trig);
            let speed = i32::from(self.sim.random.draw() % 6_553) + 6_553;
            let (x, z) = turned_about_y((0, speed), turn.y, trig);
            let matrix = self.sim.objects[index].world;
            self.change_effect(piece, |effect| {
                effect.matrix = matrix;
                effect.velocity = [x, 0, z];
                effect.flags = thrown(effect.flags);
            });
        }
        self.play(Sample::ROCK_CRASH, index);
    }

    /// The end of the stone age Catapult's shot: explosion 0, slow smoke, up to five
    /// shrinking pieces of [`model::CATAPULT_PIECE`] and [`Sample::ROCK_CRASH`].
    ///
    /// Each piece lasts 15 to 20 steps and tumbles out at up to a quarter of a map point a
    /// step either way on each axis, carrying a quarter of the shot's speed across the
    /// ground and bouncing up from a quarter of its fall. A try draws its life and size
    /// even when no piece can be made.
    fn end_stone_age_catapult(&mut self, index: usize, at: [i32; 3], trig: &TrigTable) {
        const TRIES: usize = 5;
        self.explosion_at(Explosion(0), at);
        self.smoke_at(Smoke::Slow, at);
        let object = &self.sim.objects[index];
        let reach = object.reaches.sphere.0;
        let [x, y, z] = object.velocity.map(|part| part.0 >> 2);
        for _ in 0..TRIES {
            let life = self.sim.random.draw() % 6 + 15;
            let size = i32::from(self.sim.random.draw() % 26_214) + 26_214;
            let Some(piece) = self.make_growing(model::CATAPULT_PIECE, size, SHRINKS, life, 0) else {
                continue;
            };
            let velocity =
                [x, y.wrapping_neg(), z].map(|part| self.sim.random.either_way().wrapping_add(part));
            self.change_effect(piece, |effect| {
                effect.place(at);
                effect.velocity = velocity;
                effect.flags = thrown(effect.flags);
                tumble(effect, reach, trig);
            });
        }
        self.play(Sample::ROCK_CRASH, index);
    }

    /// The end of the medieval Catapult's shot: explosion 7, seven pieces of
    /// [`model::CATAPULT_PIECES`], a shake of 12 and [`Sample::EXPLODE_LOUD_1`]. The pieces
    /// last 8 steps, shrink, tumble, and fly out flat a seventh of a turn apart at an
    /// eighth of the shot's blast radius a step, without gravity or drag.
    fn end_medieval_catapult(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        const PIECE: (u16, i32, u16) = (model::CATAPULT_PIECES, 29_491, 8);
        const SEVENTHS: [i32; 7] = [0, 51, 102, 154, 205, 257, 308];
        let at = self.sim.objects[index].world.translation();
        self.explosion_at(Explosion(7), at);
        let speed = tables.projectiles.get(shot.number).blast_radius.0 >> 3;
        let reach = self.sim.objects[index].reaches.sphere.0;
        for degrees in SEVENTHS {
            let (model, size, life) = PIECE;
            let Some(piece) = self.make_growing(model, size, SHRINKS, life, 0) else {
                continue;
            };
            let (x, z) = turned_about_y((0, speed), lean::angle_of(degrees), tables.trig);
            self.change_effect(piece, |effect| {
                effect.place(at);
                effect.velocity = [x, 0, z];
                tumble(effect, reach, tables.trig);
            });
        }
        self.shake_at(12, at);
        self.play(Sample::EXPLODE_LOUD_1, index);
    }

    /// The end of the Lightning Rod's shot: slow smoke, and while its thrower is still
    /// there a spark at the thrower's muzzle and a bolt from there to the shot.
    fn end_lightning_rod(&mut self, shot: Shot, at: [i32; 3]) {
        const LIFE: u8 = 8;
        const STRETCHES: u32 = 8;
        self.smoke_at(Smoke::Slow, at);
        let thrower = shot
            .thrower
            .and_then(|number| self.sim.objects.get(number.index()))
            .filter(|object| !object.gone);
        let Some(thrower) = thrower else {
            return;
        };
        let front = thrower.model_bounds.highest[2].0;
        let muzzle = thrower
            .world
            .rows()
            .map(|[_, _, forward, place]| place.wrapping_add(float_term(forward, front)));
        if let Some(spark) = self.make_fading(-1, LIFE) {
            self.change_effect(spark, |effect| effect.place(muzzle));
        }
        self.bolt(muzzle, at, STRETCHES);
    }

    /// The end of the Blast Cannon's shot: a shake of 32, up to 36 flames
    /// ([`model::TRAIL_FLAME`]) and [`Sample::EXPLODE_LOUD_2`].
    ///
    /// The flames last 20 to 39 steps. They start a map point out in three rings, 30, 90
    /// and 150 degrees from straight up, and fly outward at that distance a step, halved
    /// across the ground. Each falls, casts no shadow, fades once its life is over, and
    /// leaves an explosion and a scorch mark where it lands.
    fn end_blast_cannon(&mut self, index: usize, at: [i32; 3], trig: &TrigTable) {
        const FROM_UP: [i32; 3] = [30, 90, 150];
        const ROUND: i32 = 32;
        const AROUND: i32 = 12;
        self.shake_at(32, at);
        for (tilt, place) in FROM_UP
            .into_iter()
            .flat_map(|tilt| (0..AROUND).map(move |place| (tilt, place)))
        {
            let life = self.sim.random.draw() % 20 + 20;
            let Some(piece) = self.make_model(model::TRAIL_FLAME, life, None) else {
                continue;
            };
            let (y, z) = seen::turned((Fixed::ONE.0, 0), lean::angle_of(tilt), trig);
            let (x, z) = turned_about_y((0, z), lean::angle_of(place * ROUND), trig);
            let half = |part: i32| rounded(f64::from(part) * 0.5);
            self.send_effect(
                piece,
                [0, 1, 2].map(|axis| at[axis].wrapping_add([x, y, z][axis])),
                [half(x), y, half(z)],
            );
            self.change_effect(piece, |effect| {
                effect.flags = (effect.flags - EffectFlags::NO_GRAVITY - EffectFlags::NO_DRAG)
                    | EffectFlags::UNUSED_0
                    | EffectFlags::GROUND_TEST
                    | EffectFlags::ENDS_ON_LANDING;
                effect.drawing = drawing::GLOW_LIT;
                effect.no_shadow = true;
                effect.on_landing = Some(Routine::FlameLands);
                if let Sort::Model(model) = &mut effect.sort {
                    model.fade = -3;
                }
            });
        }
        self.play(Sample::EXPLODE_LOUD_2, index);
    }

    /// The end of the Hunter Killer, unless it came home: [`Sample::EXPLODE_LOUD_1`],
    /// explosion 7 and up to four of explosion 0, thrown on at its velocity give or take a
    /// tenth of a map point on each axis, falling and dragged.
    fn end_hunter_killer(&mut self, index: usize, at: [i32; 3]) {
        const TRIES: usize = 4;
        const DRIFT: (u16, i32) = (13_107, 6_553);
        self.play(Sample::EXPLODE_LOUD_1, index);
        self.explosion_at(Explosion(7), at);
        let velocity = self.sim.objects[index].velocity.map(|part| part.0);
        for _ in 0..TRIES {
            let Some(made) = self.make_explosion(Explosion(0)) else {
                continue;
            };
            let velocity = velocity.map(|part| {
                i32::from(self.sim.random.draw() % DRIFT.0)
                    .wrapping_add(part)
                    .wrapping_sub(DRIFT.1)
            });
            self.send_effect(made, at, velocity);
            self.change_effect(made, |effect| {
                effect.flags = (effect.flags - EffectFlags::NO_GRAVITY - EffectFlags::NO_DRAG)
                    | EffectFlags::GROUND_TEST;
            });
        }
    }

    /// The end of the Large Cannon's shot: explosion 1, up to three of explosion 2 thrown
    /// from within a quarter of a map point of it at up to a quarter of a map point a step,
    /// a shake of 12 and [`Sample::EXPLODE_LOUD_2`].
    fn end_large_cannon(&mut self, index: usize, at: [i32; 3]) {
        const THROWN: usize = 3;
        self.explosion_at(Explosion(1), at);
        for _ in 0..THROWN {
            let Some(made) = self.make_explosion(Explosion(2)) else {
                continue;
            };
            let place = at.map(|part| part.wrapping_add(self.sim.random.either_way()));
            let velocity = [0; 3].map(|_: i32| self.sim.random.either_way());
            self.send_effect(made, place, velocity);
            self.change_effect(made, |effect| effect.flags = thrown(effect.flags));
        }
        self.shake_at(12, at);
        self.play(Sample::EXPLODE_LOUD_2, index);
    }

    /// The end of the Grenade Launcher's shot: a scorch mark when it is on the ground,
    /// explosion 7, five pieces of [`model::GRENADE_PIECE`] and [`Sample::EXPLODE_LOUD_1`].
    ///
    /// The pieces last 8 steps and run out flat a fifth of a turn apart at an eighth of
    /// the shot's blast radius a step, without gravity or drag. Each shows one of the four
    /// pictures from [`picture::GRENADE_PIECES`] at random.
    fn end_grenade_launcher(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        const PIECES: i32 = 5;
        const LIFE: u16 = 8;
        let at = self.sim.objects[index].world.translation();
        self.ground_scorch(index, tables.trig);
        self.explosion_at(Explosion(7), at);
        let radius = tables.projectiles.get(shot.number).blast_radius.0;
        let [speed, _, _] = over([radius, 0, 0], PIECES_SPEED_OVER);
        for place in 0..PIECES {
            let Some(piece) = self.make_model(model::GRENADE_PIECE, LIFE, None) else {
                continue;
            };
            let picture =
                u8::try_from((self.sim.random.draw() & 3) + u16::from(picture::GRENADE_PIECES)).unwrap_or(0);
            let (x, z) = turned_about_y((0, speed), part_of_a_turn(place, PIECES), tables.trig);
            self.send_effect(piece, at, [x, 0, z]);
            self.change_effect(piece, |effect| {
                effect.show_picture(picture);
                effect.no_shadow = true;
                effect.flags.remove(EffectFlags::ENDS_ON_LANDING);
                effect
                    .flags
                    .insert(EffectFlags::GROUND_TEST | EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG);
            });
        }
        self.play(Sample::EXPLODE_LOUD_1, index);
    }

    /// The end of the Incendiary Cannon's shot. One that does not split leaves explosion 6.
    /// One that does leaves explosion 1, plays [`Sample::FLAMETHROWER_FIRES`] and breaks into up to
    /// eight fragments where it is, each lasting 40 steps, its speed across the ground
    /// changed by up to a quarter of a map point either way. One with no thrower makes no
    /// fragments.
    fn end_incendiary_cannon(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        const PIECES: usize = 8;
        const COUNT: u16 = 40;
        let object = &self.sim.objects[index];
        let (position, velocity) = (object.pose.position, object.velocity.map(|part| part.0));
        let at = position.map(|part| part.0);
        if !shot.splits() {
            self.explosion_at(Explosion(6), at);
            return;
        }
        self.explosion_at(Explosion(1), at);
        self.play(Sample::FLAMETHROWER_FIRES, index);
        let Some(thrower) = shot.thrower else {
            return;
        };
        let number = Projectile::IncendiaryFragment.number();
        for _ in 0..PIECES {
            let Some(piece) = self.make_shot(thrower.index(), number, tables) else {
                continue;
            };
            let pose = Pose {
                position,
                ..self.sim.objects[piece].pose
            };
            self.place(piece, pose, tables.trig);
            self.change_shot(piece, |shot| {
                shot.timed = true;
                shot.steps_left = COUNT;
            });
            let x = self.sim.random.either_way().wrapping_add(velocity[0]);
            let z = self.sim.random.either_way().wrapping_add(velocity[2]);
            self.sim.objects[piece].velocity = [x, velocity[1], z].map(Fixed);
        }
    }

    /// The end of a Hidden Mine: a scorch mark when it is on the ground, up to seven of
    /// explosion 2 thrown up at 0.8 and out at half a map point a step, about a seventh of
    /// a turn apart, and [`Sample::EXPLODE_LOUD_2`]. On the ground it also shakes the map at
    /// its position.
    fn end_hidden_mine(&mut self, index: usize, at: [i32; 3], trig: &TrigTable) {
        const THROWN: usize = 7;
        const APART: i16 = 580;
        const UP_AND_OUT: (i32, i32) = (52_428, 32_768);
        self.ground_scorch(index, trig);
        let mut angle = 0_i16;
        for _ in 0..THROWN {
            if let Some(made) = self.make_explosion(Explosion(2)) {
                let (x, z) = turned_about_y((0, UP_AND_OUT.1), angle, trig);
                self.send_effect(made, at, [x, UP_AND_OUT.0, z]);
                self.change_effect(made, |effect| effect.flags.remove(EffectFlags::NO_GRAVITY));
                angle = angle.wrapping_add(APART);
            }
        }
        self.play(Sample::EXPLODE_LOUD_2, index);
        let object = &self.sim.objects[index];
        if !object.aloft {
            let position = object.pose.position.map(|part| part.0);
            self.shake_at(16, position);
        }
    }

    /// The end of the Persuader Beam's shot: [`Sample::EXPLOSION`] and up to eight pieces of
    /// spray ([`model::SPRAY_PIECE`]) lasting 16 to 23 steps, each up to a map point from
    /// the shot and drifting up to a tenth of a map point a step either way across the
    /// ground. A try draws its life even when no piece can be made.
    fn end_persuader_beam(&mut self, index: usize, at: [i32; 3]) {
        const TRIES: usize = 8;
        const DRIFT: (u16, i32) = (13_107, 6_553);
        self.play(Sample::EXPLOSION, index);
        for _ in 0..TRIES {
            let life = (self.sim.random.draw() & 7) + 16;
            let Some(piece) = self.make_model(model::SPRAY_PIECE, life, None) else {
                continue;
            };
            let place = at.map(|part| part.wrapping_add(self.sim.random.far_either_way()));
            let x = i32::from(self.sim.random.draw() % DRIFT.0) - DRIFT.1;
            let z = i32::from(self.sim.random.draw() % DRIFT.0) - DRIFT.1;
            self.send_effect(piece, place, [x, 0, z]);
            self.change_effect(piece, |effect| {
                effect.show_picture(picture::SPRAY_PIECES);
                effect.no_shadow = true;
                effect.drawing = drawing::BRIGHT_LIT;
            });
        }
    }
}

/// Gives a shrinking piece a spin from its own velocity, as the mover tumbles an object
/// ([`tumbling`]).
fn tumble(effect: &mut Effect, reach: i32, trig: &TrigTable) {
    let turn = tumbling(effect.velocity, reach);
    if let Sort::Model(model) = &mut effect.sort
        && let Some(growth) = &mut model.growth
    {
        growth.matrix = growth.matrix.product(&turn.matrix(trig));
    }
}

/// The turn the mover tumbles a thing by for a step: about x by its speed along z and about
/// z by its speed along x, 64 degrees at a speed of `reach`. The x angle is negated for a z
/// speed below 0 and the z angle for an x speed above 0.
pub(in crate::world) fn tumbling(velocity: [i32; 3], reach: i32) -> Turn {
    let [x, _, z] = velocity;
    let angle = |speed: i32| {
        let degrees = f64::from(speed.wrapping_abs() << 6) / f64::from(reach) * f64::from(Fixed::ONE.0);
        lean::fine_angle_of(rounded(degrees))
    };
    Turn {
        order: TurnOrder::Zxy,
        x: if z < 0 { angle(z).wrapping_neg() } else { angle(z) },
        y: 0,
        z: if x > 0 { angle(x).wrapping_neg() } else { angle(x) },
    }
}

/// The flags of a piece that is thrown: it falls, is dragged and bounces on the ground.
fn thrown(flags: EffectFlags) -> EffectFlags {
    (flags - EffectFlags::NO_GRAVITY - EffectFlags::NO_DRAG - EffectFlags::ENDS_ON_LANDING)
        | EffectFlags::UNUSED_0
        | EffectFlags::GROUND_TEST
}
