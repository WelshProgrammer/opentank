//! What the panel's picture window shows: the models of the pointer's object
//! and the part-o-matic's coming entries.

use tt_formats::objects::{ObjectClass, Part, PartKind, TypeNumber, radar_type_number};
use tt_formats::player::Player;

use super::group::SLOT_COLOURS;
use super::{LOCAL_PLAYER, NO_OWNER, World};
use crate::local::panel::{ModelBoxes, WindowModel};
use crate::object::{Kind, Object, ObjectNumber, TeamColour};

/// The rows from the top of the window the first box of each drawer starts at.
const ONE_BOX_TOP: i16 = 160;
const PART_STEP: i16 = 18;
const PARTS_FROM: i16 = 200 - PART_STEP;
const RECEIVER_TOP: i16 = 120;
const RECEIVER_PAIR_TOP: i16 = 100;

/// The most entries the part-o-matic's view shows.
const QUEUED: usize = 10;

impl World {
    /// The models the picture window draws for the pointer's object, by its kind, each in
    /// its box. `None` when it draws nothing: with no pointer's object, one freed as the
    /// last step ended, or one of a kind with no drawer.
    ///
    /// - A part, a boulder or a sheep: its own model in one box at row 160, a radar dish in
    ///   the radar colour.
    /// - A tank: each part in turn in a box 18 rows above the last, the first at
    ///   row 164, a radar dish coloured by the tank's owner: for the keyboard player the
    ///   colour of the slot of the tank's chain, for another its colour.
    /// - A receiver, in the tall boxes: piece A at row 120, then at row 100 piece B and then
    ///   piece C over it, or C and then B once it is raised.
    /// - A turret's holder, in the tall boxes: its top piece at row 120, when it has one.
    ///
    /// A part that is not an object is passed over; the original reads an object from past
    /// the end of its table for an entry of 65,535.
    #[must_use]
    pub fn window_models(&self) -> Option<ModelBoxes> {
        let number = self.pointed()?;
        if self.was_freed(number) {
            return None;
        }
        let object = self.sim.objects.get(number.index())?;
        let mut models = Vec::new();
        let tall = match object.kind {
            Kind::Part(_) | Kind::Boulder(_) | Kind::Sheep(_) => {
                let colour = is_radar(object).then_some(TeamColour::RADAR);
                models.extend(self.model_at(number, ONE_BOX_TOP, colour));
                false
            }
            Kind::Tank => {
                let colour = self.radar_colour(number.index());
                let mut top = PARTS_FROM;
                for part in object.parts() {
                    top -= PART_STEP;
                    let radar = self.sim.objects.get(part.index()).is_some_and(is_radar);
                    models.extend(self.model_at(*part, top, radar.then_some(colour).flatten()));
                }
                false
            }
            Kind::Receiver(receiver) => {
                let [a, b, c] = self.receiver_pieces(number.index())?.map(ObjectNumber::new);
                let pair = if receiver.raised { [c, b] } else { [b, c] };
                models.extend(a.and_then(|a| self.model_at(a, RECEIVER_TOP, None)));
                for piece in pair.into_iter().flatten() {
                    models.extend(self.model_at(piece, RECEIVER_PAIR_TOP, None));
                }
                true
            }
            Kind::TurretHolder(turret) => {
                models.extend(turret.top.and_then(|top| self.model_at(top, RECEIVER_TOP, None)));
                true
            }
            _ => return None,
        };
        Some(ModelBoxes { tall, models })
    }

    /// The model of the object `number` in the box at row `top`, when it is a live object
    /// with a model.
    fn model_at(&self, number: ObjectNumber, top: i16, colour: Option<TeamColour>) -> Option<WindowModel> {
        let object = self
            .sim
            .objects
            .get(number.index())
            .filter(|object| !object.gone)?;
        Some(WindowModel {
            top,
            model: object.model?,
            colour,
        })
    }

    /// The colour the picture window gives the radar dish of the tank at `tank`.
    fn radar_colour(&self, tank: usize) -> Option<TeamColour> {
        match self.sim.objects[tank].owner {
            Some(LOCAL_PLAYER) => {
                let slot = self.slot_of(tank);
                SLOT_COLOURS
                    .get(usize::from(slot))
                    .map(|colour| TeamColour::Entry(*colour))
            }
            owner => Some(TeamColour::Player(owner.unwrap_or(NO_OWNER))),
        }
    }

    /// The models of the part-o-matic's view: with the keyboard player's
    /// part-o-matic, up to 10 of its entries from the current one, stopping at the end of
    /// the list or, when the list [`LOOPS`](crate::ListBits::LOOPS), going back to its first
    /// entry to fill all 10. Each gives its type, `None` for one with none, and whether it is
    /// a radar dish, whose type goes by its player's era.
    #[must_use]
    pub fn machine_view(&self) -> Vec<(Option<TypeNumber>, bool)> {
        let Some(machine) = self.part_o_matic(LOCAL_PLAYER) else {
            return Vec::new();
        };
        let Kind::Machine(record) = self.sim.objects[machine.index()].kind else {
            return Vec::new();
        };
        let Some(list) = self
            .sim
            .lists
            .get(usize::from(record.number))
            .filter(|list| !list.is_empty())
        else {
            return Vec::new();
        };
        let loops = record.list.contains(crate::machine::ListBits::LOOPS);
        let mut entries = Vec::new();
        let mut at = usize::from(record.entry);
        while entries.len() < QUEUED {
            if at >= list.len() {
                if !loops {
                    break;
                }
                at = 0;
            }
            let entry = list[at];
            let part = (ObjectClass::try_from(entry.class) == Ok(ObjectClass::TankPart))
                .then(|| Part::new(entry.kind, entry.number).ok())
                .flatten();
            let radar = part.is_some_and(|part| part.kind() == PartKind::Radar);
            let model = match part {
                Some(Part::Radar(player)) => self.player_era(Player::new(player)).and_then(radar_type_number),
                Some(part) => part.type_number(),
                None => match ObjectClass::try_from(entry.class).ok() {
                    class @ (None
                    | Some(
                        ObjectClass::Carrier
                        | ObjectClass::Machine
                        | ObjectClass::GateHolder
                        | ObjectClass::BubbleHolder
                        | ObjectClass::Unused29
                        | ObjectClass::Receiver
                        | ObjectClass::TurretHolder,
                    )) => {
                        tt_formats::unknown_id!(
                            tt_formats::report::Scope::Level,
                            wanted "object class",
                            entry.class,
                            key = (record.number, at),
                            stage = "part-o-matic view",
                            machine = machine.index(),
                            list = record.number,
                            entry = at,
                            kind = entry.kind,
                            number = entry.number
                        );
                        class.and_then(|class| class.type_number(entry.kind, entry.number))
                    }
                    Some(class) => class.type_number(entry.kind, entry.number),
                },
            };
            entries.push((model, radar));
            at += 1;
        }
        entries
    }
}

/// Whether `object` is a radar dish.
fn is_radar(object: &Object) -> bool {
    matches!(object.kind, Kind::Part(part) if part.kind() == PartKind::Radar)
}
