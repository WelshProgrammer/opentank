//! The pointer: the marker and the range ring its set-up makes before a level is read,
//! the marker's own step, and the pointer's step.

mod act;

use tt_formats::Fixed;
use tt_formats::objects::ObjectClass;
use tt_formats::trig::TrigTable;
use tt_maths::{Matrix, Turn, TurnOrder, TurnUnits as _, float_term};

use super::{LOCAL_PLAYER, Tables, World, turned_about_y};
use crate::animation::{AnimationNumber, shared};
use crate::drawing::GLOW_LIT;
use crate::effect::{Effect, EffectFlags, EffectNumber, Model, Sort, model};
use crate::local::input::Buttons;
use crate::object::{Flags, Kind, MarkerColour, Object, TeamColour};
use crate::shade::ShadeTable;
use crate::sound::Sample;

/// How many effects the range ring is made of.
pub(super) const RING: usize = 40;

/// What every marker's spin gains a step, and what it loses once it is above that.
const SPIN_STEP: u16 = 255;

/// The scale and the turn a step of a marker of `kind` has, with `sine` the sine of the
/// spin: kinds 0 to 5 beat between half and full size, 6 and 7 between three quarters and
/// one and a quarter, and any other kind stays at full size and does not turn.
fn beat(kind: u8, sine: i32) -> (i32, i16) {
    let swell = (sine >> 1).wrapping_abs();
    match kind {
        0..=5 => (32_768 + swell, 136),
        6 | 7 => (49_152 + swell, 113),
        _ => (65_536, 0),
    }
}

/// The pointer's state.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(super) struct Pointer {
    /// The marker's effect.
    pub(super) marker: Option<EffectNumber>,
    /// The effects of the range ring.
    pub(super) ring: Vec<EffectNumber>,
    /// The spin every marker shares, a 16-bit value.
    spin: u16,
    /// The marked object, as its place in the world's list.
    pub(super) marked: Option<usize>,
    /// The marker's animation wanted and the one last started.
    wanted: AnimationNumber,
    started: AnimationNumber,
    /// Whether the marker shows, and whether it did a step ago.
    shown: bool,
    was_shown: bool,
    /// The marker's colour.
    colour: MarkerColour,
    /// Whether a click's flash runs, and its colour, 0 to 11.
    flashing: bool,
    flash: u8,
    /// The range ring's ambient level, the tank it is laid about, its turn and the angle
    /// of its breathing in and out.
    level: i8,
    pub(super) kept: Option<usize>,
    pub(super) turn: u16,
    pub(super) breath: u16,
    /// The object the crane was over on the step before.
    pub(super) was_over: Option<usize>,
    /// The object the marker was placed over, until the frame takes it.
    pub(super) named: Option<usize>,
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            marker: None,
            ring: Vec::new(),
            spin: 0,
            marked: None,
            wanted: shared::POINTER_MARKER,
            started: shared::POINTER_MARKER,
            shown: false,
            was_shown: false,
            colour: MarkerColour::Green,
            flashing: false,
            flash: 0,
            level: RING_OUT,
            kept: None,
            turn: 0,
            breath: 0,
            was_over: None,
            named: None,
        }
    }
}

impl World {
    /// The pointer's set-up, run before the level is read so these are the level's oldest
    /// effects: the marker, of kind 0 and hidden, and the 40 effects of the range ring.
    pub(super) fn set_up_pointer(&mut self) {
        self.local.pointer.marker = self.make_marker(0);
        self.change_marker(|marker| marker.hidden = true);
        self.local.pointer.ring = (0..RING).filter_map(|_| self.make_ring_piece()).collect();
    }

    /// The pointer's marker, with the model of kind `n`, starting
    /// [`shared::POINTER_MARKER`].
    fn make_marker(&mut self, n: u8) -> Option<EffectNumber> {
        let sort = Sort::Marker {
            kind: n,
            angles: [0; 3],
        };
        let flags = EffectFlags::NO_GRAVITY | EffectFlags::KEPT_OUT_OF_VIEW;
        let marker = self.make_effect(sort, u16::from(n), flags, None)?;
        self.change_effect(marker, |effect| effect.animate(shared::POINTER_MARKER));
        Some(marker)
    }

    /// One effect of the range ring: a [`model::RING`] that lasts, kept out of view,
    /// neither falling nor dragged, drawn [`GLOW_LIT`] with no shadow, and hidden.
    fn make_ring_piece(&mut self) -> Option<EffectNumber> {
        let piece = self.make_model(model::RING, Model::LASTS, None)?;
        self.change_effect(piece, |effect| {
            effect.flags = EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG | EffectFlags::KEPT_OUT_OF_VIEW;
            effect.drawing = GLOW_LIT;
            effect.no_shadow = true;
            effect.hidden = true;
        });
        Some(piece)
    }

    /// Changes the pointer's marker, when it was made.
    pub(super) fn change_marker(&mut self, change: impl FnOnce(&mut Effect)) {
        if let Some(marker) = self.local.pointer.marker {
            self.change_effect(marker, change);
        }
    }

    /// The step of a marker of `kind` with `angles` about x, y and z. It pulses in size and
    /// turns about y with the spin all markers share, which moves on by [`SPIN_STEP`] for
    /// each marker stepped. A hidden marker keeps its old matrix.
    pub(super) fn step_marker(
        &mut self,
        number: EffectNumber,
        (kind, angles): (u8, [i16; 3]),
        trig: &TrigTable,
    ) {
        let spin = self.local.pointer.spin;
        let (scale, turn) = beat(kind, trig.sin(usize::from(spin & u16::ANGLE_MASK)).0);
        let gained = spin.wrapping_add(SPIN_STEP);
        self.local.pointer.spin = if gained > u16::HALF_TURN {
            gained - u16::HALF_TURN
        } else {
            gained
        };
        let [x, y, z] = angles;
        let y = y.wrapping_add(turn);
        let turned = Turn {
            order: TurnOrder::Xyz,
            x,
            y,
            z,
        };
        let sized = Matrix::new([[scale, 0, 0, 0], [0, scale, 0, 0], [0, 0, scale, 0]]);
        self.change_effect(number, |effect| {
            effect.sort = Sort::Marker {
                kind,
                angles: [x, y, z],
            };
            if !effect.hidden {
                let position = effect.position();
                effect.matrix = sized
                    .turn_product(&turned.matrix(trig))
                    .with_translation(position);
            }
        });
    }
}

/// The model animations the pointer's step gives the marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Sign {
    /// Over one of the player's own tanks.
    OwnTank,
    /// Over ground the chosen tanks can be sent to.
    Ground,
    /// Over something the chosen tanks get no order for.
    NoOrder,
    /// Over a target.
    Target,
    /// Over an object tanks load, whose start plays [`Sample::LOAD_SIGN`].
    Load,
}

impl Sign {
    /// The animation the sign starts on the marker.
    fn number(self) -> AnimationNumber {
        match self {
            Self::OwnTank => shared::SIGN_OWN_TANK,
            Self::Ground => shared::SIGN_GROUND,
            Self::NoOrder => shared::SIGN_NO_ORDER,
            Self::Target => shared::SIGN_TARGET,
            Self::Load => shared::SIGN_LOAD,
        }
    }

    /// The colour the pointer sets with the animation: red for no order and a target, and
    /// green otherwise.
    fn colour(self) -> MarkerColour {
        match self {
            Self::OwnTank | Self::Ground | Self::Load => MarkerColour::Green,
            Self::NoOrder | Self::Target => MarkerColour::Red,
        }
    }
}

/// The last colour of a click's flash.
const LAST_FLASH: u8 = 11;

/// The shade a marked object is given again each step.
const MARKED_ROW: ShadeTable = ShadeTable::Plain;

/// The steps a marked object pulses for.
const MARKED_PULSE: u8 = 20;

/// What the marker stands above an object that is no tank by, and a ring's effect above
/// the ground.
const ABOVE: i32 = 32_768;

/// The range ring's ambient level over a tank, and the level at which it is hidden.
const RING_LIT: i8 = 8;
const RING_OUT: i8 = -16;

/// What the ring's turn gains for each effect, a fortieth of a turn rounded down, what it
/// gains again each step, and what its breathing gains each step.
const RING_STEP: u16 = 102;
const RING_TURN: u16 = 250;
const RING_BREATH: u16 = 125;

/// The words of a tank's ranges count 256ths of a map point.
const RANGE_UNIT: i32 = 256;

/// The x, y and z of a position.
const X: usize = 0;
const Y: usize = 1;
const Z: usize = 2;

/// The kinds the pointer never finds under the crane: a projectile, the crane's magnet,
/// flyer and carrier, and a drop of liquid.
const NEVER_UNDER: [ObjectClass; 5] = [
    ObjectClass::Projectile,
    ObjectClass::Magnet,
    ObjectClass::Flyer,
    ObjectClass::Carrier,
    ObjectClass::Drop,
];

/// What the keyboard player's flyer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Under {
    /// The object at this place in the world's list.
    Object(usize),
    /// The terrain sprite at this place in the world's list.
    Sprite(usize),
    /// Open ground.
    Ground,
}

impl World {
    /// The pointer's step, run once a step after the camera, with `buttons` the step's
    /// buttons:
    ///
    /// 1. a marked object that was freed is forgotten, and a live one is shaded plain again
    ///    and pulses;
    /// 2. while the keyboard player has a flyer, the marker moves half way to what the
    ///    flyer is over, a marked object it has left is unmarked, and what is under it and
    ///    the buttons choose tanks, give orders and set the marker; then the objects'
    ///    marker animations step;
    /// 3. the range ring steps.
    ///
    /// Along the way the panel's picture window follows what the crane is over.
    pub fn step_pointer(&mut self, buttons: Buttons, tables: &Tables<'_>) {
        self.keep_marked();
        let flyer = self.sim.objects.iter().position(|object| {
            object.kind == Kind::Flyer && object.owner == Some(LOCAL_PLAYER) && !object.gone
        });
        if let Some(flyer) = flyer {
            let under = self.under(flyer);
            self.place_marker(flyer, under);
            if self
                .local
                .pointer
                .marked
                .is_some_and(|marked| under != Under::Object(marked))
            {
                self.unmark();
            }
            self.point_at(flyer, under, buttons);
            self.show_marker(flyer);
            for object in &mut self.sim.objects {
                object.marker.step();
            }
        }
        self.step_ring(tables.trig);
    }

    /// What the marked object gets at the start of the pointer's step.
    fn keep_marked(&mut self) {
        let Some(marked) = self.local.pointer.marked else {
            return;
        };
        if self.sim.objects.get(marked).is_none_or(|object| object.gone) {
            self.unmark();
            return;
        }
        self.shade(marked, MARKED_ROW);
        self.pulse_unless_running(marked, MARKED_PULSE);
    }

    /// The marked object takes the plain shade table on its tree and is forgotten, and
    /// the marker on the radar dish of another player's tank ends.
    fn unmark(&mut self) {
        if let Some(marked) = self
            .local
            .pointer
            .marked
            .take()
            .filter(|marked| *marked < self.sim.objects.len())
        {
            self.shade(marked, ShadeTable::Plain);
            let object = &self.sim.objects[marked];
            let theirs = object.owner.is_some_and(|owner| owner != LOCAL_PLAYER);
            if object.kind == Kind::Tank && theirs {
                self.unmark_radar(marked);
            }
        }
    }

    /// Any other marked object is unmarked, and `object` takes shade table `table` on its
    /// tree and is the marked one.
    fn mark(&mut self, object: usize, table: ShadeTable) {
        if self.local.pointer.marked.is_some_and(|marked| marked != object) {
            self.unmark();
        }
        self.shade(object, table);
        self.local.pointer.marked = Some(object);
    }

    /// What the object at `flyer` is over: the nearest object that counts,
    /// unless a terrain sprite is nearer, and with neither the ground.
    ///
    /// An object counts when it [`Flags::HITS`], is not among `NEVER_UNDER`, has no parent
    /// or sits on a part-o-matic, and lies within its reach plus the flyer's, the two
    /// added as squares. A sprite counts when it is on a map point under the flyer's box
    /// and within the flyer's reach. An object wins a tie with a sprite.
    pub(super) fn under(&self, flyer: usize) -> Under {
        let [x, _, z] = self.sim.objects[flyer].world.translation();
        let square = |value: i32| float_term(value, value);
        let distance =
            |[ox, _, oz]: [i32; 3]| square(ox.wrapping_sub(x)).wrapping_add(square(oz.wrapping_sub(z)));
        let reach = square(self.sim.objects[flyer].reaches.across.0);
        let counts = |object: &Object| {
            let parent = object
                .parent
                .map(|parent| self.sim.objects[parent.index()].kind.class());
            !object.gone
                && object.flags.contains(Flags::HITS)
                && !NEVER_UNDER.contains(&object.kind.class())
                && parent.is_none_or(|kind| kind == ObjectClass::Machine)
        };
        let object = self
            .sim
            .objects
            .iter()
            .enumerate()
            .filter(|(_, object)| counts(object))
            .map(|(index, object)| (distance(object.world.translation()), index, object))
            .filter(|(d, _, object)| *d < square(object.reaches.across.0).wrapping_add(reach))
            .min_by_key(|(d, index, _)| (*d, *index))
            .map(|(d, index, _)| (d, index));
        let sprite = self.sprite_under(flyer, reach, &distance);
        match (object, sprite) {
            (Some((d, index)), Some((nearer, _))) if d <= nearer => Under::Object(index),
            (_, Some((_, sprite))) => Under::Sprite(sprite),
            (Some((_, index)), None) => Under::Object(index),
            (None, None) => Under::Ground,
        }
    }

    /// The nearest terrain sprite on a map point under the flyer's box, with its distance.
    fn sprite_under(
        &self,
        flyer: usize,
        reach: i32,
        distance: &impl Fn([i32; 3]) -> i32,
    ) -> Option<(i32, usize)> {
        const LAST_POINT: i32 = 128;
        let flyer = &self.sim.objects[flyer];
        let [x, _, z] = flyer.world.translation();
        let span = |at: i32, axis: usize| {
            let point = |edge: Fixed| at.wrapping_add(edge.0) / Fixed::ONE.0;
            point(flyer.bounds.lowest[axis])..=point(flyer.bounds.highest[axis]).min(LAST_POINT)
        };
        let (across, along) = (span(x, X), span(z, Z));
        self.sim
            .sprites
            .iter()
            .enumerate()
            .filter(|(_, sprite)| sprite.in_use())
            .filter(|(_, sprite)| {
                let (px, pz) = sprite.point();
                across.contains(&i32::from(px)) && along.contains(&i32::from(pz))
            })
            .filter_map(|(index, sprite)| {
                let record = self.sim.effects.get(sprite.record()?)?;
                Some((distance(record.position()), index))
            })
            .filter(|(d, _)| *d < reach)
            .min_by_key(|found| *found)
    }

    /// The marker moves half way to its target, rounding down.
    ///
    /// Over open ground the target is the ground under the flyer. Over a tank it is the
    /// top of its last part, and over any other object half a map point above its top.
    /// Over a terrain sprite it is the sprite at its top height. An object the marker goes
    /// over is kept for the frame's name.
    fn place_marker(&mut self, flyer: usize, under: Under) {
        let top = |object: &Object| object.world.translation()[Y].wrapping_add(object.bounds.highest[Y].0);
        let target = match under {
            Under::Ground => {
                let [x, _, z] = self.sim.objects[flyer].world.translation();
                [
                    x,
                    self.sim.map.ground_under_shadow(Fixed(x), Fixed(z)).height.0,
                    z,
                ]
            }
            Under::Object(index) => {
                self.local.pointer.named = Some(index);
                let object = &self.sim.objects[index];
                let [x, _, z] = object.world.translation();
                let last_part = object.parts().last().map(|part| &self.sim.objects[part.index()]);
                let y = match (object.kind, last_part) {
                    (Kind::Tank, Some(part)) => top(part),
                    _ => top(object).wrapping_add(ABOVE),
                };
                [x, y, z]
            }
            Under::Sprite(index) => {
                let sprite = &self.sim.sprites[index];
                let record = sprite.record().and_then(|record| self.sim.effects.get(record));
                let [x, _, z] = record.map_or([0; 3], Effect::position);
                [x, sprite.heights().1.0, z]
            }
        };
        self.change_marker(|marker| {
            let old = marker.position();
            marker.place(std::array::from_fn(|axis| {
                old[axis].wrapping_add(target[axis]).div_euclid(2)
            }));
        });
    }

    /// The position the pointer's step makes of what the flyer at `flyer` is
    /// over: an object's world position, the position of a terrain sprite's effect, or the
    /// flyer's x and z at the height of the ground under it.
    fn position_under(&self, flyer: usize, under: Under) -> [i32; 3] {
        match under {
            Under::Object(index) => self.sim.objects[index].world.translation(),
            Under::Sprite(index) => {
                let record = self.sim.sprites[index].record();
                let effect = record.and_then(|record| self.sim.effects.get(record));
                effect.map_or([0; 3], Effect::position)
            }
            Under::Ground => {
                let [x, _, z] = self.sim.objects[flyer].world.translation();
                [
                    x,
                    self.sim.map.ground_under_shadow(Fixed(x), Fixed(z)).height.0,
                    z,
                ]
            }
        }
    }

    /// Gives the marker the animation and the colour of `sign`, and says whether it
    /// shows.
    fn sign(&mut self, sign: Sign, shown: bool) {
        self.local.pointer.wanted = sign.number();
        self.local.pointer.colour = sign.colour();
        self.local.pointer.shown = shown;
    }

    /// Starts a new sign on the marker, which also sets the marker's kind, and plays
    /// [`Sample::LOAD_SIGN`] at the flyer as [`Sign::Load`] starts. A click's flash runs
    /// through its 11 colours, one a step, and the step after the last ends it and leaves
    /// the colour as it is. The marker then takes its colour, and is shown or hidden when
    /// that has changed since the last step.
    fn show_marker(&mut self, flyer: usize) {
        const FIRST_ANIMATION: u8 = 14;
        if self.local.pointer.wanted != self.local.pointer.started
            && self.local.pointer.wanted == Sign::Load.number()
        {
            self.play(Sample::LOAD_SIGN, flyer);
        }
        if self.local.pointer.flashing {
            if self.local.pointer.flash < LAST_FLASH {
                self.local.pointer.flash += 1;
                self.local.pointer.colour = MarkerColour::Flash(self.local.pointer.flash);
            } else {
                self.local.pointer.flash = 0;
                self.local.pointer.flashing = false;
            }
        }
        let Pointer {
            wanted,
            started,
            shown,
            was_shown,
            colour,
            ..
        } = self.local.pointer;
        self.change_marker(|marker| {
            if wanted != started {
                let [low, _] = wanted.get().to_le_bytes();
                if let Sort::Marker { kind, .. } = &mut marker.sort {
                    *kind = low.wrapping_sub(FIRST_ANIMATION);
                }
                marker.animate(wanted);
            }
            marker.colour = Some(TeamColour::Marker(colour));
            if shown != was_shown {
                marker.hidden = !shown;
            }
        });
        self.local.pointer.started = wanted;
        self.local.pointer.was_shown = shown;
    }

    /// The range ring's step.
    ///
    /// While the marked object is one of the keyboard player's tanks the ring is lit about
    /// it. Once it is not, the ring fades a level a step, and at [`RING_OUT`] it is hidden
    /// and the tank forgotten. A tank with no range hides the ring at once.
    ///
    /// The ring's 40 effects stand half a map point above the ground, between the tank's
    /// nearest and farthest ranges, and breathe in and out between them as the ring turns.
    /// A nearest range of 0 counts as the farthest.
    fn step_ring(&mut self, trig: &TrigTable) {
        let own_tank = |index: &usize| {
            let object = self.sim.objects.get(*index);
            object.is_some_and(|object| object.kind == Kind::Tank && object.owner == Some(LOCAL_PLAYER))
        };
        if let Some(tank) = self.local.pointer.marked.filter(own_tank) {
            self.local.pointer.level = RING_LIT;
            self.local.pointer.kept = Some(tank);
        } else if self.local.pointer.level > RING_OUT {
            self.local.pointer.level -= 1;
            if self.local.pointer.level == RING_OUT {
                self.local.pointer.kept = None;
            }
        }
        let kept = self
            .local
            .pointer
            .kept
            .filter(|tank| !self.sim.objects[*tank].gone);
        let ranges = kept.and_then(|tank| self.driver_at(tank).map(|driver| driver.ranges));
        if let (Some(tank), Some((nearest, farthest))) = (kept, ranges) {
            if farthest == 0 {
                self.local.pointer.level = RING_OUT;
            } else {
                let nearest = if nearest == 0 { farthest } else { nearest };
                let (r1, r2) = (i32::from(nearest) * RANGE_UNIT, i32::from(farthest) * RANGE_UNIT);
                self.lay_ring(tank, ((r2 + r1).div_euclid(2), (r2 - r1).div_euclid(2)), trig);
            }
        }
        let level = self.local.pointer.level;
        for piece in self.local.pointer.ring.clone() {
            self.change_effect(piece, |effect| {
                effect.ambient = level;
                effect.hidden = level == RING_OUT;
            });
        }
    }

    /// Lays the ring's 40 effects about the tank at `tank`, with `middle` the mean of its
    /// two ranges and `half` half their difference. The ground under an effect past the
    /// edge is read at the nearest place on the map.
    fn lay_ring(&mut self, tank: usize, (middle, half): (i32, i32), trig: &TrigTable) {
        let [x, _, z] = self.sim.objects[tank].world.translation();
        let last = |points: u8| (i32::from(points) - 1).max(0) * Fixed::ONE.0;
        let (last_x, last_z) = (last(self.sim.map.width()), last(self.sim.map.height()));
        for piece in self.local.pointer.ring.clone() {
            let breath = trig
                .sin(usize::from(self.local.pointer.breath & u16::ANGLE_MASK))
                .0;
            let radius = float_term(breath, half).wrapping_add(middle);
            let (dx, dz) = turned_about_y((0, radius), self.local.pointer.turn.cast_signed(), trig);
            let (px, pz) = (x.wrapping_add(dx), z.wrapping_add(dz));
            let ground = self
                .sim
                .map
                .ground_under_shadow(Fixed(px.clamp(0, last_x)), Fixed(pz.clamp(0, last_z)));
            self.change_effect(piece, |effect| {
                effect.place([px, ground.height.0.wrapping_add(ABOVE), pz]);
            });
            self.local.pointer.turn = self.local.pointer.turn.wrapping_add(RING_STEP);
        }
        self.local.pointer.turn = self.local.pointer.turn.wrapping_add(RING_TURN);
        self.local.pointer.breath = self.local.pointer.breath.wrapping_add(RING_BREATH);
    }
}
