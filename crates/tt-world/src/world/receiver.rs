//! The receiver, built of three pieces: its two states, which the close and open trigger
//! actions set, and its end when a piece is destroyed. A is its base, B its petals and C
//! its core.

use tt_formats::Fixed;
use tt_formats::era::EraNumber;
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, TurnOrder, TurnUnits as _, rounded};

use super::{Tables, World, turned_about_y};
use crate::animation::{self, AnimationNumber};
use crate::effect::{EffectFlags, Explosion, Routine};
use crate::object::{
    Bounds, Flags, HitBits, Kind, Object, ObjectNumber, Pose, Reaches, Receiver, ReceiverPiece, Side,
};
use crate::sound::{Bank, Sample};

/// The sample each state change plays, by the era, in the bank the era numbers.
const SAMPLES: [Sample; 5] = [
    Sample::new(Bank::STONE_AGE, Sample::NO_NUMBER),
    Sample::new(Bank::MEDIEVAL, 11),
    Sample::new(Bank::MODERN, 9),
    Sample::new(Bank::FUTURE, 13),
    Sample::TRMTR_OPEN_CLOSE,
];

/// The strength of the shake and the explosions of a receiver that blows up.
const SHAKE: u16 = 32;
const EXPLOSIONS: usize = 16;

/// The models a receiver of each era past the stone age blows up into: what stands on A for
/// 12 steps, the pieces of B and the pieces of C.
const MODELS: [[u16; 3]; 4] = [[271, 267, 275], [410, 406, 414], [544, 540, 548], [914, 910, 918]];

/// How many pieces B and C each throw, what the y angle of each gains for a piece that is
/// made, and what each piece of B rises by on top of its random share.
const PIECES: usize = 6;
const TURNS: i16 = 682;
const B_RISES: [i32; PIECES] = [32_768, 39_321, 58_982, 65_536, 72_089, 98_304];

/// The single-precision scales of a piece's random share, one for the pieces of B and one
/// for those of C.
const B_SHARE: f32 = 1.907_348_7e-7;
const C_SHARE: f32 = 7.629_394_6e-7;

/// A random number taken modulo 5 as a share of a velocity, scaled by `share` in single
/// precision as the original does.
fn share(drawn: u16, share: f32) -> i32 {
    let whole = f64::from(i32::from(drawn % 5) * Fixed::ONE.0);
    rounded(whole * f64::from(share) * f64::from(Fixed::ONE.0))
}

/// An angle of `degrees` whole degrees as the receiver's wreck takes it, toward 0 and kept to
/// 12 bits, so a negative angle comes out as the same turn from 0 to 4,095.
fn receiver_turns(degrees: i32) -> i16 {
    i16::try_from((degrees * i32::TURN / 360) & i32::ANGLE_MASK).unwrap_or(0)
}

/// What piece B's y angle gains each step, of 4,096.
const B_SPIN: i16 = 125;

/// What piece C's y angle loses each step, of 4,096.
const C_SPIN: i16 = 56;

impl World {
    /// The step of piece B and piece C: B spins one way, a whole turn in about 32.8 steps,
    /// and C the other in about 73. They spin from the first step to the end, whether the
    /// petals are shut, spread or moving.
    pub(super) fn step_spin(&mut self, index: usize, piece: ReceiverPiece, trig: &TrigTable) {
        let by = match piece {
            ReceiverPiece::Base => return,
            ReceiverPiece::Petals => B_SPIN,
            ReceiverPiece::Core => C_SPIN.wrapping_neg(),
        };
        self.turn_about_y(index, by, trig);
    }

    /// Makes a receiver of `era` at `pose` from its three pieces.
    ///
    /// The three pieces take their numbers first and the holder, which has no model, the
    /// one after them. A sits at the holder's middle, and B and C on top of A. The
    /// receiver starts closed ([`World::close_object`]).
    pub(crate) fn make_receiver(
        &mut self,
        era: EraNumber,
        pose: Pose,
        [a, b, c]: [Object; 3],
        trig: &TrigTable,
    ) -> Option<ObjectNumber> {
        let flags = (Flags::NEW - Flags::DRAGGED - Flags::STOPS_WHEN_SLOW)
            | Flags::NO_SLOPE_PUSH
            | Flags::ANCHORED
            | Flags::MOVED_ON_CHANGE
            | Flags::INVULNERABLE
            | Flags::NO_GRAVITY
            | Flags::FLOATS;
        let record = Receiver {
            era,
            raised: false,
            middle: None,
        };
        let holder = Object {
            flags,
            hit_bits: HitBits::BY_POINT,
            side: Side::Nobody,
            ..Object::new(Kind::Receiver(record), Pose::NEW)
        };
        let on_a = a.model_bounds.highest[1]
            .0
            .wrapping_sub(b.model_bounds.lowest[1].0);
        let raised = |piece: Object| Object {
            pose: Pose {
                position: [Fixed::ZERO, Fixed(on_a), Fixed::ZERO],
                ..piece.pose
            },
            ..piece
        };
        let pieces = [a, raised(b), raised(c)].map(|piece| self.add(piece, trig));
        let holder = self.add(holder, trig);
        let ([Some(a), Some(b), Some(c)], Some(holder)) = (pieces, holder) else {
            return holder;
        };
        for piece in [a, b, c] {
            self.attach(piece, holder);
        }
        let middle = Some(b);
        self.sim.objects[holder.index()].kind = Kind::Receiver(Receiver { middle, ..record });
        self.close_receiver(holder.index());
        self.place(holder.index(), pose, trig);
        Some(holder)
    }

    /// The pieces of the receiver at `holder`, A, B and C.
    pub(super) fn receiver_pieces(&self, holder: usize) -> Option<[usize; 3]> {
        let piece = |wanted: ReceiverPiece| {
            let mut children = self.sim.objects[holder]
                .children
                .iter()
                .map(|child| child.index());
            children.find(|child| self.sim.objects[*child].kind == Kind::ReceiverPiece(wanted))
        };
        Some([
            piece(ReceiverPiece::Base)?,
            piece(ReceiverPiece::Petals)?,
            piece(ReceiverPiece::Core)?,
        ])
    }

    /// Closes the receiver at `holder` when `raised` and opens it otherwise: B starts its
    /// era's petal animation, the holder's box is fitted again, the era's sample plays, and
    /// the pieces are [`Flags::INVULNERABLE`] while it is closed.
    fn set_receiver(&mut self, holder: usize, raised: bool) {
        let Kind::Receiver(record) = self.sim.objects[holder].kind else {
            return;
        };
        let Some(pieces) = self.receiver_pieces(holder) else {
            return;
        };
        let [a, b, c] = pieces.map(|piece| &self.sim.objects[piece]);
        let span = |axis: usize| {
            let boxes = [a, b, c].map(|piece| piece.model_bounds);
            let least = boxes
                .iter()
                .map(|bounds| bounds.lowest[axis].0)
                .min()
                .unwrap_or(0);
            let greatest = boxes
                .iter()
                .map(|bounds| bounds.highest[axis].0)
                .max()
                .unwrap_or(0);
            (Fixed(least), Fixed(greatest))
        };
        let top = if raised {
            b.model_bounds.highest[1].0.wrapping_add(b.pose.position[1].0)
        } else {
            c.model_bounds.highest[1].0
        };
        let ((x0, x1), (z0, z1)) = (span(0), span(2));
        let bounds = Bounds {
            lowest: [x0, a.model_bounds.lowest[1], z0],
            highest: [x1, Fixed(top), z1],
        };
        for piece in pieces {
            self.sim.objects[piece].flags.set(Flags::INVULNERABLE, raised);
        }
        let number = if raised {
            animation::petals_close(record.era)
        } else {
            animation::petals_open(record.era)
        };
        if let Some(number) = number {
            self.animate(pieces[1], number);
        }
        let object = &mut self.sim.objects[holder];
        object.bounds = bounds;
        object.model_bounds = bounds;
        object.reaches = Reaches::of(&bounds);
        object.kind = Kind::Receiver(Receiver { raised, ..record });
        let sample = SAMPLES.get(record.era.index()).copied();
        if let Some(sample) = sample {
            self.play(sample, holder);
        }
    }

    /// The receiver's step after its mover: an open receiver's box is fitted again round
    /// its three pieces, from the bottom of A to the top of C, each piece's box taken as
    /// stored. A closed receiver keeps its box.
    pub(super) fn fit_receiver(&mut self, holder: usize) {
        let Kind::Receiver(record) = self.sim.objects[holder].kind else {
            return;
        };
        let Some(pieces) = self.receiver_pieces(holder).filter(|_| !record.raised) else {
            return;
        };
        let [a, b, c] = pieces.map(|piece| self.sim.objects[piece].bounds);
        let boxes = [a, b, c];
        let least = |axis: usize| {
            boxes
                .iter()
                .map(|bounds| bounds.lowest[axis])
                .min()
                .unwrap_or_default()
        };
        let greatest = |axis: usize| {
            boxes
                .iter()
                .map(|bounds| bounds.highest[axis])
                .max()
                .unwrap_or_default()
        };
        let bounds = Bounds {
            lowest: [least(0), a.lowest[1], least(2)],
            highest: [greatest(0), c.highest[1], greatest(2)],
        };
        let object = &mut self.sim.objects[holder];
        object.bounds = bounds;
        object.model_bounds = bounds;
        object.reaches = Reaches::of(&bounds);
    }

    /// Closes the receiver, its petals going from spread to shut, and the three pieces
    /// cannot be harmed. The holder's box reaches the top of B, and the holder is
    /// [`Flags::MOVED_ON_CHANGE`] as its maker has it.
    fn close_receiver(&mut self, holder: usize) {
        self.set_receiver(holder, true);
        self.sim.objects[holder].flags.insert(Flags::MOVED_ON_CHANGE);
    }

    /// [`TriggerAction::CloseObject`](tt_formats::level::TriggerAction::CloseObject) on the
    /// object at `index`: a receiver shuts its petals and its pieces cannot be harmed, a
    /// transmitter folds, comes loose and can be loaded, and anything else is closed in a
    /// bubble.
    pub fn close_object(&mut self, index: usize, tables: &Tables<'_>) {
        match self.sim.objects[index].kind {
            Kind::Receiver(_) => self.close_receiver(index),
            Kind::Transmitter(transmitter) => self.loosen_transmitter(index, transmitter, tables),
            _ => self.close_in_bubble(index, tables),
        }
    }

    /// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject) on the
    /// object at `index`. A receiver spreads its petals, its box ends at the top of C, and
    /// its pieces can be harmed. A transmitter is anchored, a turret opens, and anything
    /// else is let out of its bubble.
    pub(crate) fn open_object(&mut self, index: usize, trig: &TrigTable) {
        match self.sim.objects[index].kind {
            Kind::Receiver(_) => self.set_receiver(index, false),
            Kind::Transmitter(transmitter) => self.fasten_transmitter(index, transmitter),
            Kind::TurretHolder(turret) => self.open_turret(index, turret),
            _ => self.let_out_of_bubble(index, trig),
        }
    }

    /// Gives the three pieces of the receiver that the piece at `piece` belongs to the least
    /// strength of the three.
    pub(super) fn share_receiver_strength(&mut self, piece: usize) {
        let holder = match self.sim.objects[piece].kind {
            Kind::Receiver(_) => Some(piece),
            _ => self.sim.objects[piece].parent.map(ObjectNumber::index),
        };
        let Some(pieces) = holder.and_then(|holder| self.receiver_pieces(holder)) else {
            return;
        };
        let least = pieces
            .map(|piece| self.sim.objects[piece].strength)
            .into_iter()
            .min();
        for piece in pieces {
            self.sim.objects[piece].strength = least.unwrap_or_default();
        }
    }

    /// A piece of a receiver destroyed: the receiver blows up.
    ///
    /// The ground shakes, sixteen explosions go off about the holder and it plays
    /// [`Sample::EXPLODE_LOUD_2`]. A wreck stands on
    /// A for 12 steps, trailing explosions, and C turns by 20 to 40 degrees. Then B and C
    /// throw six pieces each, taking turns; each flies up and out along its piece's
    /// heading, which moves on a sixth of a turn for each one, spins, trails explosions and
    /// ends in an explosion and a scorch mark. A stone age receiver has no wreck models in
    /// the original's table and throws nothing.
    pub(super) fn blow_up_receiver(&mut self, piece: usize, trig: &TrigTable) {
        let mut holder = piece;
        while let Some(parent) = self.sim.objects[holder].parent {
            holder = parent.index();
        }
        let (Kind::Receiver(record), Some([a, b, c])) =
            (self.sim.objects[holder].kind, self.receiver_pieces(holder))
        else {
            return;
        };
        let centre = self.sim.objects[holder].world.translation();
        self.sim
            .shakes
            .queue(SHAKE, centre[0] / Fixed::ONE.0, centre[2] / Fixed::ONE.0);
        for _ in 0..EXPLOSIONS {
            let n = u8::try_from(self.sim.random.draw() % u16::from(Explosion::COUNT)).unwrap_or(0);
            if let Some(explosion) = self.make_explosion(Explosion(n)) {
                let at = centre.map(|part| part.wrapping_add(i32::from(self.sim.random.draw()) - 32_768));
                self.send_effect(explosion, at, [0; 3]);
            }
        }
        let era = record.era.index().checked_sub(1);
        let models = era.and_then(|era| MODELS.get(era));
        if let Some([first, _, _]) = models {
            let world = self.sim.objects[a].world;
            if let Some(left) = self.make_model(*first, 12, None) {
                self.change_effect(left, |effect| {
                    effect.flags.insert(EffectFlags::KEPT_OUT_OF_VIEW);
                    effect.matrix = world;
                    effect.each_step = Some(Routine::Trail);
                    if let Some(number) = animation::receiver_wreck(record.era) {
                        effect.animate(number);
                    }
                });
            }
        }
        self.sim.random.draw();
        let by = receiver_turns(i32::from(self.sim.random.draw() % 21) + 20);
        self.turn_about_y(c, by, trig);
        if let Some([_, of_b, of_c]) = models.copied() {
            for rise in B_RISES {
                let of_b = (of_b, animation::receiver_pieces(record.era));
                self.receiver_piece(b, of_b, Some(rise), trig);
                self.receiver_piece(c, (of_c, None), None, trig);
            }
        }
        self.play(Sample::EXPLODE_LOUD_2, holder);
    }

    fn turn_about_y(&mut self, index: usize, by: i16, trig: &TrigTable) {
        let mut turn = self.sim.objects[index].pose.turn;
        turn.y = turn.y.wrapping_add(by);
        self.turn(index, turn, trig);
    }

    /// One piece of `model` thrown from B, rising by `rise` and a random share and starting
    /// the animation given with its model, or from C when `rise` is `None`.
    fn receiver_piece(
        &mut self,
        from: usize,
        model: (u16, Option<AnimationNumber>),
        rise: Option<i32>,
        trig: &TrigTable,
    ) {
        let object = &self.sim.objects[from];
        let (world, heading) = (object.world, object.pose.turn.y);
        let Some(thrown) = self.throw_off(model.0, world, [0; 3]) else {
            return;
        };
        if let Some(animation) = model.1 {
            self.change_effect(thrown, |effect| effect.animate(animation));
        }
        let (up, out) = if let Some(rise) = rise {
            (share(self.sim.random.draw(), B_SHARE) + rise, 9_830)
        } else {
            let up = share(self.sim.random.draw(), C_SHARE) + 65_536;
            (up, share(self.sim.random.draw(), C_SHARE) + 13_107)
        };
        let (x, z) = turned_about_y((0, out), heading, trig);
        self.turn_about_y(from, TURNS, trig);
        self.sim.random.draw();
        let degrees = match rise {
            Some(_) => i32::from(self.sim.random.draw() % 11) + 30,
            None => -40 - i32::from(self.sim.random.draw() % 21),
        };
        let spin = Turn {
            order: TurnOrder::Zxy,
            x: 0,
            y: receiver_turns(degrees),
            z: 0,
        };
        self.set_spinning(thrown, spin.matrix(trig));
        self.change_effect(thrown, |effect| {
            effect.velocity = [x, up, z];
            (effect.each_step, effect.when_freed) = match rise {
                Some(_) => (
                    Some(Routine::BurnAndFloat),
                    Some(Routine::BlowUp(Sample::EXPLODE_SOFT.number)),
                ),
                None => (
                    Some(Routine::Burn),
                    Some(Routine::BlowUp(Sample::EXPLODE_LOUD_1.number)),
                ),
            };
        });
    }
}
