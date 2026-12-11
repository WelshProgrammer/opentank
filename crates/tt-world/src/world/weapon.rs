//! A weapon's step: its aim, its turn, the start of a burst and the envelope that fires it,
//! with the targets a tank gives its weapons.

use tt_formats::Fixed;
use tt_formats::objects::{
    FireEnvelope, PartKind, Projectile, Weapon, WeaponFlags, WeaponNumber, WeaponRecord,
};
use tt_formats::trig::TrigTable;
use tt_maths::{NO_ANGLE, angle_between, arcsine_heading, float_ratio, float_term, root, whole_degrees};

use super::effects::HAZE_RISE;
use super::{NO_OWNER, Tables, World};
use crate::animation::AnimationNumber;
use crate::drive::DriveFlags;
use crate::effect::picture;
use crate::material::MaterialNumber;
use crate::object::{Flags, Kind, ObjectNumber};
use crate::shade::ShadeTable;
use crate::sound::{Bank, Sample};
use crate::weapon::{self, Target, WeaponBits};

/// The stone age Flamethrower's draw makes an effect when its remainder by 5 is above 3.
const FLAME_ODDS: u16 = 5;

impl World {
    /// Where `target` is: a place as it stands, an object that exists and was
    /// not freed when the last step ended at its world position, and a terrain sprite
    /// that is in use where its picture stands.
    pub(super) fn target_place(&self, target: Target) -> Option<[i32; 3]> {
        match target {
            Target::Place(place) => Some(place.map(|part| part.0)),
            Target::Object(number) => self.live(number).map(|object| object.world.translation()),
            Target::Sprite(number) => {
                let sprite = self.sim.sprites.get(usize::from(number))?;
                sprite.in_use().then(|| sprite.position().map(|part| part.0))
            }
        }
    }

    /// The tank a weapon at `index` acts for: its parent when that is a live tank with an
    /// owner that neither waits nor flashes.
    fn firing_tank(&self, index: usize) -> Option<usize> {
        let tank = self.sim.objects[index].parent?;
        let object = self.sim.objects.get(tank.index()).filter(|object| !object.gone)?;
        let owned = object.owner.is_some_and(|owner| owner != NO_OWNER);
        let waits = self.driver(tank)?.flags.contains(DriveFlags::WAITING);
        let acts = object.kind == Kind::Tank && owned && !waits && !object.flags.contains(Flags::FLASHING);
        acts.then_some(tank.index())
    }

    /// The step of the weapon `number` at `index`.
    ///
    /// On a tank that acts the weapon aims, finds the turn to its aim, then turns, starts a
    /// burst when it is ready and plays the envelope of a burst. Whatever it is on, the
    /// stone age Flamethrower and the Lightning Rod then run their own routines, the only
    /// two weapons with one on every step.
    pub(super) fn step_weapon(&mut self, index: usize, number: WeaponNumber, tables: &Tables<'_>) {
        let record = *tables.weapons.get(number);
        if let Some(tank) = self.firing_tank(index) {
            self.aim(index, tank, &record, tables.trig);
            let tank_y = self.sim.objects[tank].pose.turn.y;
            let object = &mut self.sim.objects[index];
            let state = &mut object.weapon;
            if state.bits.contains(WeaponBits::AIM_SET) {
                state.turn = weapon::turn_to(state.aim, object.pose.turn.y, tank_y);
                state.bits.set(WeaponBits::TURNING, state.turn != 0);
            }
            if state.bits.contains(WeaponBits::TURNING) {
                self.turn_weapon(index, &record, tables.trig);
            }
            if self.sim.objects[index]
                .weapon
                .bits
                .contains(WeaponBits::READY_TO_FIRE)
            {
                self.start_burst(index, &record, tables.envelopes.get(number));
            }
            if self.sim.objects[index].weapon.bits.contains(WeaponBits::FIRING) {
                self.play_envelope(index, number, tables);
            }
        }
        match Weapon::try_from(number) {
            Ok(Weapon::StoneAgeFlamethrower) => self.smoulder(index, tables),
            Ok(Weapon::LightningRod) => self.spark(index),
            Ok(_) => {}
            Err(_) => tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                called "weapon",
                number.get(),
                key = index,
                stage = "stepped",
                part = index,
                tank = ?self.tank_of(index),
                type_number = ?self.sim.objects[index].type_number,
                side = ?self.sim.objects[index].side
            ),
        }
    }

    /// The aim of a weapon. One with a target aims at it. One with none swings back to
    /// face the front of its tank, unless its record has [`WeaponFlags::HOLDS_AIM`] or its
    /// own y angle is 0, when its aim is put out. A new target that waits is then taken.
    fn aim(&mut self, index: usize, tank: usize, record: &WeaponRecord, trig: &TrigTable) {
        if self.sim.objects[index]
            .weapon
            .bits
            .contains(WeaponBits::HAS_TARGET)
        {
            self.aim_at_target(index, tank, record, trig);
        } else {
            let tank_y = self.sim.objects[tank].pose.turn.y;
            let object = &mut self.sim.objects[index];
            let swings = !record.flags.contains(WeaponFlags::HOLDS_AIM) && object.pose.turn.y != 0;
            object.weapon.bits.set(WeaponBits::AIM_SET, swings);
            object.weapon.aim = if swings { tank_y.cast_unsigned() } else { 0 };
        }
        let state = &mut self.sim.objects[index].weapon;
        if state.bits.contains(WeaponBits::NEW_TARGET) {
            state.bits.remove(WeaponBits::NEW_TARGET);
            state.bits.insert(WeaponBits::HAS_TARGET);
            state.target = state.new_target;
        }
    }

    /// Aiming at a target.
    ///
    /// A target that cannot be found is dropped. Otherwise the distance
    /// along the ground must lie within the record's two ranges, and when it
    /// is not 0 the heading to the target becomes the aim. With no burst playing, a
    /// target within the record's arc of where the weapon points, in whole degrees, and
    /// not too steep a climb makes the weapon ready to fire.
    fn aim_at_target(&mut self, index: usize, tank: usize, record: &WeaponRecord, trig: &TrigTable) {
        let Some(place) = self.target_place(self.sim.objects[index].weapon.target) else {
            self.drop_target(index);
            return;
        };
        let object = &self.sim.objects[index];
        let own = object.world.translation();
        let (across, along) = (own[0].wrapping_sub(place[0]), own[2].wrapping_sub(place[2]));
        let square = i64::from(float_term(across, across)) + i64::from(float_term(along, along));
        let distance = root(square);
        if distance < record.shortest_range.0 || distance > record.longest_range.0 || distance == 0 {
            return;
        }
        let heading = arcsine_heading(along.wrapping_neg(), across.wrapping_neg(), distance, trig);
        let turn = weapon::turn_to(heading, object.pose.turn.y, self.sim.objects[tank].pose.turn.y);
        let within = weapon::degrees(turn).abs() <= whole_degrees(record.aiming_arc);
        let ready = !object.weapon.bits.contains(WeaponBits::FIRING)
            && within
            && self.can_climb_to(place, index, record, trig);
        let state = &mut self.sim.objects[index].weapon;
        state.aim = heading;
        state.bits.insert(WeaponBits::AIM_SET);
        if ready {
            state.bits.insert(WeaponBits::READY_TO_FIRE);
        }
    }

    /// The climb to a target: a place at or below the weapon passes. For one above it, the
    /// angle between the line to the place and the same line with the second row's third
    /// value of the weapon's world matrix for its y must be found and be at most the
    /// record's steepest climb.
    fn can_climb_to(&self, place: [i32; 3], index: usize, record: &WeaponRecord, trig: &TrigTable) -> bool {
        let world = &self.sim.objects[index].world;
        let own = world.translation();
        if place[1] <= own[1] {
            return true;
        }
        let line = [0, 1, 2].map(|axis| place[axis].wrapping_sub(own[axis]));
        let [_, [_, _, flat, _], _] = *world.rows();
        let angle = angle_between(line, [line[0], flat, line[2]], trig);
        angle != NO_ANGLE && angle <= record.steepest_climb
    }

    /// Drops a weapon's target: it loses [`WeaponBits::HAS_TARGET`], its animation stops
    /// and it takes the model of its type again.
    pub(super) fn drop_target(&mut self, index: usize) {
        let object = &mut self.sim.objects[index];
        object.weapon.bits.remove(WeaponBits::HAS_TARGET);
        object.animation.stop();
        object.model = object.type_number;
    }

    /// One step of a weapon's turn, which always clears [`WeaponBits::TURNING`].
    fn turn_weapon(&mut self, index: usize, record: &WeaponRecord, trig: &TrigTable) {
        let object = &mut self.sim.objects[index];
        object.weapon.bits.remove(WeaponBits::TURNING);
        let by = weapon::turned_by(object.weapon.turn, record.turning_rate, object.marks.factor);
        if by != 0 {
            let mut turn = object.pose.turn;
            turn.y = turn.y.wrapping_add(by.cast_signed());
            self.turn(index, turn, trig);
        }
    }

    /// Starts a burst, unless one is playing: the weapon is [`WeaponBits::FIRING`] and no
    /// longer ready, its envelope goes back to the first step with that step's length to
    /// run, and its barrel count goes back to 0. A record with
    /// [`WeaponFlags::FIRST_MATERIAL`] starts its burst material animation, and one with
    /// [`WeaponFlags::FIRST_ANIMATION`] its burst animation.
    fn start_burst(&mut self, index: usize, record: &WeaponRecord, envelope: &FireEnvelope) {
        if self.sim.objects[index].weapon.bits.contains(WeaponBits::FIRING) {
            return;
        }
        if record.flags.contains(WeaponFlags::FIRST_MATERIAL) {
            self.start_material(index, MaterialNumber::from(record.materials[WeaponRecord::BURST]));
        }
        if record.flags.contains(WeaponFlags::FIRST_ANIMATION) {
            self.animate(
                index,
                AnimationNumber::from(record.animations[WeaponRecord::BURST]),
            );
        }
        let state = &mut self.sim.objects[index].weapon;
        state.bits.insert(WeaponBits::FIRING);
        state.bits.remove(WeaponBits::READY_TO_FIRE);
        state.step = 0;
        state.barrel = 0;
        state.time_left = envelope.steps.first().map_or(0, |step| step.length);
    }

    /// Plays the envelope of a burst.
    ///
    /// A [`WeaponFlags::SOUND_PER_BURST`] weapon sounds once, as the burst starts. The
    /// clock gains the part's speed, and for each whole 65,536 of it one tick runs. A
    /// weapon that has lost its target skips to the envelope's last step. With no time left
    /// the envelope moves on a step, and after the last the burst is over. Otherwise the
    /// time left drops by 1, and in a firing step on a tank that acts the weapon starts its
    /// shot material animation ([`WeaponFlags::SECOND_MATERIAL`]) and shot animation
    /// ([`WeaponFlags::SECOND_ANIMATION`]), sounds unless it sounds once a burst, and
    /// fires. An envelope with no steps ends the burst at once, where the original reads
    /// the step before its first.
    fn play_envelope(&mut self, index: usize, number: WeaponNumber, tables: &Tables<'_>) {
        let record = tables.weapons.get(number);
        let steps = &tables.envelopes.get(number).steps;
        let Some(last) = steps.len().checked_sub(1) else {
            self.sim.objects[index].weapon.bits.remove(WeaponBits::FIRING);
            return;
        };
        let once = record.flags.contains(WeaponFlags::SOUND_PER_BURST);
        let object = &mut self.sim.objects[index];
        let speed = object.marks.factor.0;
        let state = &mut object.weapon;
        let starting = state.step == 0 && state.time_left == steps[0].length;
        state.clock = state.clock.wrapping_add(speed);
        if once && starting {
            self.sound_weapon(index, record);
        }
        while self.sim.objects[index].weapon.clock >= Fixed::ONE.0 {
            let state = &mut self.sim.objects[index].weapon;
            state.clock -= Fixed::ONE.0;
            let at = usize::from(state.step).min(last);
            if !state.bits.contains(WeaponBits::HAS_TARGET) {
                if steps[last].firing {
                    state.time_left = 0;
                } else if steps[at].firing {
                    state.time_left = steps[last].length;
                }
                state.step = u8::try_from(last).unwrap_or(u8::MAX);
            }
            let at = usize::from(state.step).min(last);
            if state.time_left == 0 {
                if at < last {
                    state.step += 1;
                    state.time_left = steps[at + 1].length;
                } else {
                    state.step = 0;
                    state.bits.remove(WeaponBits::FIRING);
                }
                continue;
            }
            state.time_left -= 1;
            let Some(tank) = self.firing_tank(index).filter(|_| steps[at].firing) else {
                continue;
            };
            if record.flags.contains(WeaponFlags::SECOND_MATERIAL) {
                self.start_material(index, MaterialNumber::from(record.materials[WeaponRecord::SHOT]));
            }
            if record.flags.contains(WeaponFlags::SECOND_ANIMATION) {
                self.animate(
                    index,
                    AnimationNumber::from(record.animations[WeaponRecord::SHOT]),
                );
            }
            if !once {
                self.sound_weapon(index, record);
            }
            self.fire(tank, index, number, tables);
        }
    }

    /// The weapon's sound at its world position, for a record that has one.
    fn sound_weapon(&mut self, index: usize, record: &WeaponRecord) {
        if let Some((bank, number)) = record.sound() {
            self.play(Sample::new(Bank(bank), number), index);
        }
    }

    /// The stone age Flamethrower's own step, on a tank or off one: one random number,
    /// which makes a heat haze over the top of the weapon's box, rising a tenth of a map
    /// point a step, when its remainder by 5 is above 3.
    ///
    /// Then, once the flame thrower cheat has been made in the level, a weapon that has a
    /// parent and is upside down, the y of its world matrix's y axis below 0, makes the
    /// Lava Thrower's shot. The shot stands at a random place across the weapon's box in x
    /// and z, x drawn first, and as far below the bottom of the weapon's box as its own
    /// highest y and a tenth of a map point more, with the weapon's velocity.
    /// The weapon's strength then drops by 1, and at 0 it is [`Flags::DESTROYED`] instead.
    fn smoulder(&mut self, index: usize, tables: &Tables<'_>) {
        if self.sim.random.draw() % FLAME_ODDS > 3
            && let Some(haze) = self.make_haze()
        {
            let weapon = &self.sim.objects[index];
            let [x, y, z] = weapon.world.translation();
            let over = y.wrapping_add(weapon.bounds.highest[1].0);
            self.send_effect(haze, [x, over, z], [0, HAZE_RISE, 0]);
        }
        let weapon = &self.sim.objects[index];
        let upside_down = weapon.world.rows()[1][1] < 0;
        if !self.sim.cheats.flames() || !upside_down || weapon.parent.is_none() {
            return;
        }
        let Some(dropped) = self.make_shot(index, Projectile::LavaThrower.number(), tables) else {
            return;
        };
        let mut across = |reach: i32, at: i32| {
            let off = u32::from(self.sim.random.draw())
                .checked_rem(reach.wrapping_mul(2).cast_unsigned())
                .unwrap_or(0);
            off.cast_signed().wrapping_add(at).wrapping_sub(reach)
        };
        let weapon = &self.sim.objects[index];
        let ([wx, wy, wz], bounds, velocity) = (weapon.world.translation(), weapon.bounds, weapon.velocity);
        let x = across(bounds.highest[0].0, wx);
        let z = across(bounds.highest[2].0, wz);
        let shot = &mut self.sim.objects[dropped];
        let y = wy
            .wrapping_sub(shot.bounds.highest[1].0)
            .wrapping_sub(HAZE_RISE)
            .wrapping_add(bounds.lowest[1].0);
        shot.pose.position = [x, y, z].map(Fixed);
        shot.velocity = velocity;
        let weapon = &mut self.sim.objects[index];
        if weapon.strength == 0 {
            weapon.flags.insert(Flags::DESTROYED);
        } else {
            weapon.strength -= 1;
        }
    }

    /// The Lightning Rod's own step, while a burst plays: a spark of 6 to 11 steps that
    /// starts around and above the rod and flies back to it. Five random numbers place it
    /// in the rod's own frame, up to two map points to either side and half a point to a
    /// point and a half past the front of the rod's box, and its velocity brings it back in
    /// the steps it lasts. A last random number gives it the blue shade when odd. The
    /// position takes the first value of the rod's matrix for its sideways part on all
    /// three axes, as the original does.
    fn spark(&mut self, index: usize) {
        if !self.sim.objects[index].weapon.bits.contains(WeaponBits::FIRING) {
            return;
        }
        let life = u8::try_from(self.sim.random.draw() % 6 + 6).unwrap_or(6);
        let Some(spark) = self.make_fading(-1, life) else {
            return;
        };
        let pair = |world: &mut Self| {
            let (first, second) = (world.sim.random.draw(), world.sim.random.draw());
            2 * (i32::from(first) - i32::from(second))
        };
        let (a, b) = (pair(self), pair(self));
        let rod = &self.sim.objects[index];
        let front = rod.model_bounds.highest[2].0;
        let rows = rod.world.rows();
        let h = i32::from(self.sim.random.draw()) + 32_768 + front;
        let steps = i32::from(life) * Fixed::ONE.0;
        let per_step = |length: i32| float_ratio(length, steps);
        let (va, vb, vh) = (per_step(a), per_step(b), per_step(h - front));
        let sideways = rows[0][0];
        let position = rows.map(|[_, up, forward, at]| {
            float_term(up, b)
                .wrapping_add(float_term(forward, h))
                .wrapping_add(float_term(sideways, a))
                .wrapping_add(at)
        });
        let velocity = rows.map(|[across, up, forward, _]| {
            float_term(up, -vb)
                .wrapping_add(float_term(forward, -vh))
                .wrapping_add(float_term(across, -va))
        });
        let shaded = self.sim.random.draw() % 2 == 1;
        self.send_effect(spark, position, velocity);
        self.change_effect(spark, |effect| {
            effect.show_picture(picture::SPARK);
            effect.no_shadow = true;
            effect.shade_row = ShadeTable::blue_if(shaded).number();
        });
    }

    /// Gives the weapons of the tank at `tank` the object at `target` to aim at.
    ///
    /// A target that is a tank becomes the part of it that is shot at, or
    /// none. Each weapon after the tank's first part with no target takes the object as a
    /// new target, which its next step makes its target; with no object it drops what it
    /// has. A weapon that has a target keeps it, but for `keep` false with no object, when
    /// it drops it. The case of a turret holder, which stands for another object, is not
    /// made.
    pub(super) fn aim_weapons(&mut self, tank: usize, target: Option<usize>, keep: bool) {
        let target = target.and_then(|target| match self.sim.objects[target].kind {
            Kind::Tank => self.part_to_shoot(target),
            _ => Some(target),
        });
        let target = target.and_then(ObjectNumber::new);
        let parts: Vec<ObjectNumber> = self.sim.objects[tank].parts().iter().skip(1).copied().collect();
        for part in parts {
            let object = &mut self.sim.objects[part.index()];
            if !matches!(object.kind, Kind::Part(part) if part.kind() == PartKind::Weapon) {
                continue;
            }
            let state = &mut object.weapon;
            match (state.bits.contains(WeaponBits::HAS_TARGET), target) {
                (false, Some(target)) => {
                    state.bits.insert(WeaponBits::NEW_TARGET);
                    state.new_target = Target::Object(target);
                }
                (false, None) => self.drop_target(part.index()),
                (true, None) if !keep => self.drop_target(part.index()),
                (true, _) => {}
            }
        }
    }
}
