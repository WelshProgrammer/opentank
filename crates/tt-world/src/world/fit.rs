//! Putting a part on a tank, with what each kind of part does as it goes on
//! and what every call ends with.

use std::array;

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::objects::{Part, TypeNumber, WheelFlags};
use tt_formats::player::Player;
use tt_maths::{Turn, float_ratio, float_term};

use super::{Tables, World};
use crate::animation;
use crate::create::{MAX_TANK_PARTS, radar_colour};
use crate::object::{Flags, Kind, ObjectNumber, PartBits, PartMarks, Pose, Shadow};

/// What a part's y velocity gains as it goes on a tank.
const LIFT: i32 = 32_768;

/// One axis of the velocity of a tank that takes on a part: the mean of the two weighted
/// by their masses. Each product is worked out as a float and rounded ([`float_term`]);
/// their sum over the sum of the masses, both whole numbers taken exactly, is worked out
/// in double precision, times 65,536, and rounded once ([`float_ratio`]). Masses that sum to
/// 0 give −2,147,483,648.
pub(super) fn mean_velocity((part_mass, part): (i32, i32), (tank_mass, tank): (i32, i32)) -> i32 {
    let sum = float_term(part_mass, part).wrapping_add(float_term(tank_mass, tank));
    let masses = part_mass.wrapping_add(tank_mass);
    float_ratio(sum, masses)
}

impl World {
    /// Puts the part at `part` on the tank at `tank`, and says whether it
    /// went on.
    ///
    /// The part is refused when the tank has 10 parts or the part has
    /// [`PartBits::STEER_WAIT`]. Either way the tank is then looked at for a cheat, counts as
    /// unchanged since the step began, has its shadow cast by its first part alone, and the
    /// part's count before it runs out starts again at 600.
    pub(crate) fn put_on(&mut self, tank: usize, part: usize, tables: &Tables<'_>) -> bool {
        let (Some(onto), Some(number)) = (ObjectNumber::new(tank), ObjectNumber::new(part)) else {
            return false;
        };
        let added = self.sim.objects[tank].parts().len() < MAX_TANK_PARTS
            && !self.sim.objects[part].marks.bits.contains(PartBits::STEER_WAIT);
        if added {
            self.fit_part(onto, number, tables);
        }
        self.look_for_cheat(tank);
        let object = &mut self.sim.objects[tank];
        object.copy = object.pose;
        self.share_shadow(tank);
        self.sim.objects[part].marks.steps_left = PartMarks::RUNS_OUT_IN;
        added
    }

    /// The first part of the tank at `tank` casts the tank's shadow and the others none.
    pub(super) fn share_shadow(&mut self, tank: usize) {
        for (place, listed) in self.sim.objects[tank].parts().to_vec().into_iter().enumerate() {
            self.sim.objects[listed.index()].shadow = if place == 0 { Shadow::Cast } else { Shadow::Taken };
        }
    }

    /// The part going on, the case of [`World::put_on`] where it is added.
    ///
    /// The first part gives the tank its position and turn. Each part sits squared up on top
    /// of the one below, and the tank takes the mass-weighted mean of the two velocities
    /// ([`mean_velocity`]) and the part's mass. Wheels start their animation, held on its
    /// first frame until the tank moves, and may keep the tank aloft ([`World::wheels_hover`]).
    /// A weapon takes the tank's rank back to 0. A radar dish may float the tank
    /// ([`World::radar_floats`]), makes its player the owner and sets the dish's speed. Every
    /// part but wheels loses its shadow.
    ///
    /// The tank then takes the part's side and era (unless the part has no era), the part
    /// is put on the ground unless it [`Flags::STAYS_ALOFT`], and the part gains half a map
    /// point a step of y velocity.
    fn fit_part(&mut self, onto: ObjectNumber, number: ObjectNumber, tables: &Tables<'_>) {
        let (tank, part) = (onto.index(), number.index());
        let listed = self.sim.objects[tank].parts();
        let added = &self.sim.objects[part];
        let height = listed.last().map_or(Fixed::ZERO, |below| {
            let below = &self.sim.objects[below.index()];
            let top = below.pose.position[1]
                .0
                .wrapping_add(below.model_bounds.highest[1].0);
            Fixed(top.wrapping_sub(added.model_bounds.lowest[1].0))
        });
        let first = listed.is_empty().then_some(added.pose);
        let within = Pose {
            position: [Fixed::ZERO, height, Fixed::ZERO],
            turn: Turn {
                x: 0,
                y: 0,
                z: 0,
                ..added.pose.turn
            },
        };
        if let Some(pose) = first {
            self.sim.objects[tank].pose = pose;
        }
        self.attach(number, onto);
        self.place(part, within, tables.trig);
        let (added, holder) = (&self.sim.objects[part], &self.sim.objects[tank]);
        let (part_mass, tank_mass) = (added.weight.0, holder.weight.0);
        let velocity = array::from_fn(|axis| {
            let of_part = (part_mass, added.velocity[axis].0);
            Fixed(mean_velocity(of_part, (tank_mass, holder.velocity[axis].0)))
        });
        self.sim.objects[tank].velocity = velocity;
        let added = &mut self.sim.objects[part];
        added.velocity[0] = Fixed::ZERO;
        added.velocity[2] = Fixed::ZERO;
        self.rebuild(tank, None);
        let holder = &mut self.sim.objects[tank];
        holder.weight = Fixed(holder.weight.0.wrapping_add(part_mass));
        self.fit_by_kind(tank, number);
        let added = &mut self.sim.objects[part];
        let side = added.side;
        if !added.flags.contains(Flags::STAYS_ALOFT) {
            added.aloft = false;
        }
        self.sim.objects[tank].side = side;
        if let Kind::Part(kind) = self.sim.objects[part].kind {
            let era = EraSet::try_from(self.era_of(kind, tables)).ok();
            if let (Some(era), Some(driver)) = (era, self.driver_at(tank)) {
                driver.era = Some(era);
            }
        }
        let added = &mut self.sim.objects[part];
        added.velocity[1].0 = added.velocity[1].0.wrapping_add(LIFT);
    }

    /// What the part at `number` does to the tank at `tank` by its kind as it goes on.
    fn fit_by_kind(&mut self, tank: usize, number: ObjectNumber) {
        let part = number.index();
        let Kind::Part(kind) = self.sim.objects[part].kind else {
            return;
        };
        if !matches!(kind, Part::Wheels(_)) {
            self.sim.objects[part].shadow = Shadow::Taken;
        }
        match kind {
            Part::Wheels(wheels) => {
                let added = &mut self.sim.objects[part];
                added.animation.set_runs(0);
                if let Some(model) =
                    animation::wheels(wheels.get()).and_then(|number| added.animation.start(number))
                {
                    added.model = TypeNumber::new(model);
                }
                self.wheels_hover(tank, wheels.get());
            }
            Part::Weapon(_) => {
                if let Some(driver) = self.driver_at(tank).filter(|driver| driver.rank.rank != 0) {
                    driver.rank.set(0);
                }
            }
            Part::Radar(owner) => {
                self.radar_floats(tank);
                if let Some(onto) = ObjectNumber::new(tank) {
                    self.own(onto, Player::new(owner));
                }
                self.set_dish_speed(tank, number);
                self.sim.objects[part].colour = Some(radar_colour(Player::new(owner)));
            }
            Part::Engine(_) => {}
        }
    }

    /// The flags of the record of wheels numbered `number`, none while the world has no
    /// records ([`World::open_ground`]).
    fn wheel_flags(&self, number: u8) -> WheelFlags {
        self.sim
            .driving
            .wheels_record(number)
            .map_or(WheelFlags::empty(), |wheels| wheels.flags)
    }

    /// Makes the tank at `tank` [`Flags::STAYS_ALOFT`] as wheels numbered `number` go on,
    /// unless the wheels are [`WheelFlags::GROUNDED`].
    pub(super) fn wheels_hover(&mut self, tank: usize, number: u8) {
        if self.sim.driving.wheels_record(number).is_some()
            && !self.wheel_flags(number).contains(WheelFlags::GROUNDED)
        {
            self.sim.objects[tank].flags.insert(Flags::STAYS_ALOFT);
        }
    }

    /// Makes the tank at `tank` [`Flags::FLOATS`] as a radar dish goes on, when its first
    /// part is [`WheelFlags::AMPHIBIOUS`] wheels. Nothing else makes a tank float.
    pub(super) fn radar_floats(&mut self, tank: usize) {
        let first = self
            .wheels_of_tank(tank)
            .map(|wheels| self.sim.objects[wheels].kind);
        if let Some(Kind::Part(Part::Wheels(wheels))) = first
            && self.wheel_flags(wheels.get()).contains(WheelFlags::AMPHIBIOUS)
        {
            self.sim.objects[tank].flags.insert(Flags::FLOATS);
        }
    }
}
