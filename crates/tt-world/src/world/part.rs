//! A tank part's step: its timers, the drift of a loose falling part onto what it can
//! stack on, and the running out of a part from another era. Wheels have no step of their
//! own.

use tt_formats::Fixed;
use tt_formats::objects::{Part, PartKind};
use tt_maths::{Matrix, length};

use super::{CAMPAIGN_PLAYER, NO_OWNER, Tables, World};
use crate::create::Setting;
use crate::effect::{EffectNumber, Growth, Sort};
use crate::hit::grid::Grid;
use crate::object::{Kind, Object, ObjectNumber, PartBits};
use crate::shade::ShadeTable;
use crate::sound::Sample;

/// The steer wait that never counts down.
const LASTS: u8 = 255;

/// How far to each side of a falling part the grid is searched for something to stack
/// on: 3 map points.
const SEARCH: i32 = 3 * Fixed::ONE.0;

/// How near across the ground a target must be: 3 map points when it lies towards +x and
/// +z or towards −x and −z of the part, and 2 otherwise.
const REACH_ALONG: i32 = 3 * Fixed::ONE.0;
const REACH_ACROSS: i32 = 2 * Fixed::ONE.0;

/// The distance the search starts from, past which nothing is a target.
const FURTHEST: i32 = 2_147_418_112;

/// The most parts a tank can have and still take one on top.
const MOST_PARTS: usize = 9;

/// The counts below which a part that runs out blinks, and blinks faster.
const BLINKS_BELOW: u16 = 200;
const BLINKS_FAST_BELOW: u16 = 100;

impl World {
    /// Whether the maker of `part` marks it to run out: its era is not that
    /// of the player at the keyboard, or there is no such player.
    pub(crate) fn runs_out(&self, part: Part, tables: &Tables<'_>) -> bool {
        let player = self
            .sim
            .player_eras
            .get(CAMPAIGN_PLAYER.index())
            .copied()
            .flatten();
        player.is_none_or(|era| self.era_of(part, tables) != era.raw())
    }

    /// Whether the maker of `part` halves its strength: the game is standard and the part
    /// runs out, by [`World::runs_out`]'s test of its era.
    pub(crate) fn halves(&self, part: Part, tables: &Tables<'_>) -> bool {
        self.sim.setting == Setting::Standard && self.runs_out(part, tables)
    }

    /// The step of the part at `index`.
    ///
    /// The part's timers run, and a part slowed below full speed, by a pickup or mud, is
    /// shaded sandy. A weapon then runs its own step, a radar dish spins at its speed and
    /// an engine shows its exhaust ([`World::step_engine`]).
    pub(super) fn step_part(&mut self, index: usize, part: Part, tables: &Tables<'_>) {
        self.run_part_timers(index, part, tables);
        if self.sim.objects[index].marks.factor < Fixed::ONE {
            self.shade(index, ShadeTable::Sand);
        }
        match part {
            Part::Weapon(number) => self.step_weapon(index, number, tables),
            Part::Radar(_) => self.spin_dish(index, tables),
            Part::Engine(engine) => self.step_engine(index, engine, tables.trig),
            Part::Wheels(_) => {}
        }
    }

    fn spin_dish(&mut self, index: usize, tables: &Tables<'_>) {
        let speed = self.sim.objects[index].marks.dish_speed;
        if speed != 0 {
            let mut turn = self.sim.objects[index].pose.turn;
            turn.y = turn.y.wrapping_add(speed);
            self.turn(index, turn, tables.trig);
        }
    }

    /// Sets the spin of the radar dish at `dish` as it is fitted to `tank`, from the power
    /// the engines below it have to spare over the load of the weapons below it: none for
    /// less than 0, 56 for 0 to 3 and 375 for 4 or more. An engine counts for nothing until
    /// the world has the engines' powers ([`World::open_ground`]).
    pub(super) fn set_dish_speed(&mut self, tank: usize, dish: ObjectNumber) {
        const SLOW: i16 = 56;
        const FAST: i16 = 375;
        const FAST_FROM: i32 = 4;
        let below: Vec<ObjectNumber> = self.sim.objects[tank]
            .parts()
            .iter()
            .copied()
            .take_while(|part| *part != dish)
            .collect();
        let (power, load) = self.totals(&below);
        let spare = i32::from(power) - i32::from(load);
        self.sim.objects[dish.index()].marks.dish_speed = match spare {
            ..0 => 0,
            FAST_FROM.. => FAST,
            _ => SLOW,
        };
    }

    /// The power of the engines of the tank at `tank` and the load of its weapons, worked
    /// out from the parts it has. An engine counts for nothing until the world has the
    /// engines' powers.
    pub(super) fn power_and_load(&self, tank: usize) -> (u8, u8) {
        self.totals(self.sim.objects[tank].parts())
    }

    /// The power of the engines among `parts` and the load of the weapons, each summed in
    /// 8 bits.
    fn totals(&self, parts: &[ObjectNumber]) -> (u8, u8) {
        let (mut power, mut load) = (0u8, 0u8);
        for part in parts {
            match self.sim.objects[part.index()].kind {
                Kind::Part(Part::Engine(engine)) => {
                    let of = self.sim.driving.engine_powers.get(usize::from(engine.get()));
                    power = power.wrapping_add(of.copied().unwrap_or(0));
                }
                Kind::Part(Part::Weapon(weapon)) => {
                    let of = self.sim.driving.weapon_loads.get(usize::from(weapon.get()));
                    load = load.wrapping_add(of.copied().unwrap_or(0));
                }
                _ => {}
            }
        }
        (power, load)
    }

    /// What fitting a part reads from the tables of the wheels and the engines, done again
    /// for the level's tanks, which are built before the world has those tables: hovering
    /// wheels keep the tank aloft, and a radar dish floats an amphibious tank and takes its
    /// spin.
    pub(super) fn set_dish_speeds(&mut self) {
        for tank in 0..self.sim.objects.len() {
            for part in self.sim.objects[tank].parts().to_vec() {
                match self.sim.objects[part.index()].kind {
                    Kind::Part(Part::Wheels(wheels)) => self.wheels_hover(tank, wheels.get()),
                    Kind::Part(Part::Radar(_)) => {
                        self.radar_floats(tank);
                        self.set_dish_speed(tank, part);
                    }
                    _ => {}
                }
            }
        }
    }

    /// The timers of a part.
    ///
    /// A [`PartBits::STEER_WAIT`] part counts its wait down; once it is over, a loose part
    /// in the air steers unless it is [`PartBits::NO_STEER`]. A wait of [`LASTS`] never ends.
    /// A shield that has run out ends and one running low blinks, and a
    /// [`PartBits::RUNS_OUT`] part runs out. The original's mending of a part, which
    /// nothing switches on, is not built.
    fn run_part_timers(&mut self, index: usize, part: Part, tables: &Tables<'_>) {
        let object = &mut self.sim.objects[index];
        let marks = &mut object.marks;
        let waiting = marks.bits.contains(PartBits::STEER_WAIT);
        if waiting && marks.steer_wait != 0 && marks.steer_wait != LASTS {
            marks.steer_wait -= 1;
            if marks.steer_wait == 0 {
                marks.bits.remove(PartBits::STEER_WAIT);
            }
        } else if (!waiting || marks.steer_wait == 0)
            && object.aloft
            && object.parent.is_none()
            && !marks.bits.contains(PartBits::NO_STEER)
        {
            self.steer_part(index, part, tables);
        }
        self.end_shield(index, part, tables);
        if self.sim.objects[index].marks.bits.contains(PartBits::RUNS_OUT) {
            self.run_out(index);
        }
    }

    /// What the loose part `part` can stack on in the object at `other`, when there is
    /// something.
    ///
    /// Only parts of the same era stack. A tank of 1 to 9 parts offers its top part: an
    /// engine to an engine, and an engine or a weapon to a weapon or a radar dish. A loose
    /// engine takes a weapon and loose wheels take an engine. Wheels stack on nothing.
    pub(super) fn stacks_on(&self, part: Part, other: usize, tables: &Tables<'_>) -> Option<usize> {
        let object = &self.sim.objects[other];
        let (target, on_tank) = match object.kind {
            Kind::Tank if (1..=MOST_PARTS).contains(&object.parts().len()) => {
                (object.parts().last()?.index(), true)
            }
            Kind::Part(_) => (other, false),
            _ => return None,
        };
        let Kind::Part(under) = self.sim.objects[target].kind else {
            return None;
        };
        let fits = matches!(
            (part.kind(), under.kind(), on_tank),
            (PartKind::Engine, PartKind::Engine, true)
                | (
                    PartKind::Weapon | PartKind::Radar,
                    PartKind::Engine | PartKind::Weapon,
                    true
                )
                | (PartKind::Weapon, PartKind::Engine, false)
                | (PartKind::Engine, PartKind::Wheels, false)
        );
        (fits && self.era_of(under, tables) == self.era_of(part, tables)).then_some(target)
    }

    /// Steers the loose falling part at `index`.
    ///
    /// It looks for something to stack on within 3 map points, whose top is at or below the
    /// part's bottom and which is near enough across the ground, and picks the nearest.
    /// The part's velocity becomes half the way to its top.
    fn steer_part(&mut self, index: usize, part: Part, tables: &Tables<'_>) {
        let object = &self.sim.objects[index];
        let [x, y, z] = object.world.translation();
        let bottom = y.wrapping_add(object.bounds.lowest[1].0);
        let last = (i32::from(self.sim.map.height()) + 1) / 2 - 1;
        let cells = |at: i32| {
            Grid::cell(at.wrapping_sub(SEARCH)).max(0)..=Grid::cell(at.wrapping_add(SEARCH)).min(last)
        };
        let mut best = (FURTHEST, None);
        for (cell_x, cell_z) in cells(x).flat_map(|cell_x| cells(z).map(move |cell_z| (cell_x, cell_z))) {
            let (Ok(cell_x), Ok(cell_z)) = (usize::try_from(cell_x), usize::try_from(cell_z)) else {
                continue;
            };
            for other in self.sim.grid.cell_at(cell_x, cell_z) {
                let Some(target) = self.stacks_on(part, other.index(), tables) else {
                    continue;
                };
                let target = &self.sim.objects[target];
                let [target_x, target_y, target_z] = target.world.translation();
                let top = target_y.wrapping_add(target.bounds.highest[1].0);
                let (dx, dz) = (target_x.wrapping_sub(x), target_z.wrapping_sub(z));
                let reach = if (dx > 0 && dz > 0) || (dx < 0 && dz < 0) {
                    REACH_ALONG
                } else {
                    REACH_ACROSS
                };
                if top > bottom || length([dx, 0, dz]) >= reach {
                    continue;
                }
                let way = [dx, top.wrapping_sub(bottom), dz];
                let far = length(way);
                if far < best.0 {
                    best = (far, Some(way));
                }
            }
        }
        if let (_, Some(way)) = best {
            self.sim.objects[index].velocity = way.map(|part| Fixed(part / 2));
        }
    }

    /// What a part that runs out leaves and what a crane's flyer leaves as it
    /// returns: the object's own model where it is for 5 steps, each step 0.7
    /// of its width and depth, 1.5 times its height and 1.15 map points higher. Gives the
    /// number of the effect when one is made.
    pub(super) fn leave_stretched(&mut self, index: usize) -> Option<EffectNumber> {
        const LIFE: u16 = 5;
        const NARROWS: i32 = 45_875;
        const GROWS: i32 = 98_304;
        const RISES: i32 = 75_366;
        let object = &self.sim.objects[index];
        let (model, world) = (object.type_number?, object.world);
        let made = self.make_model(model.get(), LIFE, None)?;
        let matrix = Matrix::new([[NARROWS, 0, 0, 0], [0, GROWS, 0, RISES], [0, 0, NARROWS, 0]]);
        self.change_effect(made, |effect| {
            effect.matrix = world;
            if let Sort::Model(model) = &mut effect.sort {
                model.growth = Some(Growth { matrix, rate: 0 });
            }
        });
        Some(made)
    }

    /// One step of a part that runs out.
    ///
    /// A part with a parent is shown. Unless that parent is a tank with an owner, its steps
    /// left count down. At 0 the part leaves its stretched model, is destroyed and plays
    /// [`Sample::WARP_OUT`]. Below 200 steps it blinks every other 2 steps, and below 100
    /// every other step.
    fn run_out(&mut self, index: usize) {
        let object = &self.sim.objects[index];
        let parent = object.parent.map(|parent| &self.sim.objects[parent.index()]);
        if parent.is_some_and(|parent| parent.gone) {
            return;
        }
        let owned = |tank: &Object| tank.owner.is_some_and(|owner| owner != NO_OWNER);
        let kept = parent.is_some_and(|parent| parent.kind == Kind::Tank && owned(parent));
        let has_parent = parent.is_some();
        let left = object.marks.steps_left;
        let object = &mut self.sim.objects[index];
        if has_parent {
            object.hidden = false;
        }
        if kept {
            return;
        }
        if left == 0 {
            self.leave_stretched(index);
            self.destroy(index);
            self.play(Sample::WARP_OUT, index);
            return;
        }
        let left = left - 1;
        object.marks.steps_left = left;
        if left < BLINKS_BELOW {
            let blink = if left < BLINKS_FAST_BELOW { left } else { left / 2 };
            object.hidden = blink % 2 == 0;
        }
    }
}
