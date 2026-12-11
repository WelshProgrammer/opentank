//! A turret's four objects: a holder with a bottom, a middle and a top piece.
//!
//! The turret is the game's Boss Floss. BOSS FLOSS is in the shared list of names, and the
//! naming routine's one case for the turret's objects is where it would come from. That
//! case picks it by a bit that is always 0, so the pieces show UNKNOWN OBJECT instead. The
//! shot of its six side guns has a sheep's model and plays a sheep's running animation,
//! and FLOSSY is the game's name for a sheep. One level of the retail disc places a turret:
//! the sixth and last level of the future era.

mod top;

use tt_formats::Fixed;
use tt_formats::objects::{Projectile, TypeNumber};
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, TurnUnits as _, length_2d};

use super::ring::angle_of;
use super::{Tables, World, turned_about_y};
use crate::animation::shared;
use crate::drawing::GLOW;
use crate::object::{
    Bounds, Flags, HitBits, Kind, Object, ObjectNumber, Pose, Reaches, Side, TeamColour, TopBits,
    TurretHolder, TurretTop,
};
use crate::shot;
use crate::sound::Sample;

/// The models the maker gives the middle and the top piece in place of their types'.
const MIDDLE_MODEL: u16 = 965;
const TOP_MODEL: u16 = 933;

/// The model of the top piece that wakes it, and the one it wakes with.
const WAKING_MODEL: u16 = 941;
const AWAKE_MODEL: u16 = 942;

/// The y angle the maker turns the holder to.
const HOLDER_TURN: i16 = 512;

/// The steps of the colour the middle piece pulses through.
const PULSE_STEPS: u8 = 16;

/// The frames of the firing animation the gun's routines look for: the one a picture may
/// replace and the one the shot leaves on. The hit animation may be replaced on
/// [`HIT_BREAK`].
const FIRING_BREAK: u16 = 943;
const FIRING_SHOT: u16 = 946;
const HIT_BREAK: u16 = 952;

/// The models of the top piece turning one way and the other, by its speed.
const TURNING: u16 = 958;
const TURNING_BACK: u16 = 952;

/// How far off the top piece looks for a tank, 18 map points, and its side guns, 12.
const SIGHT: i32 = 18 * Fixed::ONE.0;
const SIDE_SIGHT: i32 = 12 * Fixed::ONE.0;

/// The gap between the bearing and the top piece's angle at which it snaps to the bearing,
/// which is also the step of its speed.
const SNAP: i16 = 30;
const TOP_SPEED: i16 = 180;

/// For each speed over 30, the gaps over 30 at or under which the top piece slows and over
/// which it speeds up.
const BRAKING: [(i32, i32); 7] = [(0, 0), (1, 2), (3, 5), (6, 9), (10, 14), (15, 20), (21, 27)];

/// The steps between two shots of the main gun.
const RELOAD: u8 = 22;

/// The main gun's projectile, and where it leaves in the top piece's own frame: 0.8 of a
/// map point below the top of its box and 0.3 in front of it.
const MAIN_SHOT: Projectile = Projectile::TurretMainShot;
const MUZZLE_DROP: i32 = 52_428;
const MUZZLE_REACH: i32 = 19_660;

/// The side guns: a sixth of a turn apart, the search turned an eighth of a turn further,
/// each 1.7 map points out and its muzzle 1.3 up. A gun sees a tank within a quarter turn
/// of its bearing and aims 4 map points above it, and its projectile flies 200 steps.
const SIDE_SHOT: Projectile = Projectile::TurretSideShot;
const SIXTH: i16 = 682;
const SEARCH_TURN: i16 = 512;
const SIDE_OUT: i32 = 111_411;
const SIDE_UP: i32 = 85_196;
const SIDE_ARC: i32 = 1_024;
const SIDE_AIM: i32 = 4 * Fixed::ONE.0;
const SIDE_FLIGHT: u16 = 200;

/// The gap between two angles: their difference folded into 0 to 2,048.
fn gap(a: i16, b: i16) -> i32 {
    let apart = (i32::from(a) - i32::from(b)).abs() & i32::ANGLE_MASK;
    if apart > i32::HALF_TURN {
        i32::ANGLE_MASK + 1 - apart
    } else {
        apart
    }
}

impl World {
    /// Makes the four objects of a turret record from its three pieces and places the
    /// holder at `pose`. The holder takes its number first and the bottom, middle and top
    /// piece the three after it.
    ///
    /// The holder has no model. The bottom piece sits at its middle, the middle piece on
    /// top of that and the top piece on top of the middle one. The holder's box is the
    /// three pieces' in x and z, from the bottom of the bottom piece to the top of the
    /// top piece where it sits. The top piece's six side guns each take a random number
    /// for their first wait, and the middle and top piece take [`MIDDLE_MODEL`] and
    /// [`TOP_MODEL`]. The holder is turned an eighth of a turn ([`HOLDER_TURN`]) before the
    /// record's turn replaces it.
    pub(crate) fn make_turret(
        &mut self,
        pose: Pose,
        [base, middle, top]: [Object; 3],
        trig: &TrigTable,
    ) -> Option<ObjectNumber> {
        let holder = Object {
            flags: Flags::NEW | Flags::NO_SLOPE_PUSH | Flags::ANCHORED | Flags::INVULNERABLE,
            hit_bits: HitBits::BY_POINT,
            side: Side::Nobody,
            ..Object::new(Kind::TurretHolder(TurretHolder::default()), Pose::NEW)
        };
        let holder = self.add(holder, trig)?;
        let on_base = base.bounds.highest[1].0.wrapping_sub(middle.bounds.lowest[1].0);
        let on_middle = middle.bounds.highest[1]
            .0
            .wrapping_sub(top.bounds.lowest[1].0)
            .wrapping_add(on_base);
        let ends = |axis: usize| {
            let boxes = [base.bounds, middle.bounds, top.bounds];
            let lowest = boxes.iter().map(|bounds| bounds.lowest[axis]).min();
            let highest = boxes.iter().map(|bounds| bounds.highest[axis]).max();
            (lowest.unwrap_or_default(), highest.unwrap_or_default())
        };
        let ((low_x, high_x), (low_z, high_z)) = (ends(0), ends(2));
        let bounds = Bounds {
            lowest: [low_x, base.bounds.lowest[1], low_z],
            highest: [
                high_x,
                Fixed(top.bounds.highest[1].0.wrapping_add(on_middle)),
                high_z,
            ],
        };
        let raised = |piece: Object, by: i32| Object {
            pose: Pose {
                position: [Fixed::ZERO, Fixed(by), Fixed::ZERO],
                ..piece.pose
            },
            ..piece
        };
        let pieces =
            [base, raised(middle, on_base), raised(top, on_middle)].map(|piece| self.add(piece, trig));
        if let [Some(base), Some(middle), Some(top)] = pieces {
            for piece in [base, middle, top] {
                self.attach(piece, holder);
            }
            let record = TurretHolder {
                base: Some(base),
                middle: Some(middle),
                top: Some(top),
            };
            let object = &mut self.sim.objects[holder.index()];
            object.kind = Kind::TurretHolder(record);
            object.bounds = bounds;
            object.model_bounds = bounds;
            object.reaches = Reaches::of(&bounds);
            let side_reloads = [(); 6].map(|()| self.side_reload());
            let bearing = self.sim.objects[top.index()].pose.turn.y;
            self.sim.objects[top.index()].kind = Kind::TurretTop(TurretTop {
                side_reloads,
                bearing,
                bits: TopBits::from_bits_retain(TurretTop::MADE_OWNER),
                ..TurretTop::default()
            });
            self.sim.objects[middle.index()].model = TypeNumber::new(MIDDLE_MODEL);
            self.sim.objects[top.index()].model = TypeNumber::new(TOP_MODEL);
            let turn = Turn {
                x: 0,
                y: HOLDER_TURN,
                z: 0,
                ..self.sim.objects[holder.index()].pose.turn
            };
            self.turn(holder.index(), turn, trig);
        }
        self.place(holder.index(), pose, trig);
        Some(holder)
    }

    /// The wait of a side gun: one random number gives 35, 37, 39, 41, 43
    /// or 45 steps.
    fn side_reload(&mut self) -> u8 {
        u8::try_from(self.sim.random.draw() % 6 * 2 + 35).unwrap_or(u8::MAX)
    }

    /// The step of the holder at `index`.
    ///
    /// The middle piece takes the colour of the counter's place in the table of 16, and
    /// the counter, which every holder shares, goes on by 1 and from 15 back to 0. A top
    /// piece that is asleep wakes on the step that finds it showing [`WAKING_MODEL`], the
    /// last frame of the animation [`World::open_turret`] starts: it shows
    /// [`AWAKE_MODEL`], can be harmed and is [`TopBits::AWAKE`].
    ///
    /// One that is awake counts the waits of its seven guns down and looks for the
    /// keyboard player's nearest tank within 18 map points. The bearing of the tank from
    /// the holder, less the holder's y angle, goes into the record. On the bearing the
    /// main gun works; within 30 of it the piece snaps to it, stops and the gun works;
    /// further off it picks the short way round, slows or speeds up by 30 by the table
    /// of [`BRAKING`] and turns by its speed. With no tank it turns on, slowing by 30 a
    /// step, and shows [`AWAKE_MODEL`] once it has stopped. Then each side gun that sees a
    /// tank and has no wait left fires and takes a new wait.
    ///
    /// The holder does not check that the top piece is still its child, so one that has
    /// been let go is still turned from here.
    pub(super) fn step_turret(&mut self, index: usize, record: TurretHolder, tables: &Tables<'_>) {
        if let Some(middle) = record.middle {
            self.sim.objects[middle.index()].colour = Some(TeamColour::Pulse(self.sim.turret_pulse));
        }
        self.sim.turret_pulse = (self.sim.turret_pulse + 1) % PULSE_STEPS;
        let Some(top) = record.top.map(ObjectNumber::index) else {
            return;
        };
        let object = &mut self.sim.objects[top];
        let (Kind::TurretTop(mut state), false) = (object.kind, object.gone) else {
            return;
        };
        if !state.bits.contains(TopBits::AWAKE) {
            if object.model.map(TypeNumber::get) == Some(WAKING_MODEL) {
                object.model = TypeNumber::new(AWAKE_MODEL);
                object.flags.remove(Flags::INVULNERABLE);
                state.bits.insert(TopBits::AWAKE);
                object.kind = Kind::TurretTop(state);
            }
            return;
        }
        state.reload = state.reload.saturating_sub(1);
        state.side_reloads = state.side_reloads.map(|wait| wait.saturating_sub(1));
        let angle = object.pose.turn.y;
        match self.nearest_tank(top, (0, SIGHT)) {
            Some(tank) => {
                let [x, _, z] = self.sim.objects[index].world.translation();
                let [tank_x, _, tank_z] = self.sim.objects[tank].world.translation();
                let heading = angle_of(tank_x.wrapping_sub(x), tank_z.wrapping_sub(z), tables.trig);
                let bearing = heading.wrapping_sub(self.sim.objects[index].pose.turn.y);
                state.bearing = bearing;
                let apart = gap(bearing, angle);
                if bearing == angle {
                    self.work_gun(top, tank, &mut state, tables);
                } else if apart <= i32::from(SNAP) {
                    state.speed = 0;
                    self.sim.objects[top].pose.turn.y = bearing;
                    self.work_gun(top, tank, &mut state, tables);
                    self.set_top_turn(top, tables.trig);
                } else {
                    let way = self.short_way(bearing, angle);
                    state.bits.remove(TopBits::TURN_DIRECTION);
                    state.bits |= TopBits::from_bits_retain((way.cast_unsigned() & 3) << 2);
                    let (slows, speeds) = BRAKING[usize::try_from(state.speed / SNAP).unwrap_or(0).min(6)];
                    if apart <= i32::from(SNAP) * slows {
                        if state.speed >= SNAP {
                            state.speed -= SNAP;
                        }
                    } else if apart > i32::from(SNAP) * speeds && state.speed < TOP_SPEED {
                        state.speed += SNAP;
                    }
                    self.turn_top(top, state);
                    self.set_top_turn(top, tables.trig);
                }
            }
            None if state.speed != 0 => {
                self.turn_top(top, state);
                state.speed -= SNAP;
                self.set_top_turn(top, tables.trig);
            }
            None => self.show_top(top, AWAKE_MODEL),
        }
        for gun in 0..6 {
            let seen = self.side_target(gun, top, tables.trig);
            if let (Some(tank), 0) = (seen, state.side_reloads[usize::from(gun)]) {
                self.fire_side_gun(gun, index, tank, top, tables);
                state.side_reloads[usize::from(gun)] = self.side_reload();
            }
        }
        self.sim.objects[top].kind = Kind::TurretTop(state);
    }

    /// Which way round is shorter from `b` to `a`: 1 or −1, and 0 when they
    /// are the same. Exactly half a turn apart, one random number picks: −1 when odd.
    fn short_way(&mut self, a: i16, b: i16) -> i8 {
        let apart = (i32::from(a) - i32::from(b)).abs() & i32::ANGLE_MASK;
        match (a.cmp(&b), apart.cmp(&i32::HALF_TURN)) {
            (std::cmp::Ordering::Equal, _) => 0,
            (_, std::cmp::Ordering::Equal) => {
                if self.sim.random.draw() & 1 == 1 {
                    -1
                } else {
                    1
                }
            }
            (std::cmp::Ordering::Greater, std::cmp::Ordering::Less)
            | (std::cmp::Ordering::Less, std::cmp::Ordering::Greater) => 1,
            _ => -1,
        }
    }

    /// Builds the top piece's matrices from its angles.
    fn set_top_turn(&mut self, top: usize, trig: &TrigTable) {
        let turn = self.sim.objects[top].pose.turn;
        self.turn(top, turn, trig);
    }

    /// The turn: the top piece's angle gains its speed the way
    /// [`TopBits::TURN_DIRECTION`] says, and it shows the model of that way and speed.
    fn turn_top(&mut self, top: usize, state: TurretTop) {
        let way = match (state.bits & TopBits::TURN_DIRECTION).bits() >> 2 {
            1 => 1,
            3 => -1,
            _ => return,
        };
        let object = &mut self.sim.objects[top];
        object.pose.turn.y = object.pose.turn.y.wrapping_add(way * state.speed);
        let rate = (state.speed / SNAP).cast_unsigned();
        self.show_top(top, if way > 0 { TURNING } else { TURNING_BACK } + rate);
    }

    /// The picture: the top piece takes model `model`, unless its firing
    /// animation or its hit animation runs. Those give way only on [`FIRING_BREAK`] and
    /// [`HIT_BREAK`], and stop.
    fn show_top(&mut self, top: usize, model: u16) {
        let object = &mut self.sim.objects[top];
        let shown = object.model.map(TypeNumber::get);
        let held = [
            (shared::TURRET_FIRES, FIRING_BREAK),
            (shared::TURRET_HIT, HIT_BREAK),
        ]
        .into_iter()
        .find(|(number, _)| object.animation.runs_number(*number));
        match held {
            Some((_, gives_way)) if shown != Some(gives_way) => return,
            Some(_) => object.animation.stop(),
            None => {}
        }
        object.model = TypeNumber::new(model);
    }

    /// The main gun. While the firing animation runs the shot leaves on every step that
    /// shows [`FIRING_SHOT`]. While the hit animation runs short of [`HIT_BREAK`] nothing
    /// happens. Otherwise a gun with no wait left starts the firing animation and waits 22
    /// steps, and one with a wait shows [`AWAKE_MODEL`].
    fn work_gun(&mut self, top: usize, tank: usize, state: &mut TurretTop, tables: &Tables<'_>) {
        let object = &self.sim.objects[top];
        let shown = object.model.map(TypeNumber::get);
        if object.animation.runs_number(shared::TURRET_FIRES) {
            if shown == Some(FIRING_SHOT) {
                self.fire_main_gun(top, tank, tables);
            }
        } else if object.animation.runs_number(shared::TURRET_HIT) && shown != Some(HIT_BREAK) {
        } else if state.reload == 0 {
            self.animate(top, shared::TURRET_FIRES);
            state.reload = RELOAD;
        } else {
            self.show_top(top, AWAKE_MODEL);
        }
    }

    /// The main gun's shot, thrown straight from the muzzle at the world position of the
    /// tank at `tank`, drawn [`GLOW`], with [`Sample::TURRET_MAIN_GUN`].
    fn fire_main_gun(&mut self, top: usize, tank: usize, tables: &Tables<'_>) {
        let bounds = self.sim.objects[top].bounds;
        let muzzle = [
            0,
            bounds.highest[1].0.wrapping_sub(MUZZLE_DROP),
            bounds.highest[2].0.wrapping_add(MUZZLE_REACH),
        ];
        let target = self.sim.objects[tank].world.translation();
        if let Some(shot) = self.throw_from(top, MAIN_SHOT, muzzle, target, tables) {
            self.sim.objects[shot].drawing = GLOW;
            self.play(Sample::TURRET_MAIN_GUN, top);
        }
    }

    /// Makes `projectile` for the object at `from` and shoots it straight
    /// from `offset` in that object's own frame at `target`, pointed along
    /// its way.
    fn throw_from(
        &mut self,
        from: usize,
        projectile: Projectile,
        offset: [i32; 3],
        target: [i32; 3],
        tables: &Tables<'_>,
    ) -> Option<usize> {
        let number = projectile.number();
        let made = self.make_shot(from, number, tables)?;
        let start = shot::start(&self.sim.objects[from].world, Some(offset), 0);
        let limit = tables.projectiles.get(number).step_limit;
        let lowest_z = self.sim.objects[made].model_bounds.lowest[2].0;
        let thrown = shot::straight(start, target, limit, shot::OTHER_RANGE, lowest_z);
        self.launch(made, thrown, false, tables.trig);
        self.point(made, tables.trig);
        Some(made)
    }

    /// The tank side gun `gun` sees: of the keyboard player's tanks whose
    /// angle from the gun's point is within a quarter turn of the gun's bearing, the
    /// nearest one further than 0 and nearer than 12 map points, and of two as near the one
    /// made first. The point is 1.7 map points out from the top piece along the bearing,
    /// which is a sixth of a turn for each gun and an eighth more. The tanks are not asked
    /// whether they have been destroyed.
    fn side_target(&self, gun: u8, top: usize, trig: &TrigTable) -> Option<usize> {
        let bearing = i16::from(gun) * SIXTH + SEARCH_TURN;
        let [x, _, z] = self.sim.objects[top].world.translation();
        let (out_x, out_z) = turned_about_y((0, SIDE_OUT), bearing, trig);
        let (x, z) = (x.wrapping_add(out_x), z.wrapping_add(out_z));
        self.tanks()
            .filter(|tank| self.sim.objects[*tank].owner == Some(super::CAMPAIGN_PLAYER))
            .filter_map(|tank| {
                let [tank_x, _, tank_z] = self.sim.objects[tank].world.translation();
                let (dx, dz) = (tank_x.wrapping_sub(x), tank_z.wrapping_sub(z));
                (gap(angle_of(dx, dz, trig), bearing) <= SIDE_ARC).then(|| (length_2d(dx, dz), tank))
            })
            .filter(|(apart, _)| 0 < *apart && *apart < SIDE_SIGHT)
            .min_by_key(|(apart, _)| *apart)
            .map(|(_, tank)| tank)
    }

    /// Side gun `gun` fires: its shot is thrown straight from the gun's
    /// muzzle in the holder's own frame at a point 4 map points above the tank at `tank`.
    /// It then falls, flies 200 steps, and names the top piece as its thrower.
    fn fire_side_gun(&mut self, gun: u8, holder: usize, tank: usize, top: usize, tables: &Tables<'_>) {
        let (x, z) = turned_about_y((0, SIDE_OUT), i16::from(gun) * SIXTH, tables.trig);
        let [tank_x, tank_y, tank_z] = self.sim.objects[tank].world.translation();
        let target = [tank_x, tank_y.wrapping_add(SIDE_AIM), tank_z];
        let Some(made) = self.throw_from(holder, SIDE_SHOT, [x, SIDE_UP, z], target, tables) else {
            return;
        };
        self.sim.objects[made].flags.remove(Flags::NO_GRAVITY);
        self.change_shot(made, |shot| {
            shot.steps_left = SIDE_FLIGHT;
            shot.thrower = ObjectNumber::new(top);
        });
    }

    /// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject) on the
    /// holder at `index`: while the top piece is asleep, the middle and the top piece start
    /// their opening animations, the top piece is shown and [`Sample::TURRET_OPENS`] plays.
    pub(super) fn open_turret(&mut self, index: usize, record: TurretHolder) {
        let (Some(middle), Some(top)) = (record.middle, record.top) else {
            return;
        };
        let (middle, top) = (middle.index(), top.index());
        if matches!(self.sim.objects[top].kind, Kind::TurretTop(state) if !state.bits.contains(TopBits::AWAKE))
        {
            self.animate(middle, shared::TURRET_MIDDLE_OPENS);
            self.animate(top, shared::TURRET_WAKES);
            self.sim.objects[top].hidden = false;
            self.play(Sample::TURRET_OPENS, index);
        }
    }

    /// The step of the colour a turret's middle piece is drawn in, 0 to 15: its place in
    /// the game's table of 16 colours, which goes from dark red to white and back.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn turret_pulse(&self) -> u8 {
        self.sim.turret_pulse
    }
}
