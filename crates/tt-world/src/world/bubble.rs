//! The bubble the triggers close an object in and let it out of: a holder with the object
//! and a turning bubble model as its children.

use tt_formats::Fixed;
use tt_formats::objects::ObjectClass;
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, length};

use super::{Tables, World};
use crate::chrome::ChromeAnimation;
use crate::create;
use crate::material::MaterialNumber;
use crate::object::{Bounds, BubbleHolder, Flags, HitBits, Kind, Object, ObjectNumber, Pose, Reaches, Side};

/// The bubble holders in use at the most.
const HOLDERS: usize = 16;

/// The weight of a bubble's holder.
const HOLDER_WEIGHT: i32 = Fixed::ONE.0;

/// What each half of the held object's box and the length they make gain: half a map
/// point.
const MARGIN: i32 = Fixed::ONE.0 / 2;

/// What the bubble's y angle gains each step.
const TURNING: i16 = 193;

impl World {
    /// Closes the object at `index` in a bubble, as
    /// [`TriggerAction::CloseObject`](tt_formats::level::TriggerAction::CloseObject) does to an
    /// object of a kind with no routine of its own. While inside, the object can be neither
    /// harmed nor touched; the holder remembers whether it could be before.
    ///
    /// When 16 holders are already in use, the bubble's model is made and left on its own
    /// with nothing in it. The bubble is a cube sized from the object's box ([`half_side`]),
    /// and for a half side of 1 to 10 whole map points it takes the material animation that
    /// shows it at that size. An object already in a bubble is moved into a new one and the
    /// old holder stays. The original leaves the object linked in its old parent's list;
    /// here it is taken out of it.
    pub(super) fn close_in_bubble(&mut self, index: usize, tables: &Tables<'_>) {
        let trig = tables.trig;
        let Some(held) = ObjectNumber::new(index) else {
            return;
        };
        let Some(bubble) = self.make_bubble(tables) else {
            return;
        };
        let in_use = |object: &&Object| !object.gone && matches!(object.kind, Kind::BubbleHolder(_));
        if self.sim.objects.iter().filter(in_use).count() >= HOLDERS {
            return;
        }
        let object = &self.sim.objects[index];
        let record = BubbleHolder {
            held: Some(held),
            bubble: Some(bubble),
            was_invulnerable: object.flags.contains(Flags::INVULNERABLE),
            was_touchable: object.flags.contains(Flags::HITS),
        };
        let lowest = object.bounds.lowest[1].0;
        let [x, y, z] = object.world.translation();
        let half = half_side(&object.model_bounds);
        let bounds = Bounds {
            lowest: [Fixed(half.wrapping_neg()); 3],
            highest: [Fixed(half); 3],
        };
        let flags = (Flags::NEW
            - Flags::GROUND_TESTED
            - Flags::HELD_IN_MAP
            - Flags::TILTS
            - Flags::DRAGGED
            - Flags::STOPS_WHEN_SLOW)
            | Flags::NO_SLOPE_PUSH
            | Flags::ANCHORED
            | Flags::MOVED_ON_CHANGE
            | Flags::NO_GRAVITY;
        let pose = Pose {
            position: [x, y.wrapping_add(lowest), z].map(Fixed),
            ..Pose::NEW
        };
        let mut holder = Object {
            flags,
            hit_bits: HitBits::BY_POINT,
            side: Side::Nobody,
            weight: Fixed(HOLDER_WEIGHT),
            bounds,
            model_bounds: bounds,
            ..Object::new(Kind::BubbleHolder(record), pose)
        };
        holder.lift();
        let Some(holder) = self.add(holder, trig) else {
            return;
        };

        self.sim.objects[index].flags.insert(Flags::INVULNERABLE);
        self.unlink(index);
        self.attach(held, holder);
        self.sim.objects[index].flags.remove(Flags::HITS);
        self.attach(bubble, holder);
        let within = Pose {
            position: [Fixed::ZERO, Fixed(lowest.wrapping_neg()), Fixed::ZERO],
            ..self.sim.objects[index].pose
        };
        self.pose(index, within, trig);
        let model = &mut self.sim.objects[bubble.index()];
        model.bounds = bounds;
        model.model_bounds = bounds;
        model.reaches = Reaches::of(&bounds);
        let reaches = model.reaches;
        if let Some(held) = MaterialNumber::held_at(half >> Fixed::FRACTION_BITS) {
            model.material.start(held);
        }
        let holder_object = &mut self.sim.objects[holder.index()];
        holder_object.bounds = bounds;
        holder_object.model_bounds = bounds;
        holder_object.reaches = reaches;
        self.place(holder.index(), pose, trig);
    }

    /// Makes the bubble's model: on nobody's side, anchored, on the ground and drawn
    /// see-through, with the chrome spread over it.
    fn make_bubble(&mut self, tables: &Tables<'_>) -> Option<ObjectNumber> {
        let number = ObjectClass::Bubble.type_number(0, 0)?;
        let bounds = create::bounds_of(tables, number)?;
        let mut bubble = Object {
            type_number: Some(number),
            model: Some(number),
            flags: (Flags::NEW - Flags::GROUND_TESTED - Flags::HELD_IN_MAP - Flags::TILTS) | Flags::ANCHORED,
            side: Side::Nobody,
            bounds,
            model_bounds: bounds,
            aloft: false,
            ..Object::new(Kind::Bubble { touched: false }, Pose::NEW)
        };
        create::weigh(&mut bubble, tables);
        let made = self.add(bubble, tables.trig)?;
        self.start_chrome(made.index(), ChromeAnimation::Spread, tables);
        Some(made)
    }

    /// Lets the object at `index` out of its bubble, as
    /// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject) does to an
    /// object of a kind with no routine of its own. Does nothing unless the object's parent
    /// is a live bubble holder.
    ///
    /// The object is put down where the holder stands, with no parent, and can be harmed
    /// and touched again if it could before. The holder and the bubble are destroyed.
    pub(super) fn let_out_of_bubble(&mut self, index: usize, trig: &TrigTable) {
        let parent = self.sim.objects[index].parent.map(ObjectNumber::index);
        let Some(holder) = parent.filter(|parent| !self.sim.objects[*parent].gone) else {
            return;
        };
        let Kind::BubbleHolder(record) = self.sim.objects[holder].kind else {
            return;
        };
        let [x, y, z] = self.sim.objects[holder].world.translation();
        if let Some(held) = record.held.map(ObjectNumber::index) {
            let object = &self.sim.objects[held];
            let pose = Pose {
                position: [x, y.wrapping_sub(object.bounds.lowest[1].0), z].map(Fixed),
                ..object.pose
            };
            self.unlink(held);
            self.place(held, pose, trig);
            let flags = &mut self.sim.objects[held].flags;
            flags.set(Flags::INVULNERABLE, record.was_invulnerable);
            flags.set(Flags::HITS, record.was_touchable);
        }
        self.sim.objects[holder].kind = Kind::BubbleHolder(BubbleHolder { held: None, ..record });
        self.sim.objects[holder].flags.insert(Flags::DESTROYED);
        if let Some(bubble) = record.bubble {
            self.sim.objects[bubble.index()].flags.insert(Flags::DESTROYED);
        }
    }

    /// The step of the bubble's model at `index`: it turns about y, and on a step that finds
    /// its holder [`Flags::TOUCHED`] it is drawn with the other see-through fill and the
    /// holder's flag is cleared.
    pub(super) fn step_bubble(&mut self, index: usize, trig: &TrigTable) {
        let turn = self.sim.objects[index].pose.turn;
        let turn = Turn {
            y: turn.y.wrapping_add(TURNING),
            ..turn
        };
        self.turn(index, turn, trig);
        let parent = self.sim.objects[index].parent.map(ObjectNumber::index);
        let holder = parent.filter(|parent| !self.sim.objects[*parent].gone);
        let touched = holder.is_some_and(|holder| self.sim.objects[holder].flags.contains(Flags::TOUCHED));
        if let Some(holder) = holder.filter(|_| touched) {
            self.sim.objects[holder].flags.remove(Flags::TOUCHED);
        }
        self.sim.objects[index].kind = Kind::Bubble { touched };
    }
}

/// The half side of the bubble round an object whose box is `held`: the length of its
/// three half sizes, each half a map point larger, plus another half map point. The x and
/// z half sizes are the farther end from 0. The y one is the highest y less the size of
/// the lowest.
fn half_side(held: &Bounds) -> i32 {
    let farther = |lowest: Fixed, highest: Fixed| {
        let low = lowest.0.wrapping_abs();
        if highest.0 <= low { low } else { highest.0 }
    };
    let across = farther(held.lowest[0], held.highest[0]);
    let up = held.highest[1]
        .0
        .wrapping_sub(held.lowest[1].0.wrapping_abs())
        .wrapping_abs();
    let along = farther(held.lowest[2], held.highest[2]);
    let sizes = [across, up, along].map(|size| size.wrapping_add(MARGIN));
    length(sizes).wrapping_add(MARGIN)
}
