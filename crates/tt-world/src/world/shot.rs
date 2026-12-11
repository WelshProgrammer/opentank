//! A projectile in the world: its makers, its step, pointing along its velocity,
//! its landing and its end.

use tt_formats::Fixed;
use tt_formats::objects::{ObjectClass, Projectile, ProjectileNumber};
use tt_formats::trig::TrigTable;
use tt_maths::{
    Matrix, Turn, TurnOrder, TurnUnits as _, angle_between, arcsine_heading, float_term, root, whole_degrees,
};

use tt_formats::player::Player;
use tt_formats::report::Scope;

use super::effects::HAZE_RISE;
use super::{CAMPAIGN_PLAYER, Tables, World};
use crate::armour::HitSlot;
use crate::create;
use crate::drawing::GLOW;
use crate::effect::{EffectFlags, Explosion, Frames, Growth, Model, Picture, Smoke, Sort, model, picture};
use crate::liquid::record::Hit;
use crate::material::MaterialNumber;
use crate::object::{
    Bounds, Flags, Kind, NOBODY, Object, ObjectNumber, Pose, Reaches, Shadow, Side, TeamColour,
};
use crate::shot::{self, Facts, HunterKiller, Make, Shot, Thrown};

mod bolt;
pub(super) mod ends;
mod hunter_killer;
mod steps;

/// What each value of a model's box becomes when it is 0, and the boxes of
/// the projectiles with no model: a cube and a slab.
const LEAST: [i32; 3] = [-65_536, -6_553, -65_536];
const GREATEST: [i32; 3] = [65_536, 6_553, 65_536];
const CUBE: i32 = 32_768;

/// The strength the maker of the Ripper's shot gives it, which the Ripper sets to 4 before
/// the throw, and the strength of a Bomb.
const RIPPER_STRENGTH: i16 = 1_024;
const BOMB_STRENGTH: i16 = 1_024;

/// The shots the maker of the Hunter Killer gives it.
const HUNTER_KILLER_SHOTS: u8 = 10;

/// What a Bomb that has hung from a carrier burns itself by each step.
const BURNS_BY: i16 = 10;

/// The strength at or below which a burning Bomb starts [`MaterialNumber::SHAKES_HARD`].
const NEARLY_BURNT: i16 = 20;

/// What the Flechette Gun's shot spins about z each step.
const SPIN: i16 = 534;

/// The colour the maker of the turret's side shot gives it.
const SIDE_SHOT_COLOUR: u8 = 66;

impl World {
    fn shots(&self) -> usize {
        let shot = |object: &&Object| !object.gone && matches!(object.kind, Kind::Shot(_));
        self.sim.objects.iter().filter(shot).count()
    }

    /// Makes projectile `number` for the object at `thrower` and says where it is.
    ///
    /// Nothing is made once [`shot::MOST`] projectiles are live. The projectile stays
    /// aloft, held in the map and unharmed, carries its thrower's tank's shot strength (1
    /// with none), and takes its weight, flags and side from its number.
    ///
    /// A projectile with a model takes the model's box, any side of 0 widened to a default.
    /// The few with no model take a cube of half a map point each way or a slab, as
    /// [`Make`] says. A number that should have a model and has none makes nothing. The
    /// original also checks a limit of 1,424 instances, which a level never reaches.
    pub(super) fn make_shot(
        &mut self,
        thrower: usize,
        number: ProjectileNumber,
        tables: &Tables<'_>,
    ) -> Option<usize> {
        self.make_shot_of(Some(thrower), number, tables)
    }

    /// A projectile left lying in the level: a Mine, a Hidden Mine or a Bomb, with no
    /// thrower and a box of half a map point each way. With `placed` it takes those flags
    /// whole and is placed at that pose, as the loader does; without, it keeps the maker's
    /// flags and is left for its caller to place.
    ///
    /// A Hidden Mine belongs to `owner`: it counts as having hung from a carrier, has a
    /// strength of 10, takes the owner's side unless that is nobody, and is hidden, with
    /// no shadow, from everyone but its owner. A Bomb has a strength of 1,024, armour class
    /// 0 and its two followers ([`World::bomb_followers`]).
    pub(crate) fn lay_shot(
        &mut self,
        number: ProjectileNumber,
        owner: Player,
        placed: Option<(Flags, Pose)>,
        tables: &Tables<'_>,
    ) -> Option<ObjectNumber> {
        const LAID_STRENGTH: i16 = 10;
        let index = self.make_shot_of(None, number, tables)?;
        let bounds = Bounds {
            lowest: [Fixed(-CUBE); 3],
            highest: [Fixed(CUBE); 3],
        };
        let object = &mut self.sim.objects[index];
        (object.bounds, object.model_bounds) = (bounds, bounds);
        object.reaches = Reaches::of(&bounds);
        match Projectile::from(number) {
            Projectile::HiddenMine => {
                object.strength = LAID_STRENGTH;
                if owner != NOBODY {
                    object.side = Side::Player(owner);
                }
                object.hidden = owner != CAMPAIGN_PLAYER;
                if object.hidden {
                    object.shadow = Shadow::Taken;
                }
                self.change_shot(index, |shot| {
                    shot.extra = owner.raw();
                    shot.hung = true;
                });
            }
            Projectile::Bomb => {
                object.strength = BOMB_STRENGTH;
                object.armour.class = 0;
                self.bomb_followers(index);
            }
            _ => {}
        }
        if let Some((flags, pose)) = placed {
            self.sim.objects[index].flags = flags;
            self.place(index, pose, tables.trig);
        }
        ObjectNumber::new(index)
    }

    /// The two models that follow the Bomb at `index` for good, kept out of view: the
    /// second a map point up its y axis with [`picture::FOLLOWER`] and a scale that is
    /// never written and so is 0.
    fn bomb_followers(&mut self, index: usize) {
        let followed = ObjectNumber::new(index);
        let made = model::BOMB_FOLLOWERS.map(|model| {
            let made = self.make_model(model, Model::LASTS, followed)?;
            self.change_effect(made, |effect| effect.flags.insert(EffectFlags::KEPT_OUT_OF_VIEW));
            Some(made)
        });
        if let Some(second) = made[1] {
            self.change_effect(second, |effect| {
                effect.show_picture(picture::FOLLOWER);
                if let Sort::Model(model) = &mut effect.sort {
                    model.growth = Some(Growth {
                        matrix: Matrix::IDENTITY.with_translation([0, Fixed::ONE.0, 0]),
                        rate: 0,
                    });
                }
            });
        }
        self.change_shot(index, |shot| shot.followers = made);
    }

    pub(super) fn make_shot_of(
        &mut self,
        thrower: Option<usize>,
        number: ProjectileNumber,
        tables: &Tables<'_>,
    ) -> Option<usize> {
        if self.shots() >= shot::MOST {
            return None;
        }
        let type_number = ObjectClass::Projectile.type_number(number.get(), 0);
        let projectile = Projectile::from(number);
        let facts = Facts::of(projectile);
        let bounds = match facts.make {
            Make::Cube => Bounds {
                lowest: [Fixed(-CUBE); 3],
                highest: [Fixed(CUBE); 3],
            },
            Make::Slab => Bounds {
                lowest: LEAST.map(Fixed),
                highest: GREATEST.map(Fixed),
            },
            Make::Model => {
                let Some(type_number) = type_number else {
                    let thrown_by = thrower.map(|thrower| &self.sim.objects[thrower]);
                    tt_formats::unknown_id!(
                        Scope::Level,
                        called "projectile",
                        number.get(),
                        key = thrower,
                        stage = "made",
                        thrower = ?thrower,
                        thrower_kind = ?thrown_by.map(|object| object.kind),
                        thrower_type = ?thrown_by.and_then(|object| object.type_number),
                        thrower_side = ?thrown_by.map(|object| object.side),
                        tank = ?thrower.and_then(|thrower| self.tank_of(thrower))
                    );
                    return None;
                };
                let model = create::bounds_of(tables, type_number).unwrap_or_default();
                let filled = |value: Fixed, or: i32| if value == Fixed::ZERO { Fixed(or) } else { value };
                Bounds {
                    lowest: [0, 1, 2].map(|axis| filled(model.lowest[axis], LEAST[axis])),
                    highest: [0, 1, 2].map(|axis| filled(model.highest[axis], GREATEST[axis])),
                }
            }
        };
        let tank = thrower
            .and_then(|thrower| self.tank_of(thrower))
            .and_then(ObjectNumber::new);
        let setup = facts.setup;
        let made = (Flags::NEW - Flags::DRAGGED - Flags::STOPS_WHEN_SLOW)
            | Flags::HELD_IN_MAP
            | Flags::INVULNERABLE
            | Flags::STAYS_ALOFT;
        let record = Shot {
            hunter_killer: HunterKiller {
                shots_left: if projectile == Projectile::HunterKiller {
                    HUNTER_KILLER_SHOTS
                } else {
                    0
                },
                ..HunterKiller::default()
            },
            number,
            multiplier: tank
                .and_then(|tank| self.shot_strength(tank))
                .unwrap_or(Fixed::ONE.0),
            thrower: thrower.and_then(ObjectNumber::new),
            ..Shot::new(number)
        };
        let mut pose = Pose::NEW;
        if let Some(order) = facts.turn_order {
            pose.turn.order = order;
        }
        let object = Object {
            type_number: type_number.filter(|_| facts.make == Make::Model),
            model: type_number.filter(|_| facts.make == Make::Model),
            flags: (made | setup.set) - setup.clear,
            aloft: setup.aloft,
            weight: shot::WEIGHT,
            bounds,
            model_bounds: bounds,
            side: setup.side,
            strength: if projectile == Projectile::Ripper {
                RIPPER_STRENGTH
            } else {
                0
            },
            picture: facts.picture.and_then(Picture::start),
            frames: facts.picture.map_or(Frames::Hidden, |_| Frames::Shown),
            ..Object::new(Kind::Shot(record), pose)
        };
        let made = self.add(object, tables.trig).map(ObjectNumber::index)?;
        if let Some(animation) = facts.animation {
            self.animate(made, animation);
        }
        match projectile {
            Projectile::IncendiaryFragment => self.sim.objects[made].drawing = GLOW,
            Projectile::TurretSideShot => {
                self.sim.objects[made].colour = Some(TeamColour::Entry(SIDE_SHOT_COLOUR));
            }
            _ => {}
        }
        Some(made)
    }

    /// Changes the record of the projectile at `index`.
    pub(super) fn change_shot(&mut self, index: usize, change: impl FnOnce(&mut Shot)) {
        if let Kind::Shot(mut shot) = self.sim.objects[index].kind {
            change(&mut shot);
            self.sim.objects[index].kind = Kind::Shot(shot);
        }
    }

    /// Leaves the projectile at `index` where a throw has it: placed, moving, with its
    /// count of steps running, without drag, and with gravity for a lob and without it for
    /// a straight shot.
    pub(super) fn launch(&mut self, index: usize, thrown: Thrown, falls: bool, trig: &TrigTable) {
        let object = &mut self.sim.objects[index];
        object.flags.remove(Flags::DRAGGED);
        object.flags.set(Flags::NO_GRAVITY, !falls);
        object.velocity = thrown.velocity.map(Fixed);
        let pose = Pose {
            position: thrown.position.map(Fixed),
            ..object.pose
        };
        self.place(index, pose, trig);
        self.change_shot(index, |shot| {
            shot.timed = true;
            shot.steps_left = thrown.flight;
        });
    }

    /// Points the projectile at `index` along its velocity.
    ///
    /// It pitches by the velocity's climb, worked in whole degrees as the original does,
    /// and one 4,096th of a turn lower when diving. It heads the way the velocity goes
    /// across the ground, with no roll.
    pub(super) fn point(&mut self, index: usize, trig: &TrigTable) {
        const UP: [i32; 3] = [0, Fixed::ONE.0, 0];
        let object = &self.sim.objects[index];
        let velocity = object.velocity.map(|part| part.0);
        let [x, _, z] = velocity;
        let across = root(i64::from(float_term(x, x)) + i64::from(float_term(z, z)));
        let from_up = angle_between(velocity, UP, trig);
        let whole = whole_degrees(from_up);
        let degrees = if whole - 90 > 180 { whole - 450 } else { whole - 90 };
        let pitch = (degrees * i32::TURN / 360) & i32::ANGLE_MASK;
        let pitch = if degrees < 0 { pitch - 1 } else { pitch };
        let turn = Turn {
            x: i16::try_from(pitch).unwrap_or_default(),
            y: arcsine_heading(z, x, across, trig).cast_signed(),
            z: 0,
            ..object.pose.turn
        };
        self.turn(index, turn, trig);
    }

    /// The step of the projectile at `index`.
    ///
    /// A timed projectile is destroyed when its count runs out. Then by its number:
    ///
    /// - the Stalag Blaster's and the Ice Blaster's shots point along their velocity;
    /// - the Lava Thrower's shot and the four flames leave a heat haze over their top, two
    ///   steps in ten for lava and one for a flame;
    /// - the Flechette Gun's shot spins;
    /// - the Incendiary Cannon's fragment leaves smoke five steps in ten and a heat haze two
    ///   in ten, both of which land, and points;
    /// - a Hidden Mine or a Bomb on a crane's carrier counts as having hung from then on,
    ///   and a Bomb that has hung burns itself each step and shakes hard once nearly burnt;
    /// - any other is stepped by [`World::step_by_number`], with this step's count.
    ///
    /// The original keeps one more bit on the instances of the Grenade Launcher's and the
    /// Incendiary Cannon's shots, which nothing reads, so it is not kept.
    pub(super) fn step_shot(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        let trig = tables.trig;
        if shot.timed {
            if shot.steps_left == 0 {
                self.destroy(index);
            } else {
                self.change_shot(index, |shot| shot.steps_left -= 1);
            }
        }
        match shot.projectile() {
            Projectile::Bomb if shot.hung => {
                let mut hit = Hit::default();
                hit.0[HitSlot::Fire.index()] = BURNS_BY;
                self.hurt(index, hit, trig);
                let object = &mut self.sim.objects[index];
                if object.strength() <= NEARLY_BURNT && !object.material.runs() {
                    object.material.start(MaterialNumber::SHAKES_HARD);
                }
            }
            Projectile::HiddenMine | Projectile::Bomb => {
                let parent = self.sim.objects[index]
                    .parent
                    .map(|parent| &self.sim.objects[parent.index()]);
                if parent.is_some_and(|parent| !parent.gone && parent.kind == Kind::Carrier) {
                    self.change_shot(index, |shot| shot.hung = true);
                }
            }
            Projectile::StalagBlaster | Projectile::IceBlaster => self.point(index, trig),
            Projectile::LavaThrower
            | Projectile::StoneAgeFlamethrower
            | Projectile::MedievalFlamethrower
            | Projectile::ModernFlamethrower
            | Projectile::FutureFlamethrower => {
                let least = if shot.projectile() == Projectile::LavaThrower {
                    8
                } else {
                    9
                };
                if self.sim.random.draw() % 10 >= least
                    && let Some(haze) = self.make_haze()
                {
                    let object = &self.sim.objects[index];
                    let [x, y, z] = object.pose.position.map(|part| part.0);
                    let over = y.wrapping_add(object.bounds.highest[1].0);
                    self.send_effect(haze, [x, over, z], [0, HAZE_RISE, 0]);
                }
            }
            Projectile::FlechetteGun => {
                let mut turn = self.sim.objects[index].pose.turn;
                turn.z = turn.z.wrapping_add(SPIN);
                self.turn(index, turn, trig);
            }
            Projectile::IncendiaryFragment => {
                let at = self.sim.objects[index].world.translation();
                if self.sim.random.draw() % 10 > 4 {
                    let kind = if self.sim.random.draw() % 2 == 1 {
                        Smoke::Slow
                    } else {
                        Smoke::Quick
                    };
                    if let Some(smoke) = self.make_smoke(kind) {
                        self.send_effect(smoke, at, [0; 3]);
                        self.change_effect(smoke, |effect| effect.flags.insert(EffectFlags::GROUND_TEST));
                    }
                }
                if self.sim.random.draw() % 10 > 7
                    && let Some(haze) = self.make_haze()
                {
                    let velocity = self.sim.objects[index].velocity.map(|part| part.0);
                    self.send_effect(haze, at, velocity);
                    self.change_effect(haze, |effect| effect.flags.insert(EffectFlags::GROUND_TEST));
                }
                self.point(index, trig);
            }
            _ => {
                if let Kind::Shot(shot) = self.sim.objects[index].kind {
                    self.step_by_number(index, shot, tables);
                }
            }
        }
    }

    /// What the ground does to the projectile at `index`, by its number: some leave a
    /// scorch mark, most are landed and most are destroyed. The Grenade Launcher's shot
    /// gets its drag back, and the Hunter Killer has a landing of its own. Says whether it
    /// is landed and, when it is, whether with a sound: only those two are.
    pub(super) fn land_shot(&mut self, index: usize, shot: Shot, trig: &TrigTable) -> Option<bool> {
        let landing = Facts::of(shot.projectile()).landing;
        if shot.projectile() == Projectile::HunterKiller {
            self.hunter_killer_lands(index, shot);
        }
        if let Some(scorch) = landing.scorch {
            let life = self.sim.random.draw() % scorch.spread + scorch.least;
            self.scorch_under(index, (life, scorch.size), trig);
        }
        if shot.projectile() == Projectile::GrenadeLauncher {
            self.sim.objects[index].flags.insert(Flags::DRAGGED);
        }
        if landing.ends {
            self.destroy(index);
        }
        landing.lands.then_some(landing.sounds)
    }

    /// The landing of the Hunter Killer at `index`. On its first landing its flight ends,
    /// it has 60 steps to live, it turns in [`TurnOrder::Zxy`] order, and it tumbles and
    /// drags along the ground in place of staying aloft. Every landing makes a small
    /// explosion.
    fn hunter_killer_lands(&mut self, index: usize, shot: Shot) {
        const LIVES: u16 = 60;
        if !shot.timed {
            self.change_shot(index, |shot| {
                shot.timed = true;
                shot.steps_left = LIVES;
                shot.hunter_killer.flight = 0;
            });
            let object = &mut self.sim.objects[index];
            object.flags.insert(Flags::TUMBLES | Flags::DRAGGED);
            object.flags.remove(Flags::STAYS_ALOFT);
            object.pose.turn.order = TurnOrder::Zxy;
        }
        let at = self.sim.objects[index].world.translation();
        self.explosion_at(Explosion(0), at);
    }

    /// The end of the projectile at `index` as it is freed.
    ///
    /// The routine of its number runs first ([`World::end_by_number`]). Then a projectile
    /// with a blast radius blasts. The original has a flag that would stop the blast, but
    /// it is never set.
    pub(super) fn end_shot(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        self.end_by_number(index, shot, tables);
        let record = *tables.projectiles.get(shot.number);
        if record.blast_radius != Fixed::ZERO {
            self.blast(index, shot, &record, tables);
        }
    }
}
