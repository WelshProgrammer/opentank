//! The gate: its making and placing, and the step that swings it open and shut.

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, rounded};

use super::{World, turned_about_y};
use crate::hit::grid::Grid;
use crate::machine::Sheep;
use crate::magnet::Requests;
use crate::material::MaterialNumber;
use crate::object::{
    Boulder, Bounds, Flags, GateBits, GateHolder, HitBits, Kind, Object, ObjectNumber, Pose, Reaches, Side,
    SwitchMode,
};
use crate::sound::{Bank, Sample};

/// The weight a gate's holder is given.
const HOLDER_WEIGHT: i32 = 6_553_600;

/// How far along the gate's line a half of the fence and a tower stand from the holder,
/// in map points, as the single-precision floats the original multiplies by: 124,518 and
/// 203,161 over 65,536.
const HALF_OUT: f32 = 124_518.0 / 65_536.0;
const TOWER_OUT: f32 = 203_161.0 / 65_536.0;

/// What a half of the fence turns by in a step, and the steps of a full swing.
const SWING: i16 = 56;
const SWINGS: u8 = 18;

/// The count at which the holder stops being touched as the gate opens.
const HALF_WAY: u8 = 9;

/// The strength of the shake a gate ends its closing with.
const SHAKE: u16 = 16;

/// The sample a gate plays as it starts to open or close, by its kind, in the bank of
/// that kind.
const SAMPLES: [Sample; 4] = [
    Sample::new(Bank::STONE_AGE, 8),
    Sample::new(Bank::MEDIEVAL, 6),
    Sample::new(Bank::MODERN, 4),
    Sample::GATE_MOVE,
];

/// `length` times `by`, stored as a single-precision float and rounded.
#[expect(
    clippy::cast_precision_loss,
    reason = "the original loads the 16.16 value as a 32-bit float"
)]
fn scaled(length: i32, by: f32) -> i32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the product is stored as a single-precision float"
    )]
    let stored = (f64::from(length as f32) * f64::from(by)) as f32;
    rounded(f64::from(stored))
}

impl World {
    /// Makes the gate of a gate record at `x` and `z`, lying at the y angle `angle`,
    /// of kind `kind`. `None` when the world is full.
    ///
    /// The holder takes the first number, then the back tower and the front one, then the
    /// back half of the fence and the front one. The holder has no model, is nobody's, is
    /// found by the map points under its box, and starts shut. Every piece stands on the
    /// ground under the holder at the gate's angle, the halves about 1.9 map points back
    /// and forward along the gate's line and the towers about 3.1.
    pub(crate) fn make_gate(
        &mut self,
        (x, z, angle): (Fixed, Fixed, i16),
        kind: u8,
        towers: [Object; 2],
        halves: [Object; 2],
        trig: &TrigTable,
    ) -> Option<ObjectNumber> {
        let (ux, uz) = turned_about_y((Fixed::ONE.0, 0), angle, trig);
        let [_, low, _] = halves[0].bounds.lowest;
        let [_, high, _] = halves[0].bounds.highest;
        let (across, along) = (scaled(ux, 2.0).abs(), scaled(uz, 1.0).abs());
        let bounds = Bounds {
            lowest: [Fixed(-across), low, Fixed(-along)],
            highest: [Fixed(across), high, Fixed(along)],
        };
        let holder = Object {
            flags: Flags::GATE_HOLDER,
            hit_bits: HitBits::BY_POINT,
            side: Side::Nobody,
            weight: Fixed(HOLDER_WEIGHT),
            bounds,
            model_bounds: bounds,
            reaches: Reaches::of(&bounds),
            ..Object::new(Kind::GateHolder(GateHolder::new(kind, angle)), Pose::NEW)
        };
        let holder = self.add(holder, trig)?;
        let towers = towers.map(|tower| self.add(tower, trig));
        let halves = halves.map(|half| {
            let half = Object {
                kind: Kind::GateFence(Some(holder)),
                ..half
            };
            self.add(half, trig)
        });
        self.sim.objects[holder.index()].kind = Kind::GateHolder(GateHolder {
            towers,
            halves,
            ..GateHolder::new(kind, angle)
        });
        let ([Some(t1), Some(t0)], [Some(f0), Some(f1)]) = (towers, halves) else {
            return Some(holder);
        };
        let ground = self.sim.map.ground_at(x, z).height.0;
        let turn = Turn {
            y: angle,
            ..Pose::NEW.turn
        };
        let places = [
            (holder, 0, 0.0),
            (f0, -1, HALF_OUT),
            (f1, 1, HALF_OUT),
            (t1, -1, TOWER_OUT),
            (t0, 1, TOWER_OUT),
        ];
        for (piece, sign, out) in places {
            let index = piece.index();
            let lowest = self.sim.objects[index].bounds.lowest[1].0;
            let position = [
                Fixed(x.0.wrapping_add(sign * scaled(ux, out))),
                Fixed(ground.wrapping_sub(lowest)),
                Fixed(z.0.wrapping_add(sign * scaled(uz, out))),
            ];
            self.sim.objects[index].aloft = false;
            self.place(index, Pose { position, turn }, trig);
        }
        Some(holder)
    }

    /// Asks the gate whose holder is at `index` to open or to close, for its step to take
    /// up, as [`TriggerAction::OpenGate`](tt_formats::level::TriggerAction::OpenGate) and
    /// [`TriggerAction::CloseGate`](tt_formats::level::TriggerAction::CloseGate) do.
    ///
    /// The original marks whatever object it is given, so the two reach other kinds too. A
    /// boulder or a sheep marked by an open ask alone is cleared away by
    /// [`TriggerAction::ClearCell`](tt_formats::level::TriggerAction::ClearCell), a switch
    /// changes its mode, and an open ask makes a magnet switch. Other kinds keep nothing.
    pub(crate) fn ask_gate(&mut self, index: usize, open: bool) {
        let asked = if open {
            GateBits::OPEN_ASKED
        } else {
            GateBits::CLOSE_ASKED
        };
        if let Some(crane) = self
            .sim
            .cranes
            .iter_mut()
            .find(|crane| crane.magnet.index() == index)
        {
            if open {
                crane.switch.ask(Requests::SWITCH);
            }
            return;
        }
        match &mut self.sim.objects[index].kind {
            Kind::GateHolder(gate) => gate.bits.insert(asked),
            Kind::Boulder(Boulder { byte_0, .. }) | Kind::Sheep(Sheep { byte_0, .. }) => {
                *byte_0 |= asked.bits();
            }
            Kind::Switch(switch) => switch.mode = SwitchMode::from(u8::from(switch.mode) | asked.bits()),
            _ => {}
        }
    }

    /// The step of the gate's holder at `index`, in this order:
    ///
    /// 1. An ask to open starts the gate opening, with its sound, unless it already is.
    /// 2. An opening gate swings its halves apart by [`SWING`] a step, and after [`SWINGS`]
    ///    steps is open and no longer shuts its squares. Past [`HALF_WAY`] the holder can no
    ///    longer be hit.
    /// 3. An ask to close starts the gate closing, with its sound, unless it is closing or
    ///    still shuts its squares.
    /// 4. A closing gate swings back, can be hit again below half way, and once shut shakes
    ///    the ground and shuts its squares again.
    ///
    /// An ask taken up shrinks the halves to open and grows them to close. Every step the
    /// holder and every object filed in the grid cells under it are placed again.
    pub(super) fn step_gate(&mut self, index: usize, mut gate: GateHolder, trig: &TrigTable) {
        if gate.bits.contains(GateBits::OPEN_ASKED) {
            gate.bits.remove(GateBits::OPEN_ASKED);
            if !gate.bits.contains(GateBits::OPENING) {
                gate.bits.remove(GateBits::CLOSE_ASKED | GateBits::CLOSING);
                gate.bits.insert(GateBits::OPENING);
                self.play_gate(index, gate.kind);
                self.start_on_halves(gate, MaterialNumber::SHRINKS);
            }
        }
        if gate.bits.contains(GateBits::OPENING) {
            if gate.count >= SWINGS {
                gate.bits.remove(GateBits::OPENING | GateBits::SHUTS_SQUARE);
            } else {
                self.swing(gate, -SWING, trig);
                gate.count += 1;
                if gate.count > HALF_WAY {
                    self.sim.objects[index].flags.remove(Flags::HITS);
                }
            }
        }
        if gate.bits.contains(GateBits::CLOSE_ASKED) {
            gate.bits.remove(GateBits::CLOSE_ASKED);
            if !gate.bits.intersects(GateBits::CLOSING | GateBits::SHUTS_SQUARE) {
                gate.bits.remove(GateBits::OPEN_ASKED | GateBits::OPENING);
                gate.bits.insert(GateBits::CLOSING);
                self.play_gate(index, gate.kind);
                self.start_on_halves(gate, MaterialNumber::GROWS);
            }
        }
        if gate.bits.contains(GateBits::CLOSING) {
            if gate.count == 0 {
                gate.bits.remove(GateBits::CLOSING);
                gate.bits.insert(GateBits::SHUTS_SQUARE);
                let [x, _, z] = self.sim.objects[index].world.translation();
                self.sim.objects[index].flags.insert(Flags::HITS);
                self.sim.shakes.queue(SHAKE, x / Fixed::ONE.0, z / Fixed::ONE.0);
            } else {
                self.swing(gate, SWING, trig);
                gate.count -= 1;
                if gate.count < HALF_WAY {
                    self.sim.objects[index].flags.insert(Flags::HITS);
                }
            }
        }
        self.sim.objects[index].kind = Kind::GateHolder(gate);
        self.tilt_again_under(index);
    }

    /// Starts material animation `number` on both halves of `gate`.
    fn start_on_halves(&mut self, gate: GateHolder, number: MaterialNumber) {
        for half in gate.halves.into_iter().flatten() {
            self.start_material(half.index(), number);
        }
    }

    /// Turns the back half of `gate` by `by` about y and the front half the other way.
    fn swing(&mut self, gate: GateHolder, by: i16, trig: &TrigTable) {
        for (half, by) in gate.halves.into_iter().zip([by, by.wrapping_neg()]) {
            let Some(half) = half.filter(|half| !self.sim.objects[half.index()].gone) else {
                continue;
            };
            let turn = self.sim.objects[half.index()].pose.turn;
            let turn = Turn {
                y: turn.y.wrapping_add(by),
                ..turn
            };
            self.turn(half.index(), turn, trig);
        }
    }

    /// The sample of a gate of `kind` at its holder. A kind above 3 has no
    /// sample here: the original reads one from past its table.
    fn play_gate(&mut self, index: usize, kind: u8) {
        if let Some(sample) = SAMPLES.get(usize::from(kind)).copied() {
            self.play(sample, index);
        }
    }

    /// Marks the holder at `index`, and every object filed in the grid cells its box lies
    /// over, [`Flags::PLACE_AGAIN`].
    fn tilt_again_under(&mut self, index: usize) {
        let object = &self.sim.objects[index];
        let [x, _, z] = object.world.translation();
        let cells = |at: i32, low: Fixed, high: Fixed| {
            let cell = |edge: Fixed| usize::try_from(Grid::cell(at.wrapping_add(edge.0))).ok();
            cell(low).zip(cell(high))
        };
        let across = cells(x, object.bounds.lowest[0], object.bounds.highest[0]);
        let along = cells(z, object.bounds.lowest[2], object.bounds.highest[2]);
        self.sim.objects[index].flags.insert(Flags::PLACE_AGAIN);
        let (Some((x0, x1)), Some((z0, z1))) = (across, along) else {
            return;
        };
        for cell_x in x0..=x1.min(Grid::SIDE - 1) {
            for cell_z in z0..=z1.min(Grid::SIDE - 1) {
                let filed: Vec<ObjectNumber> = self.sim.grid.cell_at(cell_x, cell_z).to_vec();
                for number in filed {
                    self.sim.objects[number.index()].flags.insert(Flags::PLACE_AGAIN);
                }
            }
        }
    }
}
