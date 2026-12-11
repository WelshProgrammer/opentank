//! Tanks in play: the square table of the level, a move order to a place, the search and
//! the drive it sets off, and the movers that make a tank's velocity.

use tt_formats::Fixed;
use tt_formats::objects::{Engine, ExhaustPoint, Part, Wheel};
use tt_formats::trig::TrigTable;
use tt_maths::{Matrix, Turn, TurnOrder};

use super::attack::Acting;
use super::{HUMAN_PLAYER, NO_OWNER, Tables, World, ground};
use crate::drawing;
use crate::drive::Attack;
use crate::drive::mover::{
    self, Build, Footing, Mover, Moving, Throttle, engine_weight, limit, speed, turned,
};
use crate::drive::{
    DriveFlags, Driver, Ground, Held, Load, MoveTo, Ring, Route, Routes, Square, SquareBits, SquareTable,
    StepTable, TankNumber, Way, mask, search, shut, shut_between, wheel_class,
};
use crate::effect::{self, EffectFlags, Sort};
use crate::object::{Flags, Kind, ObjectNumber};
use crate::order::{Action, Order};

/// What an order's 16-bit values are multiplied by when an order stores a place.
const PLACE_SCALE: i32 = 256;

/// The x and y angles the model is turned by on the dish.
const WAIT_TILT: (i16, i16) = (56, 307);

/// What the level's tanks drive by: the square table, the squares held, the route records,
/// each tank's own record by the number of its route record, the place the next search for
/// a free record starts, and the tables of wheels, of engine powers and exhaust
/// points and of the load of each weapon. Every level starts with none in use and the place
/// at 0.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Driving {
    pub(super) squares: SquareTable,
    pub(super) held: Held,
    pub(super) routes: Routes,
    pub(super) tanks: Vec<(Option<ObjectNumber>, Driver)>,
    cursor: usize,
    wheels: Vec<Wheel>,
    pub(super) engine_powers: Vec<u8>,
    pub(super) exhausts: Vec<Vec<ExhaustPoint>>,
    pub(super) weapon_loads: Vec<u8>,
}

/// What a tank's parts come to for its speed and its mover.
#[derive(Debug, Clone, Copy)]
struct Fit {
    wheels: Wheel,
    first_part: ObjectNumber,
    engine_weight: i32,
    weapons: u8,
    power: u8,
    load: u8,
}

impl Driving {
    /// The record of wheels numbered `number`.
    pub(super) fn wheels_record(&self, number: u8) -> Option<&Wheel> {
        self.wheels.get(usize::from(number))
    }

    /// The record of an acting tank at `position` with what its drive works with.
    pub(super) fn ground<'a>(
        &'a mut self,
        tank: Acting<'a>,
        position: (i32, i32),
    ) -> Option<(&'a mut Driver, Ground<'a>)> {
        self.ground_and_squares(tank, position)
            .map(|(driver, ground, _)| (driver, ground))
    }

    /// [`Driving::ground`] with the square table beside it.
    fn ground_and_squares<'a>(
        &'a mut self,
        tank: Acting<'a>,
        position: (i32, i32),
    ) -> Option<(&'a mut Driver, Ground<'a>, &'a SquareTable)> {
        let route = self.routes.record_mut(tank.number)?;
        let (_, driver) = self.tanks.get_mut(tank.number.index())?;
        let ground = Ground {
            held: &mut self.held,
            route,
            tank: tank.number,
            position,
            full_speed: tank.full_speed,
            trig: tank.trig,
        };
        Some((driver, ground, &self.squares))
    }
}

impl World {
    /// The tank's two ranges: the least shortest range and the greatest longest range of
    /// its weapons, in 256ths of a map point cut toward 0 and kept as 16 bits. The
    /// original works them out as a weapon goes on or comes off; working them out before
    /// each step of the tank reads the same. A tank with no weapon keeps the ones it had.
    fn set_ranges(&mut self, number: TankNumber, index: usize, tables: &Tables<'_>) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the routine keeps the low 16 bits"
        )]
        let word = |range: Fixed| (range.0 / PLACE_SCALE) as i16;
        let ranges = self.sim.objects[index].parts().iter().filter_map(|part| {
            let Kind::Part(Part::Weapon(weapon)) = self.sim.objects[part.index()].kind else {
                return None;
            };
            let record = tables.weapons.get(weapon);
            Some((word(record.shortest_range), word(record.longest_range)))
        });
        let ranges = ranges
            .reduce(|(least, greatest), (shortest, longest)| (least.min(shortest), greatest.max(longest)));
        if let Some((shortest, longest)) = ranges {
            self.sim.driving.tanks[number.index()].1.ranges =
                (shortest.cast_unsigned(), longest.cast_unsigned());
        }
    }

    /// Gives `tank` a route record to drive by, as the making of a tank does once, when
    /// fewer than 96 are in use: the first free one from where the last was handed out or
    /// freed, wrapping round, and the next search starts there. A tank made with 96 in use
    /// has none. Its flags start as [`DriveFlags::NEW`], told to stand still. A route
    /// record handed out again keeps what [`Route::reuse`] leaves.
    pub(crate) fn add_tank(&mut self, tank: ObjectNumber) {
        let tanks = &mut self.sim.driving.tanks;
        if tanks.iter().filter(|(object, _)| object.is_some()).count() >= Held::TANKS {
            return;
        }
        let start = self.sim.driving.cursor;
        let free = (start..Held::TANKS)
            .chain(0..start)
            .find(|&number| tanks.get(number).is_none_or(|(object, _)| object.is_none()));
        let Some(number) = free else {
            return;
        };
        self.sim.driving.cursor = number;
        let mut driver = Driver::default();
        driver.flags.insert(DriveFlags::NEW);
        if number >= tanks.len() {
            tanks.resize_with(number, || (None, Driver::default()));
            tanks.push((Some(tank), driver));
        } else {
            tanks[number] = (Some(tank), driver);
        }
        if let Some(route) =
            TankNumber::from_index(number).and_then(|number| self.sim.driving.routes.record_mut(number))
        {
            route.reuse();
        }
    }

    /// Gives a tank of a level the flags of its record, as the loader does once the parts
    /// are on: the record's flags whole, then [`DriveFlags::WIDE_SEARCH`] when the owner is
    /// one of the level's `players` other than the one at the keyboard, then
    /// [`DriveFlags::SEARCHES_ON_THE_WAY`].
    pub(crate) fn flag_level_tank(&mut self, tank: ObjectNumber, flags: u32, players: usize) {
        let owner = self.sim.objects[tank.index()].owner;
        let computer = owner.is_some_and(|owner| owner != HUMAN_PLAYER && owner.index() < players);
        if let Some(driver) = self.driver_at(tank.index()) {
            driver.flags = DriveFlags::from_bits_retain(flags);
            driver.flags.set(
                DriveFlags::WIDE_SEARCH,
                computer || driver.flags.contains(DriveFlags::WIDE_SEARCH),
            );
            driver.flags.insert(DriveFlags::SEARCHES_ON_THE_WAY);
        }
    }

    /// Frees the route record `tank` drove by once the tank is freed, so the
    /// next object to take its number does not drive by it, and makes it the place the next
    /// search for a free record starts.
    pub(super) fn forget_tank(&mut self, tank: ObjectNumber) {
        let records = self.sim.driving.tanks.iter_mut().enumerate();
        for (number, (object, _)) in records.filter(|(_, (object, _))| *object == Some(tank)) {
            *object = None;
            self.sim.driving.cursor = number;
        }
    }

    /// Fills the square table when a level starts, from the table of wheels: each square's
    /// band shuts out the classes whose wheels have no multiplier for it, and a square with
    /// a terrain sprite is marked. The band is the map's band at the square's corner. The
    /// liquids are marked, and the objects are not.
    ///
    /// The world keeps the wheels and the power of each engine, which a tank's speed and
    /// its mover go by. Until this is called no tank with parts moves. Every radar dish
    /// already on a tank then takes the speed a dish is given when its tank gains an owner.
    pub fn open_ground(&mut self, wheels: &[Wheel], engines: &[Engine]) {
        self.sim.driving.wheels = wheels.to_vec();
        self.sim.driving.engine_powers = engines.iter().map(|engine| engine.power).collect();
        self.sim.driving.exhausts = engines
            .iter()
            .map(|engine| engine.exhaust_points.clone())
            .collect();
        let size = (self.sim.map.width(), self.sim.map.height());
        let corner = |value: u8| Fixed(i32::from(value) * Fixed::ONE.0);
        let map = &self.sim.map;
        self.sim
            .driving
            .squares
            .set_bands(size, wheels, |(x, z)| map.band_at(corner(x), corner(z)));
        self.mark_liquids();
        for sprite in &self.sim.sprites {
            self.sim.driving.squares.set_sprite(sprite.point());
        }
        self.set_dish_speeds();
    }

    /// Keeps `tank` from acting for as long as a test runs: it is marked as beaming in
    /// and stood on the ground, so that no landing ends the mark.
    #[cfg(test)]
    pub(super) fn hold_still(&mut self, tank: ObjectNumber) {
        self.beam_in(tank);
        self.sim.objects[tank.index()].aloft = false;
    }

    /// Marks `tank` as beaming in, as a tank a trigger builds is marked, for
    /// the tests that need the mark alone.
    #[cfg(test)]
    pub(super) fn beam_in(&mut self, tank: ObjectNumber) {
        let found = self
            .sim
            .driving
            .tanks
            .iter_mut()
            .find(|(object, _)| *object == Some(tank));
        if let Some((_, driver)) = found {
            driver.beaming_in = true;
        }
    }

    /// The record the tank that is object `tank` drives by.
    #[must_use]
    pub fn driver(&self, tank: ObjectNumber) -> Option<&Driver> {
        let found = self
            .sim
            .driving
            .tanks
            .iter()
            .find(|(object, _)| *object == Some(tank));
        found.map(|(_, driver)| driver)
    }

    /// The record of the tank that is the object at `tank`, to change.
    /// The record the tank at place `index` of [`World::objects`] drives by.
    #[must_use]
    pub fn driver_of(&self, index: usize) -> Option<&Driver> {
        ObjectNumber::new(index).and_then(|tank| self.driver(tank))
    }

    pub(super) fn driver_at(&mut self, tank: usize) -> Option<&mut Driver> {
        let found = self
            .sim
            .driving
            .tanks
            .iter_mut()
            .find(|(object, _)| object.is_some_and(|object| object.index() == tank));
        found.map(|(_, driver)| driver)
    }

    /// The tanks, in the order they were made, as the original's table of 96 lists
    /// them.
    pub(super) fn tanks(&self) -> impl Iterator<Item = usize> + '_ {
        let tanks = self.sim.driving.tanks.iter();
        tanks.filter_map(|(object, _)| object.map(ObjectNumber::index))
    }

    /// The route record of the tank that is object `tank`.
    #[must_use]
    pub fn route(&self, tank: ObjectNumber) -> Option<&Route> {
        let number = self.tank_number(tank.index())?;
        self.sim.driving.routes.record(number)
    }

    /// Stores an order with its tank. A move order to a place keeps the place's x and z,
    /// 256 times the order's values, and the distance; one to an object keeps the object's
    /// number and the distance.
    pub(super) fn order_tank(&mut self, order: &Order) {
        let tanks = &mut self.sim.driving.tanks;
        let ordered =
            |object: Option<ObjectNumber>| object.is_some_and(|object| object.raw() == order.object);
        let Some((_, driver)) = tanks.iter_mut().find(|(object, _)| ordered(*object)) else {
            return;
        };
        let scaled = |value: u16| i32::from(value) * PLACE_SCALE;
        match order.action {
            Action::MoveToPlace { x, z, distance } => driver.order_move(MoveTo {
                place: (scaled(x), scaled(z)),
                target: None,
                distance,
            }),
            Action::MoveToObject { target, distance } => driver.order_move(MoveTo {
                place: (0, 0),
                target: Some(target),
                distance,
            }),
            Action::Stop => driver.flags.insert(DriveFlags::STOP_ASKED),
            Action::AttackObject { target, ownerless } => {
                driver.order_attack(Attack::Object { target, ownerless });
            }
            Action::AttackPlace { x, y, z } => driver.order_attack(Attack::Place([x, y, z].map(scaled))),
            Action::Hold => driver.flags.insert(DriveFlags::HOLD_ASKED),
            Action::UseItem => driver.flags.insert(DriveFlags::ITEM_ASKED),
            _ => {}
        }
    }

    /// The step of the tank at `index`: a tank loaded past its power throws off its last
    /// part ([`World::throw_off_overload`]), then the driving, the beaming in
    /// ([`World::beam_down`]), the tank's mover, the power-up timers, its wait and the rank
    /// of a tank nobody owns. A tank that does not act ([`World::tank_acts`]) does no
    /// driving. Between way points the squares ahead are tested for the tank.
    pub(super) fn step_tank(&mut self, index: usize, tables: &Tables<'_>) {
        let trig = tables.trig;
        let Some(number) = self.tank_number(index) else {
            return;
        };
        let Some(object) = self.sim.driving.tanks[number.index()].0 else {
            return;
        };
        self.throw_off_overload(index, trig);
        let fit = self.fit(object);
        let full_speed = fit.map_or(0, |fit| self.speed_of(&fit));
        self.set_ranges(number, index, tables);
        let acts = self.tank_acts(object);
        let tank = Acting {
            number,
            index,
            full_speed,
            trig,
        };
        if acts && self.sim.driving.routes.record(number).is_some() {
            let [x, _, z] = self.sim.objects[index].pose.position;
            self.step_item(tank, tables);
            self.step_orders(tank);
            self.before_move(tank);
            if let Some((driver, mut ground)) = self.sim.driving.ground(tank, (x.0, z.0)) {
                driver.step_move(&mut ground);
            }
            self.move_to_object(tank, (x.0, z.0));
            self.step_stop(tank);
            self.step_targets(tank, tables);
            let entrant = ObjectNumber::new(index).and_then(|tank| self.entrant(tank));
            let size = (self.sim.map.width(), self.sim.map.height());
            if let Some((driver, mut ground, squares)) = self.sim.driving.ground_and_squares(tank, (x.0, z.0))
            {
                driver.step_drive(&mut ground, |held, from, to| {
                    shut_between(squares, held, entrant, from, to, size)
                });
            }
            self.count_item(tank);
            self.change_engines(index);
        }
        self.beam_down(index, trig);
        if let Some(fit) = fit {
            self.move_tank(number, &fit, trig);
        } else if self.sim.objects[index].parts().is_empty() {
            self.move_bare_tank(object, tables);
        }
        self.run_power_ups(index);
        self.run_wait(number, index, trig);
        self.run_rank(index);
    }

    /// The working routine of a move to an object.
    ///
    /// The order ends when the object is no longer live. Otherwise, with no drive asked for
    /// or under way, a drive to the object's square starts, to end within 4 map points of
    /// it either way; with one, the tank may start looking for targets. Arriving does not end
    /// the order, and the square is taken as each drive starts, so an object that moves is
    /// followed one drive at a time.
    fn move_to_object(&mut self, tank: Acting<'_>, position: (i32, i32)) {
        const CLOSE: i32 = 262_144;
        let Some(target) = self.sim.driving.tanks[tank.number.index()].1.moving_to() else {
            return;
        };
        let Some(target_at) = self.live_index(target) else {
            if let Some((driver, mut ground)) = self.sim.driving.ground(tank, position) {
                driver.end_move(&mut ground);
            }
            return;
        };
        let square = super::attack::target_square_of(self.sim.objects[target_at].world.translation());
        let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
        if driver.ask_drive(square) {
            if let Some(route) = self.sim.driving.routes.record_mut(tank.number) {
                route.ring = Ring {
                    nearest: CLOSE,
                    farthest: CLOSE,
                };
            }
        } else {
            driver.search_on_the_way();
        }
    }

    /// The wait of the tank at `index`, whose record is `number`, while it is
    /// [`DriveFlags::WAITING`]. It runs after the test of whether the tank acts and after
    /// its move, so the step that ends a wait is one more on which the tank does not act.
    ///
    /// A waiting tank whose top part is a radar dish shows [`effect::model::WAITING`] on
    /// the dish, tilted by [`WAIT_TILT`], drawn lit and kept out of view. Then the wait
    /// counts down, and on the step that ends it the effect is queued to be freed.
    fn run_wait(&mut self, number: TankNumber, index: usize, trig: &TrigTable) {
        let driver = &self.sim.driving.tanks[number.index()].1;
        if !driver.flags.contains(DriveFlags::WAITING) {
            return;
        }
        let dish = self.sim.objects[index]
            .parts()
            .last()
            .copied()
            .filter(|part| matches!(self.sim.objects[part.index()].kind, Kind::Part(Part::Radar(_))));
        if let Some(dish) = dish.filter(|_| driver.wait_effect.is_none()) {
            let made = self.make_model(effect::model::WAITING, effect::Model::LASTS, Some(dish));
            if let Some(made) = made {
                let tilt = Turn {
                    order: TurnOrder::Zyx,
                    x: WAIT_TILT.0,
                    y: WAIT_TILT.1,
                    z: 0,
                };
                self.change_effect(made, |effect| {
                    effect.flags.insert(EffectFlags::KEPT_OUT_OF_VIEW);
                    effect.drawing = drawing::GLOW_LIT;
                    effect.matrix = Matrix::IDENTITY;
                });
                self.set_spinning(made, tilt.matrix(trig));
                self.change_effect(made, |effect| {
                    if let Sort::Model(model) = &mut effect.sort {
                        model.fade = -1;
                    }
                });
            }
            self.sim.driving.tanks[number.index()].1.wait_effect = made;
        }
        let driver = &mut self.sim.driving.tanks[number.index()].1;
        driver.run_wait();
        if !driver.flags.contains(DriveFlags::WAITING)
            && let Some(ended) = driver.wait_effect.take()
        {
            self.sim.effects.queue(ended);
        }
    }

    /// Whether the tank `tank` acts: it has an owner, it is not waiting or
    /// [`Flags::FLASHING`], its weapons load it no further than the power of its engines
    /// and it is not beaming in.
    pub(super) fn tank_acts(&self, tank: ObjectNumber) -> bool {
        let Some(driver) = self.driver(tank) else {
            return false;
        };
        let object = &self.sim.objects[tank.index()];
        let owned = object.owner.is_some_and(|owner| owner != NO_OWNER);
        let (power, load) = self.power_and_load(tank.index());
        owned
            && !driver.flags.contains(DriveFlags::WAITING)
            && !object.flags.contains(Flags::FLASHING)
            && load <= power
            && !driver.beaming_in
    }

    /// What the parts of `tank` come to: the record of the wheels its first part's number
    /// picks, the weights and powers of its engines summed, and the count of its weapons
    /// and their load. `None` for a tank with no parts, or before the tables are given.
    fn fit(&self, tank: ObjectNumber) -> Option<Fit> {
        let parts = self.sim.objects[tank.index()].parts();
        let part_of = |number: &ObjectNumber| match self.sim.objects[number.index()].kind {
            Kind::Part(part) => Some(part),
            _ => None,
        };
        let first_part = *parts.first()?;
        let wheels = usize::from(part_of(&first_part)?.number());
        let mut fit = Fit {
            wheels: *self.sim.driving.wheels.get(wheels)?,
            first_part,
            engine_weight: 0,
            weapons: 0,
            power: 0,
            load: 0,
        };
        for part in parts.iter().filter_map(part_of) {
            match part {
                Part::Engine(engine) => {
                    let power = self.sim.driving.engine_powers.get(usize::from(engine.get()));
                    fit.power = fit.power.wrapping_add(power.copied().unwrap_or(0));
                    let weight = engine_weight(engine.get()).unwrap_or(0);
                    fit.engine_weight = fit.engine_weight.wrapping_add(weight);
                }
                Part::Weapon(weapon) => {
                    fit.weapons = fit.weapons.wrapping_add(1);
                    let load = self.sim.driving.weapon_loads.get(usize::from(weapon.get()));
                    fit.load = fit.load.wrapping_add(load.copied().unwrap_or(0));
                }
                Part::Wheels(_) | Part::Radar(_) => {}
            }
        }
        Some(fit)
    }

    /// A tank's speed at its full setting, 5, with the wheels' multiplier
    /// for the map's band under the first part. A band past the wheels' five
    /// multipliers, as off the map, has none, and the speed is 0.
    fn speed_of(&self, fit: &Fit) -> i32 {
        let [x, _, z] = self.sim.objects[fit.first_part.index()].world.translation();
        let band = self.sim.map.band_at(Fixed(x), Fixed(z));
        let multiplier = fit.wheels.band_multipliers.get(usize::from(band));
        let build = Build {
            wheel_speed: fit.wheels.speed.0,
            wheel_factor: self.sim.objects[fit.first_part.index()].marks.factor.0,
            band_multiplier: multiplier.map_or(0, |multiplier| multiplier.0),
            engine_weight: fit.engine_weight,
            weapons: fit.weapons,
            power: fit.power,
        };
        speed(Throttle::Full.raw(), build)
    }

    /// The mover of the tank numbered `number`, one of three picked by its wheels, which
    /// makes the tank's velocity from the speed and heading its record asks for. With its
    /// engines started and an owner, the tank is first turned towards that heading, which
    /// builds its matrices again at once, so the velocity lies along the turned heading. A
    /// tank on wheels that hover, with its engines started, then takes the y velocity that
    /// closes half the gap to its height above what lies under it.
    fn move_tank(&mut self, number: TankNumber, fit: &Fit, trig: &TrigTable) {
        let mover = Mover::of(fit.wheels.flags);
        let (Some(object), driver) = &self.sim.driving.tanks[number.index()] else {
            return;
        };
        let index = object.index();
        let tank = &self.sim.objects[index];
        if driver.engines_started() && tank.owner.is_some_and(|owner| owner != NO_OWNER) {
            const DUSTLESS: i32 = 5;
            let (heading, y) = (driver.heading(), tank.pose.turn.y);
            if mover::turn_to_go(heading, y).abs() > DUSTLESS {
                self.throw_dust(index, fit.first_part.index(), trig);
            }
            let tank = &self.sim.objects[index];
            let turn = Turn {
                y: turned(heading, y),
                ..tank.pose.turn
            };
            self.turn(index, turn, trig);
        }
        let [x, _, z] = self.sim.objects[index].pose.position;
        let (_, driver) = &self.sim.driving.tanks[number.index()];
        let hovering = (mover == Mover::Hover && driver.engines_started()).then(|| self.surface_height(x, z));
        let liquid_drag = self.liquid_drag(index);
        let (_, driver) = &mut self.sim.driving.tanks[number.index()];
        let tank = &mut self.sim.objects[index];
        let forward = tank.world.rows().map(|row| row[2]);
        let moving = Moving {
            velocity: tank.velocity.map(|part| part.0),
            forward,
            weight: tank.weight.0,
            footing: Footing {
                aloft: tank.aloft,
                drag: liquid_drag,
            },
            stopped: driver.flags.contains(DriveFlags::HALTED),
            thrust: driver.thrust,
            wanted: driver.speed(),
            limit: limit(fit.power, fit.load, tank.weight.0, trig),
        };
        let (mut velocity, thrust, speed) = mover.step_from(moving, trig);
        let rolls = u8::from(speed > 0 && !moving.stopped);
        if let Some(surface) = hovering {
            let [_, y, _] = tank.world.translation();
            velocity[1] = mover::hover(surface.0, y, tank.bounds.lowest[1].0);
        }
        tank.velocity = velocity.map(Fixed);
        driver.thrust = thrust;
        if let Some(first) = tank.parts().first().map(|part| part.index()) {
            self.sim.objects[first].animation.set_runs(rolls);
        }
    }

    /// The beaming in of the tank at `index`, in the part of its step that always runs:
    /// while it is more than 4 map points above the ground under its world x and z,
    /// its y velocity gains 8,110 and its y angle 34, which it is given.
    /// The mover runs next, and one that zeroes the velocity of a tank halted
    /// by its wait leaves only the spin to show.
    pub(super) fn beam_down(&mut self, index: usize, trig: &TrigTable) {
        const HIGH: i32 = 262_144;
        const FALL: i32 = 8_110;
        const SPIN: i16 = 34;
        if !self.is_beaming_in(index) {
            return;
        }
        let [x, y, z] = self.sim.objects[index].world.translation();
        let ground = self.sim.map.ground_at(Fixed(x), Fixed(z)).height.0;
        if y.wrapping_sub(ground) <= HIGH {
            return;
        }
        let tank = &mut self.sim.objects[index];
        tank.velocity[1].0 = tank.velocity[1].0.wrapping_add(FALL);
        let mut turn = tank.pose.turn;
        turn.y = turn.y.wrapping_add(SPIN);
        self.turn(index, turn, trig);
    }

    /// The mover of a tank with no part under it: unless the tank is beaming in it becomes
    /// [`Flags::STOPS_WHEN_SLOW`], so the common mover stops it once it is slow, and
    /// its velocity is dragged by the air or the surface under it and then falls or takes
    /// the slope's push.
    fn move_bare_tank(&mut self, tank: ObjectNumber, tables: &Tables<'_>) {
        let [x, _, z] = self.sim.objects[tank.index()].pose.position;
        let under = self.sim.map.ground_at(x, z);
        let drag = ground::drag_of(tables.surfaces, under.surface);
        let beaming_in = self.is_beaming_in(tank.index());
        let tank = &mut self.sim.objects[tank.index()];
        if !beaming_in {
            tank.flags.insert(Flags::STOPS_WHEN_SLOW);
        }
        let velocity = tank.velocity.map(|part| part.0);
        tank.velocity = mover::bare(velocity, tank.aloft, drag, under.slope).map(Fixed);
    }

    /// One step of the route searching: the object bits of the square table
    /// are brought up to date, and then comes the search of one record that asks for it,
    /// in full.
    pub(super) fn search_routes(&mut self) {
        self.mark_objects();
        let mut routes = std::mem::take(&mut self.sim.driving.routes);
        routes.step(|number, route| self.find(number, route));
        self.sim.driving.routes = routes;
    }

    /// The wheels of a tank: the number of its first part when that is a set of wheels.
    pub(super) fn wheels_of(&self, tank: ObjectNumber) -> Option<u8> {
        let first = self.sim.objects[tank.index()].parts().first()?;
        match self.sim.objects[first.index()].kind {
            Kind::Part(part @ Part::Wheels(_)) => Some(part.number()),
            _ => None,
        }
    }

    /// The route search for the tank numbered `number`: the step table is filled
    /// with the squares shut to the tank by the mask of its wheels' class and its owner,
    /// and every square is shut to a tank with no wheels under it. The spread draws from
    /// the world's random numbers.
    fn find(&mut self, tank: TankNumber, route: &Route) -> Option<Way> {
        let object = self.sim.driving.tanks.get(tank.index())?.0?;
        let owner = self.sim.objects[object.index()].owner.unwrap_or(NO_OWNER);
        let class = self.wheels_of(object).and_then(wheel_class);
        let load = Load {
            away: owner.is_player() && owner != HUMAN_PLAYER,
            carried: 0,
        };
        let squares = &self.sim.driving.squares;
        let is_shut = |square: Square| {
            class.is_none_or(|class| {
                let mask = mask(class, owner, false);
                shut(squares, &self.sim.driving.held, square, tank, mask, load)
            })
        };
        let size = (self.sim.map.width(), self.sim.map.height());
        let table = StepTable::new(size, is_shut, &route.also_shut);
        let has_sprite = |square| squares.at(square).contains(SquareBits::SPRITE);
        search(
            table,
            (route.start, route.target),
            route.ring,
            has_sprite,
            &mut self.sim.random,
        )
    }
}
