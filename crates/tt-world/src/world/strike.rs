//! What a projectile does to what it meets: the hit of each projectile with the end most of
//! them share, the damage and who a kill counts for, and who a shot belongs to.

use tt_formats::Fixed;
use tt_formats::objects::{ObjectClass, PartKind, Projectile, ProjectileRecord};
use tt_formats::player::Player;
use tt_maths::{float_term, unit};

use super::effects::SMOKE_RISE;
use super::handlers::Hit;
use super::{CAMPAIGN_PLAYER, HUMAN_PLAYER, NO_OWNER, Tables, World};
use crate::animation::shared;
use crate::armour::HitSlot;
use crate::drawing::GLOW_LIT;
use crate::effect::{EffectFlags, Explosion, Smoke, picture};
use crate::liquid::record::Hit as Harm;
use crate::machine::{Sheep, SheepState};
use crate::object::{Flags, Kind, NOBODY, ObjectNumber, Pose, Reaches, TurretHolder};
use crate::seen;
use crate::shot::Shot;
use crate::sound::Sample;

/// The steps of a hit: what the Ice Blaster's shot makes its target flash and wait and the
/// Lightning Rod's adds to a tank's wait, what [`Projectile::Projectile19`] adds, and what
/// the Persuader Beam's shot adds.
const STUNNED: u16 = 60;
const HELD_UP: u16 = 12;
const SNEEZED_AT: u16 = 80;

/// The fire a flame sets: 4 hits, 20 steps apart.
const FIRE_HITS: u8 = 4;
const FIRE_WAIT: u8 = 20;

/// The steps [`Projectile::Projectile10`] lives once its last hit is used up.
const LAST_STEPS: u16 = 50;

/// What a tank's heading loses to a hit of the Roton's shot, and the sparks the hit throws.
const SPUN: i16 = 250;
const SPARKS: usize = 5;

/// The heat hazes a tank flattened by the Vortex Cannon's shot throws.
const FLATTENED_HAZES: usize = 12;

/// How a hit ends: whether the projectile is destroyed and whether the two
/// bounce.
#[derive(Clone, Copy)]
struct Ending {
    ends: bool,
    bounces: bool,
}

const ENDS: Ending = Ending {
    ends: true,
    bounces: false,
};
const ENDS_AND_BOUNCES: Ending = Ending {
    ends: true,
    bounces: true,
};
const BOUNCES: Ending = Ending {
    ends: false,
    bounces: true,
};
const GOES_ON: Ending = Ending {
    ends: false,
    bounces: false,
};

/// A hit as a projectile's routine gets it: the hit with the projectile first, the
/// projectile's record and its row of the projectile table.
struct Struck {
    hit: Hit,
    shot: Shot,
    record: ProjectileRecord,
}

impl World {
    /// The player a shot belongs to: the owner of the tank whose weapon threw it, or of
    /// the turret top that threw it, and otherwise [`NOBODY`].
    pub(super) fn shot_owner(&self, shot: usize) -> Player {
        let Kind::Shot(record) = self.sim.objects[shot].kind else {
            return NOBODY;
        };
        let thrower = record
            .thrower
            .map(|thrower| self.sim.objects[thrower.index()].kind);
        if let Some(Kind::TurretTop(top)) = thrower {
            return top.owner();
        }
        let weapon = record.thrower.map(ObjectNumber::index).filter(|thrower| {
            let object = &self.sim.objects[*thrower];
            matches!(object.kind, Kind::Part(part) if part.kind() == PartKind::Weapon)
        });
        let tank = weapon.and_then(|weapon| self.tank_of(weapon));
        tank.and_then(|tank| self.sim.objects[tank].owner)
            .unwrap_or(NOBODY)
    }

    /// Whether the owner rule keeps `x` from being tested against the shot `y`: a tank,
    /// a part-o-matic or a turret whose top is still there is kept from its own owner's
    /// shots, and a receiver from the shots of every player of the level but the one at
    /// the keyboard.
    pub(super) fn own_shot(&self, x: usize, y: usize) -> bool {
        if !matches!(self.sim.objects[y].kind, Kind::Shot(_)) {
            return false;
        }
        if matches!(self.sim.objects[x].kind, Kind::Receiver(_)) {
            return self.keeps_receiver_out(self.shot_owner(y));
        }
        let top_of = |holder: TurretHolder| {
            let top = &self.sim.objects[holder.top?.index()];
            match top.kind {
                Kind::TurretTop(state) if !top.gone => Some(state.owner()),
                _ => None,
            }
        };
        let owner = match self.sim.objects[x].kind {
            Kind::Tank => self.sim.objects[x].owner,
            Kind::Machine(machine) => Some(machine.owner),
            Kind::TurretHolder(holder) => top_of(holder),
            _ => None,
        };
        owner == Some(self.shot_owner(y))
    }

    /// Whether the kind rule keeps the shot at `shot` from hitting `other` by who fired
    /// it: a flyer of its own player, the funnel of the [`CAMPAIGN_PLAYER`]'s part-o-matic
    /// against that player's shots, and a receiver as the owner rule has it. A funnel
    /// whose holder cannot be found lets the shot through; the original answers that with
    /// a byte it never set, which is seldom 0.
    pub(super) fn kind_keeps_shot(&self, shot: usize, other: usize) -> bool {
        if !matches!(self.sim.objects[shot].kind, Kind::Shot(_)) {
            return false;
        }
        let owner = self.shot_owner(shot);
        match self.sim.objects[other].kind {
            Kind::Flyer => self.sim.objects[other].owner == Some(owner),
            Kind::Funnel => {
                let machine = self.holder_of(other).and_then(|holder| self.machine_at(holder));
                owner == CAMPAIGN_PLAYER && machine.is_some_and(|machine| machine.owner == owner)
            }
            Kind::Receiver(_) => self.keeps_receiver_out(owner),
            _ => false,
        }
    }

    /// Whether a receiver is kept from the shots of `owner`: any player of the level but
    /// the one at the keyboard.
    fn keeps_receiver_out(&self, owner: Player) -> bool {
        owner.is_player() && owner != HUMAN_PLAYER && owner.index() < self.sim.player_eras.len()
    }

    fn is_tank(&self, index: usize) -> bool {
        self.sim.objects[index].kind == Kind::Tank
    }

    fn is_tank_part(&self, index: usize) -> bool {
        matches!(self.sim.objects[index].kind, Kind::Part(_))
    }

    fn add_wait(&mut self, tank: usize, steps: u16) {
        if let Some(driver) = self.driver_at(tank) {
            driver.wait_for(steps);
        }
    }

    /// The spark of a hit where the projectile at `p` is, fading by `change` a step for
    /// `life` steps, with `velocity` and `flags`. It shows [`picture::SPARK`] in one of
    /// seven shade rows at random, drawn after any random numbers `velocity` takes.
    fn hit_spark(
        &mut self,
        (change, life): (i8, u8),
        p: usize,
        velocity: impl FnOnce(&mut Self) -> [i32; 3],
        flags: EffectFlags,
    ) {
        let Some(spark) = self.make_fading(change, life) else {
            return;
        };
        let at = self.sim.objects[p].world.translation();
        let velocity = velocity(self);
        let row = u8::try_from(self.sim.random.draw() % 7).unwrap_or(0);
        self.send_effect(spark, at, velocity);
        self.change_effect(spark, |effect| {
            effect.flags = flags;
            effect.show_picture(picture::SPARK);
            effect.shade_row = row;
        });
    }

    /// What the Rock Cannon's shot leaves where it hits: a copy of its model that goes on
    /// with its velocity for 20 steps, falling, and bounces off the ground.
    fn leave_shot(&mut self, p: usize) {
        let object = &self.sim.objects[p];
        let (model, world, velocity) = (
            object.type_number,
            object.world,
            object.velocity.map(|part| part.0),
        );
        if let Some(left) = model.and_then(|model| self.make_model(model.get(), 20, None)) {
            self.change_effect(left, |effect| {
                effect.flags = EffectFlags::UNUSED_0 | EffectFlags::GROUND_TEST | EffectFlags::UNUSED_3;
                effect.matrix = world;
                effect.velocity = velocity;
            });
        }
    }

    /// The ricochet the hit of a Flechette Gun's, Machine Gun's, Heavy Machine Gun's or Twin
    /// Autocannon's shot plays: [`Sample::RICOCHET`] 8 times in 10, otherwise
    /// [`Sample::OTHER_RICOCHET`]. None of the four bounces off what it hits.
    fn ricochet(&mut self, shot: usize) {
        let sample = if self.sim.random.draw() % 10 < 8 {
            Sample::RICOCHET
        } else {
            Sample::OTHER_RICOCHET
        };
        self.play(sample, shot);
    }

    /// A projectile's answer to a hit, with the projectile first in `hit`. One with no
    /// routine of its own does its damage, ends and bounces.
    pub(super) fn shot_hit(&mut self, hit: Hit, tables: &Tables<'_>) {
        let Hit { a: p, b: o, .. } = hit;
        let Kind::Shot(shot) = self.sim.objects[p].kind else {
            return;
        };
        let struck = Struck {
            hit,
            shot,
            record: *tables.projectiles.get(shot.number),
        };
        if let crate::shot::numbered!() = shot.projectile() {
            self.warn_of_numbered_shot(p, shot, "hit");
        }
        match shot.projectile() {
            Projectile::StalagBlaster | Projectile::StoneAgeCatapult => self.hit_lifts(&struck, tables),
            Projectile::StoneAgeFlamethrower
            | Projectile::MedievalFlamethrower
            | Projectile::ModernFlamethrower
            | Projectile::FutureFlamethrower => self.hit_sets_alight(&struck, tables),
            Projectile::RockCannon => {
                self.finish(&struck, ENDS_AND_BOUNCES, tables);
                self.leave_shot(p);
                self.play(Sample::ROCK_CRASH, p);
            }
            Projectile::IceBlaster => self.hit_freezes(&struck, tables),
            Projectile::Projectile10 => self.hit_counts_down(&struck, tables),
            Projectile::FlechetteGun => self.hit_sparks_back(&struck, tables),
            Projectile::Projectile19 => {
                if self.is_tank(o) {
                    self.add_wait(o, HELD_UP);
                }
            }
            Projectile::LightningRod | Projectile::ElectroBeam => self.hit_zaps(&struck, tables),
            Projectile::MachineGun | Projectile::HeavyMachineGun | Projectile::TwinAutocannon => {
                self.ricochet(p);
                self.finish(&struck, ENDS, tables);
            }
            Projectile::Ripper => self.hit_passes_through(&struck, tables),
            Projectile::PlasmaCannon => {
                self.play(Sample::PLASMA_HIT_SILENT, p);
                self.finish(&struck, ENDS, tables);
            }
            Projectile::RubberDartGun => self.stick(hit, tables),
            Projectile::Mine => self.destroy(p),
            Projectile::HiddenMine | Projectile::Bomb => self.shot_on_magnet(hit, tables),
            Projectile::PinballGun => {
                self.play(Sample::PINBALL_HIT, p);
                self.finish(&struck, BOUNCES, tables);
            }
            Projectile::PersuaderBeam => self.hit_sneezes(&struck, tables),
            Projectile::HunterKillerShot => {
                self.play(Sample::HUNTER_KILLER_SHOT_HIT, p);
                self.finish(&struck, ENDS_AND_BOUNCES, tables);
            }
            Projectile::Roton => self.hit_spins(&struck, tables),
            Projectile::VortexCannon if self.is_tank(o) => self.hit_flattens(&struck),
            Projectile::TurretMainShot | Projectile::TurretSideShot => self.finish(&struck, ENDS, tables),
            _ => self.finish(&struck, ENDS_AND_BOUNCES, tables),
        }
    }

    /// The hit of the Stalag Blaster's shot and the stone age Catapult's: the part that was
    /// hit gains the shot's upward speed, the shot does its damage, ends and bounces, and
    /// [`Sample::ROCK_CRASH`] plays.
    fn hit_lifts(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let (p, part_o) = (struck.hit.a, struck.hit.part_b);
        let gain = self.sim.objects[p].velocity[1];
        let lifted = &mut self.sim.objects[part_o].velocity[1];
        *lifted = Fixed(lifted.0.wrapping_add(gain.0));
        self.finish(struck, ENDS_AND_BOUNCES, tables);
        self.play(Sample::ROCK_CRASH, p);
    }

    /// The hit of a flamethrower's flame. On a part that burns or cannot burn it does its
    /// damage and ends. Any other part is set burning, 4 hits 20 steps apart of an amount
    /// from the record's fire damage and the shot's multiplier, and the flame is
    /// destroyed. Either way a puff of smoke rises from where it is.
    fn hit_sets_alight(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let (p, part_o) = (struck.hit.a, struck.hit.part_b);
        if self.sim.objects[part_o]
            .flags
            .intersects(Flags::BURNING | Flags::FIREPROOF)
        {
            self.finish(struck, ENDS, tables);
        } else {
            let fire = i32::from(struck.record.damage[HitSlot::Fire.index()]);
            let amount = float_term(fire.wrapping_mul(Fixed::ONE.0), struck.shot.multiplier) >> 18;
            let amount = u8::try_from(amount & 255).unwrap_or_default();
            self.destroy(p);
            self.set_burning(part_o, (FIRE_HITS, FIRE_WAIT, amount));
        }
        if let Some(smoke) = self.make_smoke(Smoke::Slow) {
            let at = self.sim.objects[p].world.translation();
            self.send_effect(smoke, at, [0, SMOKE_RISE, 0]);
        }
    }

    /// The hit of the Ice Blaster's shot: [`Sample::ICE_BLASTER_HIT`], then the shot does
    /// its damage, ends and bounces. What it hit then flashes for 60 steps: the object
    /// when the part hit is no part of a tank, and the part when its object is no tank. A
    /// tank hit on one of its parts is stunned for the 60 steps.
    fn hit_freezes(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let Hit {
            a: p,
            b: o,
            part_b: part_o,
            ..
        } = struck.hit;
        self.play(Sample::ICE_BLASTER_HIT, p);
        self.finish(struck, ENDS_AND_BOUNCES, tables);
        if !self.is_tank_part(part_o) {
            self.flash(o, STUNNED);
        } else if self.is_tank(o) {
            self.stun(o, STUNNED);
        } else {
            self.flash(part_o, STUNNED);
        }
    }

    /// The hit of [`Projectile::Projectile10`]. With no hits left it is destroyed and does
    /// no damage. Otherwise it uses one up, the last one starting its [`LAST_STEPS`], and
    /// it does its damage and ends.
    fn hit_counts_down(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let p = struck.hit.a;
        if struck.shot.hits_left() == 0 {
            self.destroy(p);
            return;
        }
        self.change_shot(p, |shot| {
            shot.extra -= 1;
            if shot.extra == 0 {
                shot.timed = true;
                shot.steps_left = LAST_STEPS;
            }
        });
        self.finish(struck, ENDS, tables);
    }

    /// The hit of the Flechette Gun's shot: it does its damage and ends,
    /// throws a spark of 5 to 11 steps back along half its velocity, and plays one of the
    /// two samples of [`World::ricochet`].
    fn hit_sparks_back(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let p = struck.hit.a;
        self.finish(struck, ENDS, tables);
        let life = u8::try_from(self.sim.random.draw() % 7 + 5).unwrap_or(5);
        let velocity = self.sim.objects[p]
            .velocity
            .map(|part| part.0.wrapping_neg() >> 1);
        self.hit_spark(
            (0, life),
            p,
            |_| velocity,
            EffectFlags::UNUSED_0 | EffectFlags::GROUND_TEST,
        );
        self.ricochet(p);
    }

    /// The hit of the Lightning Rod's shot and the Electro Beam's: explosion 10 where the
    /// shot is, drawn [`GLOW_LIT`], and [`Sample::ZAP`]. The Lightning Rod's then adds 60
    /// steps to the wait of a tank hit on one of its parts. The shot does its damage and
    /// ends.
    fn hit_zaps(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let Hit {
            a: p,
            b: o,
            part_b: part_o,
            ..
        } = struck.hit;
        if let Some(flash) = self.make_explosion(Explosion(10)) {
            let at = self.sim.objects[p].world.translation();
            self.send_effect(flash, at, [0; 3]);
            self.change_effect(flash, |effect| effect.drawing = GLOW_LIT);
        }
        self.play(Sample::ZAP, p);
        if struck.shot.projectile() == Projectile::LightningRod
            && self.is_tank_part(part_o)
            && self.is_tank(o)
        {
            self.add_wait(o, STUNNED);
        }
        self.finish(struck, ENDS, tables);
    }

    /// The hit of the Ripper's shot: [`Sample::RIPPER_HIT`], then it moves on by its
    /// velocity and does its damage. It ends on a part-o-matic and goes on through anything
    /// else.
    fn hit_passes_through(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let (p, o) = (struck.hit.a, struck.hit.b);
        self.play(Sample::RIPPER_HIT, p);
        self.move_on(p, tables);
        let machine = matches!(self.sim.objects[o].kind, Kind::Machine(_));
        self.finish(struck, if machine { ENDS } else { GOES_ON }, tables);
    }

    /// The hit of the Persuader Beam's shot: a sheep is sneezed on, and a
    /// part of a tank adds 80 steps to the wait of the object that was hit. The shot does
    /// its damage and ends.
    fn hit_sneezes(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let (o, part_o) = (struck.hit.b, struck.hit.part_b);
        match self.sim.objects[part_o].kind {
            Kind::Sheep(_) => self.sneeze_on(part_o),
            Kind::Part(_) if self.tank_of(part_o).is_some() => self.add_wait(o, SNEEZED_AT),
            _ => {}
        }
        self.finish(struck, ENDS, tables);
    }

    /// The hit of the Roton's shot: five sparks of 4 to 11 steps that fade,
    /// each with a random velocity less the shot's own, and a tank's heading loses 250. A
    /// shot with no strength left does its damage, ends and bounces. Any other does its
    /// damage, bounces and loses 1 of its strength.
    fn hit_spins(&mut self, struck: &Struck, tables: &Tables<'_>) {
        let (p, o) = (struck.hit.a, struck.hit.b);
        for _ in 0..SPARKS {
            let life = u8::try_from((self.sim.random.draw() & 7) + 4).unwrap_or(4);
            let moving = self.sim.objects[p].velocity.map(|part| part.0);
            let velocity = |world: &mut Self| {
                moving.map(|part| (i32::from(world.sim.random.draw() & 16_383) - 8_192).wrapping_sub(part))
            };
            let flags = EffectFlags::GROUND_TEST | EffectFlags::ENDS_ON_LANDING;
            self.hit_spark((-1, life), p, velocity, flags);
        }
        if self.is_tank(o) {
            let mut turn = self.sim.objects[o].pose.turn;
            turn.y = turn.y.wrapping_sub(SPUN);
            self.turn(o, turn, tables.trig);
        }
        if self.sim.objects[p].strength == 0 {
            self.finish(struck, ENDS_AND_BOUNCES, tables);
        } else {
            self.finish(struck, BOUNCES, tables);
            self.sim.objects[p].strength -= 1;
        }
    }

    /// The hit of the Vortex Cannon's shot on a tank: the tank is flattened and up to 12
    /// heat hazes rise at random places about its centre, then the shot is destroyed and
    /// [`Sample::FLATTENED`] plays. The hit itself does no damage.
    fn hit_flattens(&mut self, struck: &Struck) {
        let (p, o) = (struck.hit.a, struck.hit.b);
        self.flatten(o);
        let centre = self.sim.objects[o].world.translation();
        for _ in 0..FLATTENED_HAZES {
            if let Some(haze) = self.make_haze() {
                let at = centre.map(|part| {
                    let off = self.sim.random.either_way() * 16;
                    part.wrapping_add(off)
                });
                self.send_effect(haze, at, [0; 3]);
            }
        }
        self.destroy(p);
        self.play(Sample::FLATTENED, p);
    }

    /// The end most hits share: the damage to the part that was hit, the end
    /// of the projectile, and the bounce.
    fn finish(&mut self, struck: &Struck, ending: Ending, tables: &Tables<'_>) {
        self.damage(struck.shot, &struck.record, struck.hit.part_b, false, tables);
        if ending.ends {
            self.destroy(struck.hit.a);
        }
        if ending.bounces {
            self.bounce(struck.hit, tables.trig);
        }
    }

    /// Moves the projectile at `index` on by its velocity and places it there, as the hit
    /// of the Ripper's shot and the firing of some weapons do.
    pub(super) fn move_on(&mut self, index: usize, tables: &Tables<'_>) {
        let object = &self.sim.objects[index];
        let position = [0, 1, 2].map(|axis| {
            let moved = object.pose.position[axis].0.wrapping_add(object.velocity[axis].0);
            Fixed(moved)
        });
        let pose = Pose {
            position,
            ..object.pose
        };
        self.place(index, pose, tables.trig);
    }

    /// The Rubber Dart Gun's shot on what it meets: it bounces off a magnet, a gate and a
    /// wall. On anything else it plays [`Sample::STUCK`] and sticks.
    ///
    /// The shot is put out from the part's middle toward where it was, by half the part's
    /// reach plus the front of its own box, and becomes the part's child. It keeps the
    /// part's number and box, and its velocity, which no longer moves it.
    fn stick(&mut self, hit: Hit, tables: &Tables<'_>) {
        let (shot, part) = (hit.a, hit.part_b);
        if matches!(
            self.kind_of(part),
            ObjectClass::Magnet
                | ObjectClass::GateTower
                | ObjectClass::GateHolder
                | ObjectClass::GateFence
                | ObjectClass::Wall
        ) {
            self.bounce(Hit::of(shot, part), tables.trig);
            return;
        }
        let (Some(shot_number), Some(part_number)) = (ObjectNumber::new(shot), ObjectNumber::new(part))
        else {
            return;
        };
        self.play(Sample::STUCK, shot);
        let (stuck, onto) = (&self.sim.objects[shot], &self.sim.objects[part]);
        let from = onto.world.translation();
        let to = stuck.world.translation();
        let (out, _) = unit([0, 1, 2].map(|axis| to[axis].wrapping_sub(from[axis])));
        let reach =
            (Reaches::of(&onto.model_bounds).sphere.0 >> 1).wrapping_add(stuck.model_bounds.highest[2].0);
        let position = [0, 1, 2].map(|axis| Fixed(from[axis].wrapping_add(float_term(out[axis], reach))));
        let saved = onto.bounds;
        let pose = Pose {
            position,
            ..stuck.pose
        };
        self.place(shot, pose, tables.trig);
        self.change_shot(shot, |record| record.stuck = Some((part_number, saved)));
        let seen = self.seen(shot, Some(part), tables.trig);
        self.attach(shot_number, part_number);
        let pose = Pose {
            position: seen.translation().map(Fixed),
            turn: seen::angles_under(self.sim.objects[shot].pose.turn, &seen, tables.trig),
        };
        self.place(shot, pose, tables.trig);
        self.sim.objects[shot].copy = pose;
    }

    /// A Hidden Mine or a Bomb on what it meets: the magnet of a
    /// carrier catches the shot when it can and bounces it when it cannot. On anything else
    /// a shot that has hung from a carrier is destroyed and any other bounces.
    fn shot_on_magnet(&mut self, hit: Hit, tables: &Tables<'_>) {
        let magnet = self.sim.objects[hit.part_b].kind == Kind::Magnet;
        let crane = self
            .sim
            .cranes
            .iter()
            .position(|crane| crane.carrier.index() == hit.b);
        match crane.filter(|_| magnet) {
            Some(crane) => {
                if !self.catch(crane, hit.a, tables.trig) {
                    self.bounce(hit, tables.trig);
                }
            }
            None if matches!(self.sim.objects[hit.a].kind, Kind::Shot(shot) if shot.hung) => {
                self.destroy(hit.a);
            }
            None => self.bounce(hit, tables.trig),
        }
    }

    /// A sheep sneezed on: a white one becomes [`Sheep::INFECTED`], goes into
    /// [`SheepState::SneezedOn`] for [`Sheep::SNEEZE_STEPS`] and plays
    /// [`shared::SHEEP_SNEEZED_ON`].
    fn sneeze_on(&mut self, sheep: usize) {
        if matches!(self.sim.objects[sheep].kind, Kind::Sheep(record) if record.blackness == Sheep::WHITE) {
            self.animate(sheep, shared::SHEEP_SNEEZED_ON);
        }
        self.change_sheep(sheep, |record| {
            if record.blackness == Sheep::WHITE {
                record.blackness = Sheep::INFECTED;
                record.count = Sheep::SNEEZE_STEPS;
                record.state = SheepState::SneezedOn;
            }
        });
    }

    /// The damage of a projectile with the record `shot` to the object at `target`.
    ///
    /// A projectile with a blast radius does none unless `always` is set: its harm comes
    /// when it ends. Each of the record's seven values is multiplied by the shot's
    /// multiplier and handed over as one hit, which cheat mode's Stronks doubles for a shot
    /// of a tank of the player at the keyboard. When the hit takes the target's strength from
    /// above 0 to 0 or below, the kill counts for the tank whose part threw the shot: a
    /// part of another owner's tank counts toward its next rank, a part of a tank of its
    /// own owner counts against it, and a sheep raises its rank, or lowers it when the
    /// keyboard player owns the tank.
    pub(super) fn damage(
        &mut self,
        shot: Shot,
        record: &ProjectileRecord,
        target: usize,
        always: bool,
        tables: &Tables<'_>,
    ) {
        let before = self.sim.objects[target].strength;
        if always || record.blast_radius == Fixed::ZERO {
            let scaled = record.damage.map(|value| {
                let whole = float_term(i32::from(value).wrapping_mul(Fixed::ONE.0), shot.multiplier);
                i16::try_from(whole / Fixed::ONE.0).unwrap_or(i16::MAX)
            });
            self.sim.keyboard_shot = self.stronks_shot(shot.thrower);
            self.hurt(target, Harm(scaled), tables.trig);
            self.sim.keyboard_shot = false;
        }
        if before <= 0 || self.sim.objects[target].strength > 0 {
            return;
        }
        let Some(thrower) = shot.thrower.map(ObjectNumber::index) else {
            return;
        };
        let Some(killer) = self.tank_of(thrower).filter(|_| !self.sim.objects[thrower].gone) else {
            return;
        };
        let owner = self.sim.objects[killer].owner;
        match self.sim.objects[target].kind {
            Kind::Part(_) => {
                let Some(victim) = self.tank_of(target) else {
                    return;
                };
                let theirs = self.sim.objects[victim].owner;
                let has_owner = |of: Option<Player>| of.is_some_and(|of| of != NO_OWNER);
                if has_owner(owner) && has_owner(theirs) {
                    let own_side = owner == theirs;
                    let changed = self.driver_at(killer).is_some_and(|driver| {
                        if own_side {
                            driver.rank.debit()
                        } else {
                            driver.rank.credit()
                        }
                    });
                    if changed {
                        self.rank_changed(killer, !own_side);
                    }
                }
            }
            Kind::Sheep(_) => {
                let up = owner != Some(CAMPAIGN_PLAYER);
                let changed = self.driver_at(killer).is_some_and(|driver| {
                    if up {
                        driver.rank.raise()
                    } else {
                        driver.rank.lower()
                    }
                });
                if changed {
                    self.rank_changed(killer, up);
                }
            }
            _ => {}
        }
    }
}
