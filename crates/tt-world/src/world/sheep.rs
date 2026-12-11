//! A sheep's step off the ring: the dip, the fleece, the step on the ground, the hops after
//! a hit and being carried by the crane.

mod walk;

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::objects::Projectile;
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, TurnUnits as _, float_term_of_singles};

use super::ring::angle_of;
use super::{Tables, World, turned_about_y};
use crate::animation::{AnimationNumber, shared};
use crate::machine::{Sheep, SheepState};
use crate::object::{Flags, Kind, ObjectNumber, Side, TeamColour};
use crate::shot;
use crate::sound::Sample;

/// The two pants, by the frame of the panting animation each plays on.
const PANTS: [(u8, Sample); 2] = [
    (1, Sample::SHEEP_PANT_ON_FRAME_1),
    (5, Sample::SHEEP_PANT_ON_FRAME_5),
];

/// The fleece colours of a white sheep and of a black one, and the first of the shades
/// between them.
const WHITE: u8 = 102;
const DARKENING: u8 = 103;
const BLACK: u8 = 113;

/// How much darker an infected sheep grows each step, and how much of its blackness each
/// shade of the fleece takes.
const DARKENS: u16 = 54;
const PER_SHADE: u16 = 3_640;

/// What the dip takes off an infected sheep's blackness each step, and gives any sheep in energy.
const DIPPED: i32 = 546;

/// The steps a sheep that turned black waits, and one that has landed or been cured.
const BLACK_WAIT: u16 = 16;
const STAND_WAIT: u16 = 18;

/// The steps a sheep rests after its hops, and the hops after the first.
const REST_STEPS: u16 = 50;
const MORE_HOPS: u16 = 3;

/// The difference of two angles from which a sheep turns before it steps. The original
/// compares with 61.2, so 62 and up turn.
const TURNS_FROM: i16 = 62;

/// What a hop's turn in the air is counted in, and the parts of a hop's speed.
const SPIN_UNIT: i16 = 128;
const HOP_ALONG: i32 = 3_276;
const HOP_UP: i32 = 16_384;

/// The difference of angles `a` and `b` the short way round, from 0 to a half turn.
fn folded(a: i16, b: i16) -> i16 {
    let apart = a.wrapping_sub(b) & i16::ANGLE_MASK;
    if apart > i16::HALF_TURN {
        2 * i16::HALF_TURN - apart
    } else {
        apart
    }
}

impl World {
    /// The step of the sheep at `index`, for a sheep no trigger has marked.
    ///
    /// A dying sheep only counts its last steps down. Any other wades, takes the colour of
    /// its fleece and then steps by where it is:
    ///
    /// - on the crane's carrier it is carried, unless it is black or on nobody's side, when
    ///   the carrier lets it go;
    /// - on a ring it runs, and is thrown off once hit;
    /// - in the air it hops after a hit and pants otherwise;
    /// - just thrown off a ring and back on the ground, a white sheep lands, a black one
    ///   chooses a step and any other is infected;
    /// - otherwise it takes its step on the ground.
    ///
    /// Then a sheep out of energy pants aloud, and it forgets it was just hit.
    pub(super) fn step_sheep(&mut self, index: usize, tables: &Tables<'_>) {
        let trig = tables.trig;
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        if record.dying {
            self.die(index, trig);
            return;
        }
        self.wade(index);
        self.colour_fleece(index);
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        let parent = self.sim.objects[index].parent.map(ObjectNumber::index);
        match parent.map(|parent| (parent, self.sim.objects[parent].kind)) {
            Some((carrier, Kind::Carrier)) => {
                if record.blackness != Sheep::BLACK && self.sim.objects[index].side != Side::Nobody {
                    self.carried(index, trig);
                } else if let Some(crane) = self
                    .sim
                    .cranes
                    .iter()
                    .position(|crane| crane.carrier.index() == carrier)
                {
                    self.let_go(crane, trig);
                }
            }
            Some((ring, Kind::Ring)) if !self.sim.objects[ring].gone => match record.state {
                SheepState::OnRing => self.run_on_ring(index, ring, trig),
                SheepState::Hit => {
                    let ring = record.ring.map_or(ring, ObjectNumber::index);
                    self.tire_out(index, ring, trig);
                }
                _ => {}
            },
            Some(_) => {}
            None if self.sim.objects[index].aloft => {
                if matches!(record.state, SheepState::Hit | SheepState::Hopping) {
                    self.hop(index, trig);
                } else {
                    self.animate_unless_current(index, shared::SHEEP_PANTS);
                }
            }
            None => match record.state {
                SheepState::Thrown if record.blackness == Sheep::WHITE => self.land_sheep(index),
                SheepState::Thrown if record.blackness == Sheep::BLACK => self.choose_step(index),
                SheepState::Thrown => self.set_sheep_state(index, SheepState::Infected),
                _ => self.step_on_ground(index, tables),
            },
        }
        self.pant(index);
        self.change_sheep(index, |record| record.just_hit = false);
    }

    /// Gives a sheep the loader has just made its fleece, and has it choose its first step
    /// when it was made [`SheepState::Chosen`].
    pub(crate) fn start_sheep(&mut self, index: usize, fleece: u8) {
        self.sim.objects[index].colour = Some(TeamColour::Entry(fleece));
        if self
            .sheep_at(index)
            .is_some_and(|record| record.state == SheepState::Chosen)
        {
            self.choose_step(index);
        }
    }

    /// Starts animation `number` on the sheep at `index` unless it is the one running.
    fn animate_unless_current(&mut self, index: usize, number: AnimationNumber) {
        if !self.sim.objects[index].animation.runs_number(number) {
            self.animate(index, number);
        }
    }

    fn set_sheep_state(&mut self, index: usize, state: SheepState) {
        self.change_sheep(index, |record| record.state = state);
    }

    /// A sheep with no energy, panting out of a liquid, pants aloud on two frames of the
    /// animation.
    fn pant(&mut self, index: usize) {
        let object = &self.sim.objects[index];
        let tired = self.sheep_at(index).is_some_and(|record| record.energy == 0);
        if !tired || !object.animation.runs_number(shared::SHEEP_PANTS) || object.soak.in_liquid {
            return;
        }
        let frame = object.animation.frame();
        if let Some((_, sample)) = PANTS.iter().find(|(on, _)| *on == frame) {
            self.play(*sample, index);
        }
    }

    /// A sheep in a liquid. Off the ring it wades in water and the dip (slime) and pants in
    /// any other. The dip takes [`DIPPED`] a step off an infected sheep's blackness,
    /// curing it once none is left, and gives any sheep as much energy, up to full.
    pub(super) fn wade(&mut self, index: usize) {
        let object = &self.sim.objects[index];
        let soak = object.soak;
        if !object.flags.contains(Flags::SHEDS_PIECES) || soak.pieces == 0 {
            return;
        }
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        if record.state != SheepState::OnRing {
            let wades = matches!(soak.liquid, Some(Liquid::Water | Liquid::Slime));
            self.animate_unless_current(
                index,
                if wades {
                    shared::SHEEP_WADES
                } else {
                    shared::SHEEP_PANTS
                },
            );
        }
        if soak.liquid != Some(Liquid::Slime) {
            return;
        }
        if record.state == SheepState::Infected {
            let left = i32::from(record.blackness) - DIPPED;
            let left = if left < 1 { 0 } else { left };
            self.change_sheep(index, |record| {
                record.blackness = u16::try_from(left).unwrap_or(Sheep::WHITE);
            });
            if left == 0 {
                self.change_sheep(index, |record| {
                    record.count = STAND_WAIT;
                    record.state = SheepState::Cured;
                });
                self.animate(index, shared::SHEEP_STANDS);
                self.play(Sample::SHEEP_CURED, index);
            }
        }
        self.change_sheep(index, |record| {
            if record.energy < Sheep::FULL {
                let more = i32::from(record.energy) + DIPPED;
                record.energy = i16::try_from(more).unwrap_or(Sheep::FULL);
            }
        });
    }

    /// Colours the sheep's fleece. An infected sheep grows [`DARKENS`] darker each step,
    /// taking a shade between white and black by how dark it was. Once fully dark it has
    /// [`SheepState::TurnedBlack`]: it plays [`Sample::SHEEP_CRY`], waits [`BLACK_WAIT`]
    /// steps, and then is made the black sheep. Any other sheep is black when fully dark
    /// and white otherwise.
    fn colour_fleece(&mut self, index: usize) {
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        let mut colour = WHITE;
        match record.state {
            SheepState::Infected => {
                let darker = record.blackness.wrapping_add(DARKENS);
                let shade = record.blackness / PER_SHADE + u16::from(DARKENING);
                colour = u8::try_from(shade).unwrap_or(u8::MAX);
                if darker < Sheep::BLACK {
                    self.change_sheep(index, |record| record.blackness = darker);
                    self.animate_unless_current(index, shared::SHEEP_PANTS);
                } else {
                    self.change_sheep(index, |record| {
                        record.blackness = Sheep::BLACK;
                        record.count = BLACK_WAIT;
                        record.state = SheepState::TurnedBlack;
                    });
                    self.animate(index, shared::SHEEP_TURNS_BLACK);
                    self.play(Sample::SHEEP_CRY, index);
                }
            }
            SheepState::TurnedBlack => {
                colour = BLACK;
                if !self.counted(index) {
                    self.make_black(index);
                }
            }
            _ if record.blackness == Sheep::BLACK => colour = BLACK,
            _ => {}
        }
        self.sim.objects[index].colour = Some(TeamColour::Entry(colour));
    }

    /// Makes the black sheep: on nobody's side, fully dark with full energy, and unable to
    /// burn or be hurt. It goes on to choose a step.
    pub(crate) fn make_black(&mut self, index: usize) {
        let object = &mut self.sim.objects[index];
        object.side = Side::Nobody;
        object.flags.insert(Flags::FIREPROOF | Flags::INVULNERABLE);
        object.colour = Some(TeamColour::Entry(BLACK));
        self.change_sheep(index, |record| {
            record.blackness = Sheep::BLACK;
            record.energy = Sheep::FULL;
        });
        self.choose_step(index);
    }

    /// Makes a white sheep again: anyone's side, with full energy. It goes on to choose a
    /// step.
    fn make_white(&mut self, index: usize) {
        let object = &mut self.sim.objects[index];
        object.side = Side::Anyone;
        object.colour = Some(TeamColour::Entry(WHITE));
        self.change_sheep(index, |record| {
            record.blackness = Sheep::WHITE;
            record.energy = Sheep::FULL;
        });
        self.choose_step(index);
    }

    /// The sheep is [`SheepState::Infected`], one step's worth dark.
    pub(crate) fn infect(&mut self, index: usize) {
        self.change_sheep(index, |record| {
            record.blackness = DARKENS;
            record.state = SheepState::Infected;
        });
    }

    /// A sheep that has landed after the ring stands for 18 steps.
    fn land_sheep(&mut self, index: usize) {
        self.change_sheep(index, |record| {
            record.count = STAND_WAIT;
            record.state = SheepState::Landed;
        });
        self.animate(index, shared::SHEEP_STANDS);
    }

    /// Counts down a step of the wait of the sheep at `index`, and says whether it was
    /// still waiting.
    fn counted(&mut self, index: usize) -> bool {
        let mut waits = false;
        self.change_sheep(index, |record| {
            waits = record.count != 0;
            if waits {
                record.count -= 1;
            }
        });
        waits
    }

    /// The step of a sheep on the ground, by its state.
    ///
    /// A sheep with no energy pants, and if sneezed on still counts down to being
    /// infected. Otherwise, after any wait, a sheep walks, aims, turns, grazes until it
    /// chooses again, sneezes, becomes infected after being sneezed on, or is white again
    /// once cured. A landed or rested sheep chooses a step. A hit sheep hops, then hops
    /// [`MORE_HOPS`] more and rests for [`REST_STEPS`]. A sheep with no state chooses a
    /// step.
    fn step_on_ground(&mut self, index: usize, tables: &Tables<'_>) {
        let trig = tables.trig;
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        if record.energy < 1 {
            self.animate_unless_current(index, shared::SHEEP_PANTS);
            if record.state == SheepState::SneezedOn && !self.counted(index) {
                self.infect(index);
            }
            return;
        }
        match record.state {
            SheepState::Walking => self.walk(index, trig),
            SheepState::Chosen if !self.counted(index) => self.aim_sheep(index, trig),
            SheepState::Turning => self.turn_to_step(index, trig),
            SheepState::Grazing | SheepState::Landed | SheepState::Resting if !self.counted(index) => {
                self.choose_step(index);
            }
            SheepState::AboutToSneeze if !self.counted(index) => self.sneeze(index, tables),
            SheepState::SneezedOn if !self.counted(index) => self.infect(index),
            SheepState::Cured if !self.counted(index) => self.make_white(index),
            SheepState::Hit => {
                self.hop(index, trig);
                self.change_sheep(index, |record| {
                    if !record.just_hit {
                        record.count = MORE_HOPS;
                        record.state = SheepState::Hopping;
                    }
                });
            }
            SheepState::Hopping => {
                if self.counted(index) {
                    self.hop(index, trig);
                } else {
                    self.animate(index, shared::SHEEP_PANTS);
                    self.change_sheep(index, |record| {
                        record.count = REST_STEPS;
                        record.state = SheepState::Resting;
                    });
                }
            }
            SheepState::Chosen
            | SheepState::Grazing
            | SheepState::Landed
            | SheepState::Resting
            | SheepState::AboutToSneeze
            | SheepState::SneezedOn
            | SheepState::Cured
            | SheepState::Infected
            | SheepState::OnRing
            | SheepState::TurnedBlack
            | SheepState::Thrown => {}
            SheepState::Unset => self.choose_step(index),
        }
    }

    /// Stands the sheep upright, facing `angle`.
    fn set_angle(&mut self, index: usize, angle: i16, trig: &TrigTable) {
        let turn = Turn {
            x: 0,
            y: angle,
            z: 0,
            ..self.sim.objects[index].pose.turn
        };
        self.turn(index, turn, trig);
    }

    /// The velocity (0, 0, `along`) turned about y by the sheep's angle.
    fn heading(&self, index: usize, along: i32, trig: &TrigTable) -> [Fixed; 3] {
        let (x, z) = turned_about_y((0, along), self.sim.objects[index].pose.turn.y, trig);
        [x, 0, z].map(Fixed)
    }

    /// The sheep aims at its target point. When that is [`TURNS_FROM`] or more from where
    /// it faces it takes a rate to turn at and starts [`shared::SHEEP_WALKS`]. Then it
    /// turns ([`SheepState::Turning`]).
    fn aim_sheep(&mut self, index: usize, trig: &TrigTable) {
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        let [x, _, z] = self.sim.objects[index].world.translation();
        let aim = angle_of(
            record.target.0.wrapping_sub(x),
            record.target.1.wrapping_sub(z),
            trig,
        );
        let angle = self.sim.objects[index].pose.turn.y;
        self.change_sheep(index, |record| record.aim = aim);
        if folded(aim, angle) >= TURNS_FROM {
            let rate = self.turn_rate(aim, angle);
            self.change_sheep(index, |record| record.turn_rate = rate);
            self.animate(index, shared::SHEEP_WALKS);
        }
        self.set_sheep_state(index, SheepState::Turning);
    }

    /// A rate to turn from `b` to `a` the short way round, drawn from 68 to 102 4,096ths of
    /// a turn a step. A half turn goes either way by a second draw.
    pub(super) fn turn_rate(&mut self, a: i16, b: i16) -> i16 {
        const LEAST: u32 = 68;
        const SPREAD: u32 = 35;
        let rate = i16::try_from(self.sim.random.below(SPREAD) + LEAST).unwrap_or(0);
        let apart = a.wrapping_sub(b).wrapping_abs() & i16::ANGLE_MASK;
        let way = match apart.cmp(&i16::HALF_TURN) {
            std::cmp::Ordering::Less => i16::from(a > b) - i16::from(a < b),
            std::cmp::Ordering::Equal => {
                if self.sim.random.draw() % 2 == 1 {
                    -1
                } else {
                    1
                }
            }
            std::cmp::Ordering::Greater => i16::from(a < b) - i16::from(a > b),
        };
        way.wrapping_mul(rate)
    }

    /// The sheep turns by its rate until it faces within [`TURNS_FROM`] of its aim. Then a
    /// step it cannot take has it choose again, and one it can has it face its aim and
    /// walk for up to 80 steps, at a pace of a tenth to three twentieths of a map point a
    /// step, setting off at half that. It loses [`Flags::LIMITED`],
    /// [`Flags::MOVED_ON_CHANGE`] and [`Flags::STOPS_WHEN_SLOW`] and gains [`Flags::MOVED`],
    /// [`Flags::NO_SLOPE_PUSH`] and [`Flags::DRAGGED`].
    fn turn_to_step(&mut self, index: usize, trig: &TrigTable) {
        const LEAST_PACE: u32 = 6_553;
        const PACE_SPREAD: u32 = 3_278;
        const WALK_STEPS: u16 = 80;
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        let angle = self.sim.objects[index].pose.turn.y;
        if folded(record.aim, angle) >= TURNS_FROM {
            self.set_angle(
                index,
                angle.wrapping_add(record.turn_rate) & i16::ANGLE_MASK,
                trig,
            );
            return;
        }
        let [x, _, z] = self.sim.objects[index].world.translation();
        if !self.may_step(index, (x / Fixed::ONE.0, z / Fixed::ONE.0), record.direction) {
            self.choose_step(index);
            return;
        }
        self.set_angle(index, record.aim, trig);
        let pace = i32::try_from(self.sim.random.below(PACE_SPREAD) + LEAST_PACE).unwrap_or(0);
        self.sim.objects[index].velocity = self.heading(index, pace / 2, trig);
        self.change_sheep(index, |record| {
            record.pace = pace;
            record.count = WALK_STEPS;
            record.state = SheepState::Walking;
        });
        self.animate(index, shared::SHEEP_WALKS);
        let object = &mut self.sim.objects[index];
        object
            .flags
            .remove(Flags::LIMITED | Flags::MOVED_ON_CHANGE | Flags::STOPS_WHEN_SLOW);
        object
            .flags
            .insert(Flags::MOVED | Flags::NO_SLOPE_PUSH | Flags::DRAGGED);
    }

    /// The walk. A sheep within about 0.15 of a map point of its target along x and z has
    /// arrived: a white one stops, and on grass grazes for 50 to 75 steps and chooses
    /// again anywhere else; a black one looks for a white sheep ahead. On the way it
    /// steers at the target at its full pace, and when its steps run out a white sheep
    /// chooses again and a black one looks.
    fn walk(&mut self, index: usize, trig: &TrigTable) {
        const NEAR: i32 = 9_831;
        const GRAZE_LEAST: u32 = 50;
        const GRAZE_SPREAD: u32 = 26;
        const GRASS: u8 = 1;
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        let [x, _, z] = self.sim.objects[index].world.translation();
        let (dx, dz) = (record.target.0.wrapping_sub(x), record.target.1.wrapping_sub(z));
        if dx.wrapping_abs() < NEAR && dz.wrapping_abs() < NEAR {
            if record.blackness == Sheep::WHITE {
                self.sim.objects[index].velocity = [Fixed::ZERO; 3];
                if self.band_under(Fixed(x), Fixed(z)) == GRASS {
                    let wait = u16::try_from(self.sim.random.below(GRAZE_SPREAD) + GRAZE_LEAST).unwrap_or(0);
                    self.change_sheep(index, |record| {
                        record.state = SheepState::Grazing;
                        record.count = wait;
                    });
                    self.animate(index, shared::SHEEP_GRAZES);
                    self.play(Sample::SHEEP_GRAZES, index);
                } else {
                    self.choose_step(index);
                }
            } else {
                self.look_for_white(index);
            }
        } else if record.count != 0 {
            let aim = angle_of(dx, dz, trig);
            self.change_sheep(index, |record| {
                record.count -= 1;
                record.aim = aim;
            });
            self.set_angle(index, aim, trig);
            self.sim.objects[index].velocity = self.heading(index, record.pace, trig);
        } else if record.blackness == Sheep::WHITE {
            self.choose_step(index);
        } else {
            self.look_for_white(index);
        }
    }

    /// The search of a black sheep: one that finds a white sheep ahead sniffs for 10 steps,
    /// about to sneeze on it. One that finds none chooses a step.
    pub(super) fn look_for_white(&mut self, index: usize) {
        const SNIFF_STEPS: u16 = 10;
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        match self.white_sheep_ahead(index, record.direction) {
            Some(found) => {
                self.change_sheep(index, |record| {
                    record.sneeze_at = ObjectNumber::new(found);
                    record.count = SNIFF_STEPS;
                    record.state = SheepState::AboutToSneeze;
                });
                self.animate(index, shared::SHEEP_SNIFFS);
            }
            None => self.choose_step(index),
        }
    }

    /// The sneeze: a Persuader Beam shot with no thrower is lobbed from a map point above
    /// the sheep at the white sheep it found, with [`Sample::SHEEP_SNEEZE`]. Then the sheep
    /// chooses a step.
    fn sneeze(&mut self, index: usize, tables: &Tables<'_>) {
        const SNEEZE_SHOT: Projectile = Projectile::PersuaderBeam;
        const ABOVE: [i32; 3] = [0, Fixed::ONE.0, 0];
        let at = self
            .sheep_at(index)
            .and_then(|record| record.sneeze_at)
            .and_then(|found| self.sim.objects.get(found.index()))
            .map(|found| found.world.translation());
        let made = self.make_shot_of(None, SNEEZE_SHOT.number(), tables);
        if let (Some(made), Some(target)) = (made, at) {
            self.play(Sample::SHEEP_SNEEZE, index);
            let start = shot::start(&self.sim.objects[index].world, Some(ABOVE), 0);
            let limit = tables.projectiles.get(SNEEZE_SHOT.number()).step_limit;
            self.launch(made, shot::lob(start, target, limit), true, tables.trig);
        }
        self.choose_step(index);
    }

    /// The hops after a hit. On the ground the sheep hops: it takes a way to
    /// spin, sets off along its angle at 3,276 and up to four fifths of a map point more,
    /// and up at 16,384 and up to half a map point more. In the air it spins by 128 to 384
    /// the way it took. Either way it is set upright.
    fn hop(&mut self, index: usize, trig: &TrigTable) {
        let mut angle = self.sim.objects[index].pose.turn.y;
        if self.sim.objects[index].aloft {
            let spin = i16::try_from(self.sim.random.below(3) + 1).unwrap_or(0) * SPIN_UNIT;
            match self.sheep_at(index).map(|record| record.spin) {
                Some(1) => angle = angle.wrapping_add(spin) & i16::ANGLE_MASK,
                Some(2) => angle = angle.wrapping_sub(spin) & i16::ANGLE_MASK,
                _ => {}
            }
        } else {
            let spin = u8::try_from(self.sim.random.draw() & 1).unwrap_or(0) + 1;
            self.change_sheep(index, |record| record.spin = spin);
            let along = i32::try_from(self.sim.random.below(5)).unwrap_or(0) * Fixed::ONE.0 / 20 + HOP_ALONG;
            let mut velocity = self.heading(index, along, trig);
            self.sim.objects[index].aloft = true;
            let up = i32::try_from(self.sim.random.below(3)).unwrap_or(0) * Fixed::ONE.0 / 4 + HOP_UP;
            velocity[1] = Fixed(velocity[1].0.wrapping_add(up));
            self.sim.objects[index].velocity = velocity;
        }
        self.set_angle(index, angle, trig);
    }

    /// A sheep carried by the crane rights itself, its roll and then its pitch half way back
    /// each step. It wades over lava and acid and pants over dry ground, and over a
    /// part-o-matic it goes by [`World::over_machine`].
    fn carried(&mut self, index: usize, trig: &TrigTable) {
        let mut turn = self.sim.objects[index].pose.turn;
        if turn.z != 0 {
            turn.z = righted(turn.z);
        } else if turn.x != 0 {
            turn.x = righted(turn.x);
        }
        self.turn(index, turn, trig);
        let [x, _, z] = self.sim.objects[index].world.translation();
        let wet = self.sim.liquids.under_cut(x, z);
        match wet.filter(|wet| wet.level != 0) {
            Some(wet) if matches!(wet.liquid, Liquid::Lava | Liquid::Acid) => {
                self.animate_unless_current(index, shared::SHEEP_WADES);
            }
            Some(_) => {}
            None => {
                let point = |along: i32| usize::try_from(along / Fixed::ONE.0).unwrap_or(usize::MAX);
                let mark = self.sim.map.record(point(x), point(z)).machine_mark();
                let animation = if mark == 0 {
                    Some(shared::SHEEP_PANTS)
                } else {
                    self.over_machine(index, mark)
                };
                if let Some(animation) = animation {
                    self.animate_unless_current(index, animation);
                }
            }
        }
    }

    /// What a carried sheep at `index` starts over the part-o-matic its point's `mark`
    /// names, by its distance across the ground from the ring: within the hopper's reach
    /// plus its own it wades, within the ring's reach less its own it pants, and otherwise
    /// nothing starts.
    pub(super) fn over_machine(&self, index: usize, mark: u8) -> Option<AnimationNumber> {
        let ring = self.ring_of_mark(mark)?;
        let holder = self.sim.objects[ring].parent?.index();
        let hopper = self.machine_at(holder)?.hopper?.index();
        let square = |value: i32| float_term_of_singles(value, value);
        let reach = |at: usize| self.sim.objects[at].reaches.sphere.0;
        let [x, _, z] = self.sim.objects[index].world.translation();
        let [rx, _, rz] = self.sim.objects[ring].world.translation();
        let apart = square(x.wrapping_sub(rx)).wrapping_add(square(z.wrapping_sub(rz)));
        let own = reach(index);
        if apart < square(reach(hopper).wrapping_add(own)) {
            Some(shared::SHEEP_WADES)
        } else {
            (apart < square(reach(ring).wrapping_sub(own))).then_some(shared::SHEEP_PANTS)
        }
    }
}

/// An angle a carried sheep rights half way back to level. Under 45 above level, or 44
/// below, it snaps to 0.
pub(super) fn righted(angle: i16) -> i16 {
    const SNAPS_UNDER: i16 = 45;
    const SNAPS_FROM: i16 = 4_052;
    match angle & i16::ANGLE_MASK {
        a if a < SNAPS_UNDER => 0,
        a if a < i16::HALF_TURN => a / 2,
        a if a < SNAPS_FROM => a.wrapping_add((2 * i16::HALF_TURN - a) / 2) & i16::ANGLE_MASK,
        _ => 0,
    }
}
