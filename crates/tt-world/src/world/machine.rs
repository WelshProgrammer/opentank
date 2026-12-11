//! The part-o-matic: its maker, its step, building an entry of its list and putting it out
//! of the funnel, the turning of the ring and the hopper, and what the hopper takes.

use tt_formats::Fixed;
use tt_formats::era::EraNumber;
use tt_formats::level::Entry;
use tt_formats::objects::{ObjectClass, Part, PartKind, Projectile, ProjectileNumber};
use tt_formats::pickup::PickupType;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;
use tt_map::HEIGHT_UNIT;
use tt_maths::{Matrix, Turn, TurnUnits as _, float_term, float_term_of_singles, rounded};

use super::handlers::Hit;
use super::{LOCAL_PLAYER, Tables, World, turned_about_y};
use crate::create;
use crate::effect::{Routine, Smoke};
use crate::hit::rules::{HopperHit, MachineHit};
use crate::local::panel::PanelCall;
use crate::machine::{ListBits, Machine, MachineBits};
use crate::material::MaterialNumber;
use crate::object::{
    Boulder, Bounds, Flags, HitBits, Kind, Object, ObjectNumber, PartBits, Pose, Reaches, Side,
};
use crate::sound::Sample;

/// How many steps the pulse of colour lasts that the hopper or the ring is given while what
/// the owner's crane holds is over it.
const HELD_OVER_PULSE: u8 = 2;

/// How far in front of the holder the funnel stands, along the holder's z.
const FUNNEL_AHEAD: i32 = 8 * Fixed::ONE.0;

/// The progress an entry takes, and what the stock must be above for the machine to work
/// on one.
const ENTRY_PROGRESS: u16 = 400;
const LEAST_STOCK: u16 = 1;

/// What building an entry costs.
const COST: u16 = 2;

/// The steer wait that never counts down, which keeps a part from steering.
const NEVER_STEERS: u8 = 255;

/// How many pickups there is room for at their maker.
const PICKUP_POOL: usize = 64;

/// How far past the front of the funnel a thing comes out, how far below the funnel's top,
/// how far it rises at a time while it touches something, and its speed out.
const PAST_THE_FRONT: i32 = Fixed::ONE.0 / 2;
const BELOW_THE_TOP: i32 = Fixed::ONE.0;
const RISE: i32 = 2 * Fixed::ONE.0;
const SPEED_OUT: i32 = Fixed::ONE.0 / 2;

/// A twelfth of a turn, which a thing may be thrown to either side of straight out.
const TWELFTH: i16 = 341;

/// The effects a throw makes, and what the two random numbers of each of an effect's three
/// places and three speeds are taken modulo.
const EFFECTS: usize = 12;
const PLACE_SPREAD: u32 = 13_107;
const SPEED_SPREAD: u32 = 26_214;

/// The steps between two drops of the speed, and the speed at and above which it drops
/// whatever the number of sheep.
const DECAY_STEPS: u16 = 20;
const FASTEST_KEPT: u8 = 7;

/// What a part-o-matic's entry makes, by the class it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Built {
    /// A loose tank part.
    Part,
    /// A projectile, laid as the level's laid shots are. No entry on the disc has it.
    LaidShot,
    /// A pickup.
    Pickup,
    /// Anything else: nothing.
    Nothing,
}

impl Built {
    fn of(class: u8) -> Self {
        match ObjectClass::try_from(class) {
            Ok(ObjectClass::TankPart) => Self::Part,
            Ok(ObjectClass::Projectile) => Self::LaidShot,
            Ok(ObjectClass::Pickup) => Self::Pickup,
            _ => Self::Nothing,
        }
    }
}

/// What an object adds to the stock of the machine whose hopper takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Scrap {
    /// A part of the machine's era.
    OwnEra,
    /// A part of another era, or a boulder of number 0.
    Whole,
    /// A sheep.
    Sheep,
    /// A boulder of number 1, or a crate, a barrel or a canister.
    Rich,
    /// Anything else.
    Nothing,
}

impl Scrap {
    const fn value(self) -> u16 {
        match self {
            Self::OwnEra => 1,
            Self::Whole => 2,
            Self::Sheep => 6,
            Self::Rich => 20,
            Self::Nothing => 0,
        }
    }
}

impl World {
    /// Makes a part-o-matic at the x, z and y angle of `at`, with `ring`,
    /// `hopper` and `funnel` as its makers leave them. `None` when the world is full.
    ///
    /// The hopper, the ring and the funnel take their numbers in that order and the holder
    /// the one after them. The holder has no model. The ring is its child at no position and
    /// the hopper its child on top of the ring. The holder then stands at its x and z with the
    /// lowest y of its box on the ground, turned about y, and takes the hopper's strength. The
    /// funnel is no child: it stands 8 map points along the holder's z, on the ground, turned
    /// the same way. Last the map points under the ring take the machine's number plus 1
    /// ([`World::mark_machine`]).
    pub(crate) fn make_machine(
        &mut self,
        record: Machine,
        (x, z, y_angle): (Fixed, Fixed, i16),
        [ring, hopper, funnel]: [Object; 3],
        list: Vec<Entry>,
        trig: &TrigTable,
    ) -> Option<ObjectNumber> {
        let turn = Turn {
            y: y_angle,
            ..Pose::NEW.turn
        };
        let record = Machine {
            number: u8::try_from(self.sim.lists.len()).ok()?,
            ..record
        };
        let holder = Object {
            flags: Flags::MACHINE,
            hit_bits: HitBits::BY_POINT,
            side: Side::Nobody,
            ..Object::new(Kind::Machine(record), Pose::NEW)
        };
        let on_ring = ring.bounds.highest[1].0.wrapping_sub(hopper.bounds.lowest[1].0);
        let funnel_lowest = funnel.bounds.lowest[1];
        let hopper = Object {
            pose: Pose {
                position: [Fixed::ZERO, Fixed(on_ring), Fixed::ZERO],
                ..hopper.pose
            },
            ..hopper
        };
        let hopper = self.add(hopper, trig)?;
        let ring = self.add(ring, trig)?;
        let funnel = self.add(funnel, trig)?;
        let holder = self.add(holder, trig)?;
        self.attach(ring, holder);
        self.attach(hopper, holder);

        let ground = |world: &Self, x: Fixed, z: Fixed, lowest: Fixed| {
            Fixed(world.sim.map.ground_at(x, z).height.0.wrapping_sub(lowest.0))
        };
        self.sim.objects[holder.index()].pose.turn = turn;
        self.fill_machine_box(holder.index(), (ring, hopper), trig);
        self.sim.objects[holder.index()].strength = self.sim.objects[hopper.index()].strength;
        let lowest = self.sim.objects[holder.index()].bounds.lowest[1];
        let position = [x, ground(self, x, z, lowest), z];
        self.place(holder.index(), Pose { position, turn }, trig);

        let (ahead_x, ahead_z) = turned_about_y((0, FUNNEL_AHEAD), y_angle, trig);
        let (fx, fz) = (Fixed(x.0.wrapping_add(ahead_x)), Fixed(z.0.wrapping_add(ahead_z)));
        let pose = Pose {
            position: [fx, ground(self, fx, fz, funnel_lowest), fz],
            turn,
        };
        self.sim.objects[funnel.index()].copy = pose;
        self.place(funnel.index(), pose, trig);

        self.sim.objects[holder.index()].kind = Kind::Machine(Machine {
            ring: Some(ring),
            hopper: Some(hopper),
            funnel: Some(funnel),
            ..record
        });
        self.sim.lists.push(list);
        self.mark_machine(ring.index(), record.number.wrapping_add(1));
        Some(holder)
    }

    /// The height the shadow code gives place (`x`, `z`), already held to the
    /// map, when its map point carries a part-o-matic's mark; `None` for a point with none.
    ///
    /// It is the map point's own height, plus the height of the ring's box when the place is
    /// within the ring's reach. The squares of that test are each rounded through a
    /// single-precision float as the original does, and every sum and difference wraps.
    #[must_use]
    pub fn height_over_machine(&self, x: i32, z: i32) -> Option<i32> {
        let point = |value: i32| usize::try_from(value >> 16).unwrap_or(usize::MAX);
        let record = self.sim.map.record(point(x), point(z));
        let mark = record.machine_mark();
        if mark == 0 {
            return None;
        }
        let low = i8::from_le_bytes([record.bytes()[4] << 2]) >> 2;
        let own = i32::from(low) * HEIGHT_UNIT.0;
        let Some(ring) = self.ring_of_mark(mark) else {
            return Some(own);
        };
        let ring = &self.sim.objects[ring];
        let [rx, _, rz] = ring.world.translation();
        let square = |value: i32| float_term_of_singles(value, value);
        let apart = square(x.wrapping_sub(rx)).wrapping_add(square(z.wrapping_sub(rz)));
        let within = apart <= square(ring.reaches.sphere.0);
        let tall = ring.bounds.highest[1].0.wrapping_sub(ring.bounds.lowest[1].0);
        Some(own.wrapping_add(if within { tall } else { 0 }))
    }

    /// The ring of the part-o-matic a map point's `mark` names: the ring of the machine
    /// numbered `mark − 1`.
    pub(super) fn ring_of_mark(&self, mark: u8) -> Option<usize> {
        let number = mark.checked_sub(1)?;
        let named = |object: &Object| {
            matches!(object.kind, Kind::Machine(record) if record.number == number) && !object.gone
        };
        let holder = self.sim.objects.iter().position(named)?;
        Some(self.machine_at(holder)?.ring?.index())
    }

    /// Writes `mark` to the part-o-matic mark of every map point under the box of the ring
    /// at `ring`, both ends included.
    pub(super) fn mark_machine(&mut self, ring: usize, mark: u8) {
        const POINT: i32 = 65_536;
        let object = &self.sim.objects[ring];
        let [x, _, z] = object.world.translation();
        let (lowest, highest) = (object.bounds.lowest, object.bounds.highest);
        let points = |least: Fixed, most: Fixed, at: i32| {
            (least.0.wrapping_add(at) / POINT, most.0.wrapping_add(at) / POINT)
        };
        let across = points(lowest[0], highest[0], x);
        let along = points(lowest[2], highest[2], z);
        self.sim.map.mark_machine(across, along, mark);
    }

    /// Fills the box of the part-o-matic at `index` from its ring and its hopper,
    /// as its maker does and every step after its mover.
    ///
    /// Along x and z the box spans the four points where the ring's box meets the x and z
    /// axes, turned by the holder's y angle; the ring's corners are left out. It runs from
    /// the bottom of the ring to the top of the hopper.
    fn fill_machine_box(
        &mut self,
        index: usize,
        (ring, hopper): (ObjectNumber, ObjectNumber),
        trig: &TrigTable,
    ) {
        let angle = self.sim.objects[index].pose.turn.y;
        let (ring, hopper) = (&self.sim.objects[ring.index()], &self.sim.objects[hopper.index()]);
        let ([low_x, low_y, low_z], [high_x, _, high_z]) = (ring.bounds.lowest, ring.bounds.highest);
        let corners = [(low_x.0, 0), (high_x.0, 0), (0, low_z.0), (0, high_z.0)];
        let corners = corners.map(|corner| turned_about_y(corner, angle, trig));
        let along = |pick: fn(&(i32, i32)) -> i32| {
            let values = corners.iter().map(pick);
            (values.clone().min().unwrap_or(0), values.max().unwrap_or(0))
        };
        let ((x0, x1), (z0, z1)) = (along(|corner| corner.0), along(|corner| corner.1));
        let top = hopper.bounds.highest[1].0.wrapping_add(hopper.pose.position[1].0);
        let bounds = Bounds {
            lowest: [Fixed(x0), low_y, Fixed(z0)],
            highest: [Fixed(x1), Fixed(top), Fixed(z1)],
        };
        let object = &mut self.sim.objects[index];
        object.bounds = bounds;
        object.model_bounds = bounds;
        object.reaches = Reaches::of(&bounds);
    }

    /// Fills the box of the part-o-matic at `index` again once its mover has run, while
    /// its ring and its hopper are live objects.
    pub(super) fn refill_machine_box(&mut self, index: usize, trig: &TrigTable) {
        let pieces = self
            .machine_at(index)
            .and_then(|record| record.ring.zip(record.hopper));
        if let Some(pieces) = pieces.filter(|(ring, hopper)| self.is_live(*ring) && self.is_live(*hopper)) {
            self.fill_machine_box(index, pieces, trig);
        }
    }

    /// The record of the part-o-matic at `index`.
    pub(super) fn machine_at(&self, index: usize) -> Option<Machine> {
        match self.sim.objects[index].kind {
            Kind::Machine(record) => Some(record),
            _ => None,
        }
    }

    /// Changes the record of the part-o-matic at `index`.
    pub(super) fn change_machine(&mut self, index: usize, change: impl FnOnce(&mut Machine)) {
        if let Kind::Machine(record) = &mut self.sim.objects[index].kind {
            change(record);
        }
    }

    fn is_live(&self, number: ObjectNumber) -> bool {
        self.sim
            .objects
            .get(number.index())
            .is_some_and(|object| !object.gone)
    }

    /// The step of the part-o-matic at `index`.
    ///
    /// While the list has a current entry and the stock is above 1, the progress on it
    /// gains the speed plus 1 a step. Past 400 the entry is built for a stock of 2, spent
    /// whether anything is made or not, and the machine moves to the next entry. Past the
    /// last it starts the list again if the list [`ListBits::LOOPS`], and builds no more
    /// otherwise. Then the ring and the hopper turn.
    ///
    /// The panel hears of the progress whoever owns the machine: 0 when it is stuck for
    /// stock, and the progress while it is under 400. It hears the keyboard player's stock
    /// after a build that made something.
    ///
    /// Cheat mode, which the original does not have, can give the keyboard player's machine
    /// infinite resources, which build whatever the stock and spend none, and an infinite
    /// frenzy, which never runs out.
    pub(super) fn step_machine(&mut self, index: usize, tables: &Tables<'_>) {
        let Some(mut record) = self.machine_at(index) else {
            return;
        };
        let list = self.sim.lists.get(usize::from(record.number));
        let entries = list.map_or(0, Vec::len);
        let entry = list.and_then(|list| list.get(usize::from(record.entry)).copied());
        let free = self.builds_free(record.owner);
        let stocked = free || record.stock > LEAST_STOCK;
        if entry.is_some() && !stocked {
            self.tell_panel(PanelCall::Slider(0));
        }
        if let Some(entry) = entry.filter(|_| stocked) {
            record.progress = record.progress.wrapping_add(u16::from(record.speed) + 1);
            if record.progress < ENTRY_PROGRESS {
                self.tell_panel(PanelCall::Slider(record.progress));
            }
            if record.progress > ENTRY_PROGRESS {
                self.sim.builds = self.sim.builds.wrapping_add(1);
                if !free {
                    record.stock -= COST;
                }
                if self.build(index, entry, tables) && record.owner == LOCAL_PLAYER {
                    self.tell_panel(PanelCall::Stock(record.stock));
                }
                record.progress -= ENTRY_PROGRESS;
                record.entry += 1;
                if usize::from(record.entry) >= entries && record.list.contains(ListBits::LOOPS) {
                    record.entry = 0;
                }
            }
        }
        decay(&mut record);
        if record.in_frenzy() && self.holds_frenzy(record.owner) {
            record.count = Machine::FRENZY_STEPS;
        }
        self.sim.objects[index].kind = Kind::Machine(record);
        self.turn_pieces(&record, tables.trig);
        self.pulse_under_the_crane(&record);
    }

    /// Pulses the hopper or the ring of a part-o-matic while what its owner's crane holds is
    /// over it, the last part of [`World::step_machine`]. Measured across the ground from
    /// the ring, the hopper pulses while the held object is within the sum of the two's
    /// reaches, and otherwise the ring does while it is within the ring's reach less the
    /// held object's.
    fn pulse_under_the_crane(&mut self, record: &Machine) {
        let live = |number: Option<ObjectNumber>| number.filter(|number| self.is_live(*number));
        let held = live(self.held(record.owner));
        let (Some(held), Some(ring), Some(hopper)) = (held, live(record.ring), live(record.hopper)) else {
            return;
        };
        let place = |number: ObjectNumber| self.sim.objects[number.index()].world.translation();
        let reach = |number: ObjectNumber| self.sim.objects[number.index()].reaches.sphere.0;
        let ([x, _, z], [ring_x, _, ring_z]) = (place(held), place(ring));
        let (across, along) = (x.wrapping_sub(ring_x), z.wrapping_sub(ring_z));
        let distance = float_term(across, across).wrapping_add(float_term(along, along));
        let within = |reach: i32| distance < float_term(reach, reach);
        if within(reach(hopper).wrapping_add(reach(held))) {
            self.pulse(hopper.index(), HELD_OVER_PULSE);
        } else if within(reach(ring).wrapping_sub(reach(held))) {
            self.pulse(ring.index(), HELD_OVER_PULSE);
        }
    }

    /// Builds `entry` for the part-o-matic at `machine` and puts what is made out of the
    /// funnel. Says whether anything was made.
    ///
    /// An engine, a weapon or a radar dish never steers onto a tank as it falls. A pickup is
    /// not armed. A laid-shot entry makes a Hidden Mine or a Bomb of the machine's owner,
    /// lying loose, and nothing for any other projectile. Nothing is made when the world is
    /// full, when 64 pickups are alive, or for a part or pickup with no type, where the
    /// original faults on a pickup it cannot make.
    fn build(&mut self, machine: usize, entry: Entry, tables: &Tables<'_>) -> bool {
        let made = match Built::of(entry.class) {
            Built::Part => {
                let part = Part::new(entry.kind, entry.number).ok();
                let made = part.and_then(|part| create::loose_part(self, part, tables));
                if made.is_none() {
                    self.warn_of_unbuilt(machine, entry, "tank part");
                }
                made
            }
            Built::Pickup => {
                let alive = |object: &&Object| !object.gone && matches!(object.kind, Kind::Pickup(_));
                let room = self.sim.objects.iter().filter(alive).count() < PICKUP_POOL;
                let made = room
                    .then(|| create::pickup(PickupType::from(entry.kind), tables))
                    .flatten();
                if room && made.is_none() {
                    self.warn_of_unbuilt(machine, entry, "pickup type");
                }
                made
            }
            Built::LaidShot => {
                let owner = self
                    .machine_at(machine)
                    .map_or(Player::new(0), |record| record.owner);
                let number = ProjectileNumber::new(entry.kind).filter(|number| {
                    matches!(
                        Projectile::from(*number),
                        Projectile::HiddenMine | Projectile::Bomb
                    )
                });
                if number.is_none() {
                    self.warn_of_unbuilt(machine, entry, "projectile");
                }
                let laid = number.and_then(|number| self.lay_shot(number, owner, None, tables));
                if let Some(laid) = laid {
                    self.change_shot(laid.index(), |shot| shot.hung = false);
                }
                return laid.is_some_and(|laid| self.send_out(laid, machine, tables.trig));
            }
            Built::Nothing => {
                self.warn_of_unbuilt(machine, entry, "part-o-matic entry class");
                None
            }
        };
        let Some(number) = made.and_then(|object| self.add(object, tables.trig)) else {
            return false;
        };
        let object = &mut self.sim.objects[number.index()];
        if matches!(object.kind, Kind::Part(part) if part.kind() != PartKind::Wheels) {
            object.marks.bits.insert(PartBits::STEER_WAIT);
            object.marks.steer_wait = NEVER_STEERS;
        }
        self.send_out(number, machine, tables.trig)
    }

    /// Warns, once in the level for each machine and entry, that the entry of the
    /// part-o-matic at `machine` names a `what` it cannot build: the id is the entry's class
    /// for a class with no maker and its kind otherwise.
    fn warn_of_unbuilt(&self, machine: usize, entry: Entry, what: &'static str) {
        let id = if matches!(Built::of(entry.class), Built::Nothing) {
            entry.class
        } else {
            entry.kind
        };
        let record = self.machine_at(machine);
        tt_formats::unknown_id!(
            tt_formats::report::Scope::Level,
            wanted what,
            id,
            key = (machine, entry.class, entry.kind, entry.number),
            stage = "part-o-matic build",
            machine,
            owner = ?record.map(|record| record.owner),
            class = entry.class,
            kind = entry.kind,
            number = entry.number
        );
    }

    /// Puts the object `made` out of the funnel of the part-o-matic at `machine` with
    /// [`Sample::BUILT`], the end of a build that made it.
    fn send_out(&mut self, made: ObjectNumber, machine: usize, trig: &TrigTable) -> bool {
        self.throw_out(made.index(), machine, trig);
        self.play_placed(Sample::BUILT, machine);
        true
    }

    /// Puts the object at `index` out of the funnel of the part-o-matic at `machine`,
    /// when the funnel is a live object.
    ///
    /// It is placed level, past the front of the funnel and a map point below its top, and
    /// raised 2 map points at a time while it touches anything, at most once for each object
    /// in the world. It goes out at half a map point a step, straight or a twelfth of a turn
    /// to either side; the original draws and drops one random number before the one that
    /// picks. Twelve puffs of [`Smoke::Slow`] follow, scattered about it.
    fn throw_out(&mut self, index: usize, machine: usize, trig: &TrigTable) {
        let funnel = self.machine_at(machine).and_then(|record| record.funnel);
        let Some(funnel) = funnel.filter(|funnel| self.is_live(*funnel)) else {
            return;
        };
        let (funnel, object) = (&self.sim.objects[funnel.index()], &self.sim.objects[index]);
        let reach = funnel.bounds.highest[2].0.wrapping_sub(object.bounds.lowest[2].0);
        let reach = reach.wrapping_add(PAST_THE_FRONT);
        let [at_x, at_y, at_z] = funnel.world.translation();
        let [across, _, along] = funnel.world.rows().map(|row| row[2]);
        let y = at_y
            .wrapping_sub(object.bounds.highest[1].0)
            .wrapping_sub(BELOW_THE_TOP)
            .wrapping_add(funnel.bounds.highest[1].0);
        let mut pose = Pose {
            position: [
                Fixed(float_term(across, reach).wrapping_add(at_x)),
                Fixed(y),
                Fixed(float_term(along, reach).wrapping_add(at_z)),
            ],
            turn: Turn {
                x: 0,
                y: 0,
                z: 0,
                ..object.pose.turn
            },
        };
        let heading = funnel.pose.turn.y;
        self.place(index, pose, trig);
        for _ in 0..self.sim.objects.len() {
            if self.look(index, trig).is_none() {
                break;
            }
            pose.position[1].0 = pose.position[1].0.wrapping_add(RISE);
            self.place(index, pose, trig);
        }

        self.sim.random.draw();
        let side = match self.sim.random.below(3) {
            0 => -TWELFTH,
            1 => 0,
            _ => TWELFTH,
        };
        let angle = (side & i16::ANGLE_MASK).wrapping_add(heading);
        let (x, z) = turned_about_y((0, SPEED_OUT), angle, trig);
        self.sim.objects[index].velocity = [x, 0, z].map(Fixed);
        let at = self.sim.objects[index].world.translation();
        for _ in 0..EFFECTS {
            let Some(smoke) = self.make_smoke(Smoke::Slow) else {
                continue;
            };
            let mut near = |middle: i32, spread: u32| {
                let off = i32::try_from(self.sim.random.below(spread)).unwrap_or(0);
                middle
                    .wrapping_add(off)
                    .wrapping_sub(i32::try_from(spread / 2).unwrap_or(0))
            };
            let position = at.map(|part| near(part, PLACE_SPREAD));
            let velocity = [x, 0, z].map(|part| near(part, SPEED_SPREAD));
            self.send_effect(smoke, position, velocity);
        }
    }

    /// Turns the ring and the hopper of a part-o-matic opposite ways, by 8 times the speed
    /// plus 6 a step.
    fn turn_pieces(&mut self, record: &Machine, trig: &TrigTable) {
        let by = 8 * i16::from(record.speed) + 6;
        for (piece, by) in [(record.ring, by), (record.hopper, -by)] {
            let Some(piece) = piece.filter(|piece| self.is_live(*piece)) else {
                continue;
            };
            let mut turn = self.sim.objects[piece.index()].pose.turn;
            turn.y = turn.y.wrapping_add(by) & i16::ANGLE_MASK;
            self.turn(piece.index(), turn, trig);
        }
    }

    /// The answer of a part-o-matic to a hit, with it first in `hit`, by the kind of its
    /// piece that was touched: the hopper, the ring, or the bounce for any other.
    pub(super) fn machine_hit(&mut self, hit: Hit, tables: &Tables<'_>) {
        match MachineHit::of(self.kind_of(hit.part_a)) {
            MachineHit::Hopper => self.hopper_hit(hit, tables),
            MachineHit::Ring => self.ring_hit(hit, tables.trig),
            MachineHit::Bounce => self.bounce(hit, tables.trig),
        }
    }

    /// What the hopper does with the other object of `hit`, by its kind: a part, a boulder, a
    /// sheep or a crate drops the pointer's object and is recycled, a pickup is used, the
    /// top piece of a turret goes in, and anything else bounces.
    fn hopper_hit(&mut self, hit: Hit, tables: &Tables<'_>) {
        match HopperHit::of(self.kind_of(hit.b)) {
            HopperHit::Recycle => {
                self.drop_pointed();
                self.recycle(hit.a, hit.b, tables);
            }
            HopperHit::Pickup => self.drop_in(hit.a, hit.b, tables.trig),
            HopperHit::TurretTop => self.take_top(hit.a, hit.b, tables),
            HopperHit::Bounce => self.bounce(hit, tables.trig),
        }
    }

    /// A turret's top piece in the hopper of the part-o-matic at `machine`. The last top
    /// piece made is swallowed in its place, with [`Sample::SHEEP_BAA`], the piece at `index`
    /// is shown going in, and the last turret holder still live is freed. The original frees
    /// the swallowed piece a second time, which is left out.
    fn take_top(&mut self, machine: usize, index: usize, tables: &Tables<'_>) {
        let Some(top) = self.turret_top() else {
            return;
        };
        let going_in = (self.sim.objects[index].type_number, self.sim.objects[index].world);
        self.play(Sample::SHEEP_BAA, top);
        self.swallow(machine, top, tables);
        if let (Some(model), world) = going_in {
            self.going_in(machine, model.get(), world);
        }
        let holder = |object: &Object| !object.gone && matches!(object.kind, Kind::TurretHolder(_));
        if let Some(holder) = self.sim.objects.iter().rposition(holder) {
            self.free(holder, tables);
        }
    }

    /// What the object at `index` adds to the stock of a machine of era `era`. For a boulder
    /// or sheep a gate trigger has marked, the original adds part of the object's own memory
    /// address; that is left out.
    fn scrap(&self, index: usize, era: EraNumber, tables: &Tables<'_>) -> Scrap {
        match self.sim.objects[index].kind {
            Kind::Part(part) if self.era_of(part, tables) == era.raw() => Scrap::OwnEra,
            Kind::Part(_) | Kind::Boulder(Boulder { number: 0, .. }) => Scrap::Whole,
            Kind::Sheep(_) => Scrap::Sheep,
            Kind::Boulder(Boulder { number: 1, .. }) | Kind::Crate => Scrap::Rich,
            _ => Scrap::Nothing,
        }
    }

    /// Recycles the object at `index` in the part-o-matic at `machine`: it is swallowed
    /// ([`World::swallow`]) and shown going in.
    fn recycle(&mut self, machine: usize, index: usize, tables: &Tables<'_>) {
        let going_in = (self.sim.objects[index].type_number, self.sim.objects[index].world);
        self.swallow(machine, index, tables);
        if let (Some(model), world) = going_in {
            self.going_in(machine, model.get(), world);
        }
    }

    /// The part-o-matic at `machine` swallows the object at `index`, which is freed at once.
    /// A sheep plays [`Sample::SHEEP_BAA`]. The hopper gulps, and the stock gains the
    /// object's worth, wrapping at 16 bits; the keyboard player's panel is told the stock.
    pub(super) fn swallow(&mut self, machine: usize, index: usize, tables: &Tables<'_>) {
        let Some(record) = self.machine_at(machine) else {
            return;
        };
        if matches!(self.sim.objects[index].kind, Kind::Sheep(_)) {
            self.play_placed(Sample::SHEEP_BAA, machine);
        }
        let worth = self.scrap(index, record.era, tables).value();
        self.free(index, tables);
        if let Some(hopper) = record.hopper {
            self.start_material(hopper.index(), MaterialNumber::SWALLOWS);
        }
        let stock = record.stock.wrapping_add(worth);
        self.change_machine(machine, |record| record.stock = stock);
        if record.owner == LOCAL_PLAYER {
            self.tell_panel(PanelCall::Stock(stock));
        }
    }

    /// The effect of an object going into the part-o-matic at `machine`: the object's model
    /// where it was, shrinking to 0.8 a step for 10 steps and moving a tenth of the way to
    /// the machine each step, with the sound of [`Routine::GoesIn`] when it is freed.
    fn going_in(&mut self, machine: usize, model: u16, world: Matrix) {
        const SHRINKS: i32 = 52_428;
        const LIFE: u16 = 10;
        const STEP: f64 = 0.1;
        let Some(made) = self.make_growing(model, Fixed::ONE.0, SHRINKS, LIFE, 0) else {
            return;
        };
        let to = self.sim.objects[machine].world.translation();
        let from = world.translation();
        #[expect(
            clippy::cast_precision_loss,
            reason = "the difference is rounded to single precision"
        )]
        let velocity =
            [0, 1, 2].map(|axis| rounded(f64::from(to[axis].wrapping_sub(from[axis]) as f32) * STEP));
        self.change_effect(made, |effect| {
            effect.matrix = world;
            effect.velocity = velocity;
            effect.when_freed = Some(Routine::GoesIn);
        });
    }

    /// Starts the frenzy of the part-o-matic at `machine`: every sheep is thrown off the
    /// ring, and the machine runs at [`Machine::FRENZY_SPEED`] for
    /// [`Machine::FRENZY_STEPS`] steps.
    pub(super) fn start_frenzy(&mut self, machine: usize, trig: &TrigTable) {
        if let Some(ring) = self.machine_at(machine).and_then(|record| record.ring) {
            self.throw_all(ring.index(), trig);
        }
        self.change_machine(machine, |record| {
            record.speed = Machine::FRENZY_SPEED;
            record.count = Machine::FRENZY_STEPS;
            record.bits.insert(MachineBits::FRENZY);
        });
    }
}

/// The end of a part-o-matic's frenzy and the decay of its speed after it. When the
/// frenzy's count runs out the frenzy ends, and every [`DECAY_STEPS`] steps after that the
/// speed drops by 1 while it is above the number of sheep on the ring or at least
/// [`FASTEST_KEPT`]. Once it stops dropping, nothing decays again until the next frenzy.
fn decay(record: &mut Machine) {
    if record.count == 0 {
        return;
    }
    record.count -= 1;
    if record.count != 0 {
        return;
    }
    if record.in_frenzy() {
        record.bits.remove(MachineBits::FRENZY);
        record.count = DECAY_STEPS;
    } else if record.speed > record.sheep || record.speed >= FASTEST_KEPT {
        record.speed -= 1;
        record.count = DECAY_STEPS;
    }
}
