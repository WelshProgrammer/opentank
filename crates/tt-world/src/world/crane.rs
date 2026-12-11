//! The crane in play: its move order, the flyer's step, the switch of its magnet and the
//! movers of the flyer and the carrier.

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;
use tt_maths::{BeforeTables, float_term};

use super::{LOCAL_PLAYER, Tables, World};
use crate::chrome::ChromeAnimation;
use crate::local::input::Buttons;
use crate::local::keys::{KeyCode, Modifiers, Taken};
use crate::local::steer::{self, Pressed, Steering};
use crate::magnet::{self, Button, Magnet, Requests};
use crate::material::MaterialNumber;
use crate::object::{Flags, ObjectNumber, Pose};
use crate::order::{Action, Order};
use crate::sound::Sample;

/// The height the carrier's mover keeps the carrier above the ground under it.
const CARRIER_HEIGHT: i32 = 504_480;

/// What the carrier's mover adds to the flyer's y angle to make the carrier's.
const CARRIER_Y_ANGLE: i16 = 1_024;

/// What carrying out a move order multiplies its two values by as it stores them, and what
/// the flyer's step multiplies the stored values by to make the carrier's velocity.
const STORED_SCALE: i32 = 256;
const VELOCITY_SCALE: i32 = 8;

/// The map points, as x and z, whose terrain sprite numbers the crane's heading reads as
/// its angles when the heading has a length of 0. The original reads past the start of its
/// arcsine and arccosine tables there, and lands in the table of sprite numbers by map
/// point.
const BEFORE_ARCSINES: (u8, u8) = (33, 0);
const BEFORE_ARCCOSINES: (u8, u8) = (35, 0);

/// The last frame of a wingbeat before the one that sounds it.
const WING_UP: u8 = 7;

/// The wingbeat of the pterodactyl and the dragon.
const WINGBEATS: [(EraSet, Sample); 2] = [
    (EraSet::StoneAge, Sample::PTERODACTYL_WINGBEAT),
    (EraSet::Medieval, Sample::DRAGON_WINGBEAT),
];

/// A player's crane: its three objects, the push a move order has left for the flyer's
/// step, the switch of its magnet, its target and what hangs from the carrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) struct Crane {
    pub(crate) player: Player,
    pub(crate) flyer: ObjectNumber,
    pub(crate) carrier: ObjectNumber,
    pub(crate) magnet: ObjectNumber,
    pub(crate) push: Option<[i32; 2]>,
    pub(crate) switch: Magnet,
    pub(crate) target: Option<ObjectNumber>,
    pub(crate) held: Option<ObjectNumber>,
    /// The triggers have frozen the crane: it takes no move or switch orders.
    pub(crate) frozen: bool,
    /// The frame of the flyer's animation at its last step.
    pub(crate) wing_frame: u8,
}

impl World {
    /// Adds `order` to the orders given on this step, and says whether
    /// the list had room for it. It is carried out by the step after the next call of
    /// [`World::step`] begins.
    pub fn give(&mut self, order: Order) -> bool {
        self.sim.orders.give(order)
    }

    /// One step of the keyboard player's crane steering, which gives a move order when the
    /// crane is to move. `push` is the pair of pushes the step's input record makes. Says
    /// whether an order was given; with no crane it gives none and leaves `steering` alone.
    /// A heading of length 0 takes its angles from the terrain sprite numbers of map points
    /// (33, 0) and (35, 0), as the original does.
    pub fn steer(
        &mut self,
        steering: &mut Steering,
        keys: impl Into<Pressed>,
        push: [i32; 2],
        trig: &TrigTable,
    ) -> bool {
        let Some(crane) = self.crane(LOCAL_PLAYER) else {
            return false;
        };
        let flyer = crane.flyer;
        let y_angle = self.sim.objects[flyer.index()].pose.turn.y;
        let before = BeforeTables {
            arcsines: self.sprite_number_at(BEFORE_ARCSINES),
            arccosines: self.sprite_number_at(BEFORE_ARCCOSINES),
        };
        steering
            .step(keys, push, y_angle, trig, before)
            .and_then(|numbers| steer::move_order(numbers, flyer, LOCAL_PLAYER))
            .is_some_and(|order| self.give(order))
    }

    /// One step of the keyboard player's magnet button, run after the steering: a switch
    /// order is given on the step the second button (the right mouse button or G) goes
    /// down. Says whether an order was given; with no crane it gives none.
    pub fn switch_magnet(&mut self, button: &mut Button, buttons: Buttons) -> bool {
        let pressed = button.pressed(buttons);
        let Some(flyer) = self.crane(LOCAL_PLAYER).map(|crane| crane.flyer) else {
            return false;
        };
        pressed && self.give(magnet::switch_order(flyer, LOCAL_PLAYER))
    }

    /// What the key handler does with the key a step took off the key queue, which the
    /// original runs after the world's step. With no modifier, Home sends the keyboard
    /// player's crane home, Space empties the selection, the stop key stops the chosen tanks
    /// and Backspace takes them out of their groups. Shift with 1 to 6 fills groups 0 to 5
    /// with the chosen tanks. Any other modifier does nothing. The panel, the radar map, the
    /// group shown and the steering are the caller's.
    ///
    /// The two cheat keys, which the original does not have, work only while cheat mode is
    /// on.
    pub fn key(&mut self, taken: Taken, tables: &Tables<'_>) {
        if taken.modifiers == Modifiers::SHIFT {
            match taken.code {
                KeyCode::Group(group) => self.fill_group(group),
                KeyCode::NextCheat => self.next_cheat(),
                _ => {}
            }
        }
        if !taken.modifiers.is_empty() {
            return;
        }
        match taken.code {
            KeyCode::Home => {
                self.return_crane(tables);
            }
            KeyCode::Space => self.drop_all(),
            KeyCode::Stop => self.stop_chosen(),
            KeyCode::Backspace => self.leave_groups(),
            KeyCode::Cheat => self.make_cheat(tables),
            _ => {}
        }
    }

    /// Sends the crane of the player at the keyboard back to that player's part-o-matic
    /// and says whether it went.
    ///
    /// Nothing happens for a player with no part-o-matic. The flyer leaves a stretched copy
    /// of itself behind, as a part that runs out does, with [`Sample::WARP_OUT`], chromed
    /// all over for a player of the future era. The carrier is then placed over the
    /// part-o-matic and the whole crane grows back ([`MaterialNumber::GROWS_BACK`]).
    ///
    /// The original assumes the keyboard player has a flyer. Here a world in which that
    /// player has no crane does nothing.
    pub(crate) fn return_crane(&mut self, tables: &Tables<'_>) -> bool {
        let Some(crane) = self.crane(LOCAL_PLAYER).copied() else {
            return false;
        };
        let Some(machine) = self.part_o_matic(crane.player) else {
            return false;
        };
        self.leave_flyer(crane.flyer.index(), crane.player, tables);
        let carrier = crane.carrier.index();
        if self.sim.objects[carrier].gone {
            return true;
        }
        let [x, _, z] = self.sim.objects[machine.index()].world.translation();
        let pose = self.sim.objects[carrier].pose;
        let [_, y, _] = pose.position;
        let position = [Fixed(x), y, Fixed(z)];
        self.place(carrier, Pose { position, ..pose }, tables.trig);
        for object in [crane.flyer, crane.carrier, crane.magnet] {
            self.start_material(object.index(), MaterialNumber::GROWS_BACK);
        }
        true
    }

    /// The copy the flyer at `flyer` leaves behind.
    fn leave_flyer(&mut self, flyer: usize, player: Player, tables: &Tables<'_>) {
        let Some(copy) = self.leave_stretched(flyer) else {
            return;
        };
        self.play(Sample::WARP_OUT, flyer);
        if self.player_era(player) == Some(EraSet::Future) {
            let faces = self
                .sim
                .effects
                .get(copy)
                .map_or(0, |effect| effect.faces(tables.models));
            self.change_effect(copy, |effect| {
                effect.retexture.start(ChromeAnimation::Whole, faces);
            });
        }
    }

    /// The switch of the magnet of `player`'s crane.
    #[must_use]
    pub fn magnet(&self, player: Player) -> Option<&Magnet> {
        self.crane(player).map(|crane| &crane.switch)
    }

    pub(super) fn crane(&self, player: Player) -> Option<&Crane> {
        self.sim.cranes.iter().find(|crane| crane.player == player)
    }

    /// Carries out the orders that are due, before the objects are stepped. A move order
    /// leaves its push with the order player's crane, and a switch order asks its magnet to
    /// switch, each unless the crane is frozen. Every other order goes to its tank.
    pub(super) fn carry_out_orders(&mut self) {
        let mut tanks = Vec::new();
        for order in self.sim.orders.due() {
            let crane = self
                .sim
                .cranes
                .iter_mut()
                .find(|crane| crane.player == order.player);
            match (order.action, crane) {
                (Action::MoveCrane { first, second }, Some(crane)) => {
                    if !crane.frozen {
                        crane.push = Some([first, second].map(|value| i32::from(value) * STORED_SCALE));
                    }
                }
                (Action::SwitchMagnet, Some(crane)) => {
                    if !crane.frozen {
                        crane.switch.ask(Requests::SWITCH);
                    }
                }
                (Action::MoveCrane { .. } | Action::SwitchMagnet, None) => {}
                _ => tanks.push(*order),
            }
        }
        for order in &tanks {
            self.order_tank(order);
        }
    }

    /// The step of the flyer at `index`: a push left by a move order becomes the carrier's
    /// x and z velocity, and with no push the carrier stops. While the carrier is
    /// [`Flags::TOUCHED`], a push is added at a [`tenth`] to the velocity it has, and no push
    /// leaves it alone. The y velocity is never changed.
    pub(super) fn step_flyer(&mut self, index: usize) {
        let Some(crane) = self
            .sim
            .cranes
            .iter_mut()
            .find(|crane| crane.flyer.index() == index)
        else {
            return;
        };
        let carrier = &mut self.sim.objects[crane.carrier.index()];
        let touched = carrier.flags.contains(Flags::TOUCHED);
        let velocity = &mut carrier.velocity;
        let pushed = crane
            .push
            .take()
            .map(|push| push.map(|value| value.wrapping_mul(VELOCITY_SCALE)));
        match (pushed, touched) {
            (Some([x, z]), false) => {
                velocity[0] = Fixed(x);
                velocity[2] = Fixed(z);
            }
            (Some([x, z]), true) => {
                velocity[0].0 = velocity[0].0.wrapping_add(tenth(x));
                velocity[2].0 = velocity[2].0.wrapping_add(tenth(z));
            }
            (None, false) => {
                velocity[0] = Fixed::ZERO;
                velocity[2] = Fixed::ZERO;
            }
            (None, true) => {}
        }
        self.beat_wings(index);
    }

    /// The end of the flyer's step: the pterodactyl and the dragon beat their wings
    /// ([`WINGBEATS`]) once each time the animation passes frame [`WING_UP`]. The wrap from
    /// frame 12 back to 0 makes no sound.
    pub(super) fn beat_wings(&mut self, index: usize) {
        let Some(crane) = self
            .sim
            .cranes
            .iter()
            .position(|crane| crane.flyer.index() == index)
        else {
            return;
        };
        let frame = self.sim.objects[index].animation.frame();
        let kept = std::mem::replace(&mut self.sim.cranes[crane].wing_frame, frame);
        let era = self.player_era(self.sim.cranes[crane].player);
        let Some(&(_, sample)) = WINGBEATS.iter().find(|(beats, _)| Some(*beats) == era) else {
            return;
        };
        if frame > WING_UP && kept <= WING_UP {
            self.play(sample, index);
        }
    }

    /// The carrier's mover: the carrier is held [`CARRIER_HEIGHT`] above the ground under it
    /// and turned [`CARRIER_Y_ANGLE`] from the flyer, and the flyer takes its x and z
    /// velocity.
    pub(super) fn move_carrier(&mut self, index: usize) {
        let Some(crane) = self
            .sim
            .cranes
            .iter()
            .find(|crane| crane.carrier.index() == index)
        else {
            return;
        };
        let flyer = crane.flyer.index();
        let flyer_y_angle = self.sim.objects[flyer].pose.turn.y;
        let carrier = &mut self.sim.objects[index];
        let [wx, _, wz] = carrier.world.translation().map(Fixed);
        let ground = self.sim.map.ground_at(wx, wz).height;
        carrier.pose.position[1] = Fixed(ground.0.wrapping_add(CARRIER_HEIGHT));
        carrier.pose.turn.y = flyer_y_angle.wrapping_add(CARRIER_Y_ANGLE);
        carrier.velocity[1] = Fixed::ZERO;
        let [x, _, z] = carrier.velocity;
        self.sim.objects[flyer].velocity = [x, Fixed::ZERO, z];
    }

    /// The flyer's mover: the flyer sits on top of the carrier, leans from its velocity by
    /// its player's era, and loses its velocity.
    pub(super) fn move_flyer(&mut self, index: usize, trig: &TrigTable) {
        let Some(crane) = self.sim.cranes.iter().find(|crane| crane.flyer.index() == index) else {
            return;
        };
        let player = crane.player;
        let carrier = &self.sim.objects[crane.carrier.index()];
        let [x, y, z] = carrier.pose.position;
        let [_, highest, _] = carrier.model_bounds.highest;
        let flyer = &mut self.sim.objects[index];
        let [_, lowest, _] = flyer.model_bounds.lowest;
        flyer.pose.position = [x, Fixed(y.0.wrapping_add(highest.0).wrapping_sub(lowest.0)), z];
        self.lean_flyer(index, player, trig);
        self.sim.objects[index].velocity = [Fixed::ZERO; 3];
    }
}

/// A tenth of `value` as the flyer's step takes it: times the float 0.0999908447265625,
/// which is 6,553 / 65,536, stored as single precision and rounded to the nearest, ties to
/// even.
fn tenth(value: i32) -> i32 {
    const TENTH: i32 = 6_553;
    float_term(value, TENTH)
}
