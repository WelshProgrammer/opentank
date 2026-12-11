//! Making a level's objects from its arrays, as the level loader and the creators it calls
//! make them.

mod error;
mod gate;
mod laid;
mod machines;
mod transmitters_and_receivers;
mod turret;

pub use error::{Error, Record};

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::level::{
    self, Array, LoosePart, Objects, Placed, PlacedPickup, Placement, Switch, Tank, TankPart,
};
use tt_formats::objects::{ObjectClass, Part, PartError, PartKind, TypeNumber, radar_type_number};
use tt_formats::pickup::PickupType;
use tt_formats::player::Player;

use crate::armour::Armour;
use crate::effect::{Frames, Picture, picture};
use crate::machine::{Sheep, SheepState};
use crate::object::{
    Boulder, Bounds, Flags, Kind, Object, ObjectNumber, PartBits, PartMarks, Pickup, Pose, Side, TeamColour,
};
use crate::world::LOCAL_PLAYER;
use crate::world::{Tables, World};

/// The y the crane's maker gives its flyer, about 7.70 map points.
const FLYER_HEIGHT: Fixed = Fixed(504_480);

/// The y angle the magnet is given within its carrier: a quarter of a turn.
const MAGNET_Y_ANGLE: i16 = 1_024;

/// The number of a boulders and sheep record that makes a sheep. Any other makes a boulder.
const SHEEP: u8 = 4;

/// The highest kind of an [`Array::BouldersAndSheep`] record that makes anything. Kind 0
/// makes the boulder or sheep. Kind 1 crashes the original, which writes the record's flags
/// through a null pointer, and is taken as 0 here. A higher kind skips the record, which
/// makes nothing and takes no number.
const BOULDERS_AND_SHEEP_FAULTS: u8 = 1;

bitflags::bitflags! {
    /// The bits of the `sheep_start` word of a sheep's record that pick its routine. The
    /// lowest bit set wins, and none picks the ordinary sheep.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct SheepBits: u16 {
        /// The sheep starts with no energy, tired and panting, and waits until dipped.
        const TIRED = 1 << 0;
        /// The sheep starts [`SheepState::Infected`], on its way to turning black.
        const INFECTED = 1 << 1;
        /// The sheep starts black, unable to burn or be hurt.
        const BLACK = 1 << 2;
    }
}

/// The strength the maker of a sheep gives it.
const SHEEP_STRENGTH: i16 = 1_024;

/// The four routines that make a sheep, picked by the `sheep_start` word of its level record
/// ([`SheepBits`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SheepMaker {
    /// A sheep with no energy.
    Tired,
    /// An infected sheep, 54 black.
    Infected,
    /// A black sheep that cannot burn or be hurt.
    Black,
    /// None of the three: the ordinary white sheep.
    Ordinary,
}

impl SheepMaker {
    /// The routine `sheep_start` picks: the lowest of its flags set wins.
    fn of(sheep_start: u16) -> Self {
        let bits = SheepBits::from_bits_truncate(sheep_start);
        if bits.contains(SheepBits::TIRED) {
            Self::Tired
        } else if bits.contains(SheepBits::INFECTED) {
            Self::Infected
        } else if bits.contains(SheepBits::BLACK) {
            Self::Black
        } else {
            Self::Ordinary
        }
    }

    /// What the routine leaves in the sheep's record, and the flags it adds. All but the
    /// infected sheep's go on to choose a step once the sheep is made.
    fn record(self) -> (Sheep, Flags) {
        let chosen = Sheep {
            state: SheepState::Chosen,
            energy: Sheep::FULL,
            ..Sheep::default()
        };
        match self {
            Self::Tired => (Sheep { energy: 0, ..chosen }, Flags::empty()),
            Self::Infected => {
                let record = Sheep {
                    state: SheepState::Infected,
                    blackness: Sheep::INFECTED,
                    ..chosen
                };
                (record, Flags::empty())
            }
            Self::Black => {
                let record = Sheep {
                    blackness: Sheep::BLACK,
                    ..chosen
                };
                (record, Flags::FIREPROOF | Flags::INVULNERABLE)
            }
            Self::Ordinary => (chosen, Flags::empty()),
        }
    }

    /// The fleece colour the routine gives the sheep: 103 for an infected sheep, 113 for a
    /// black one and 102 for the other two.
    fn fleece(self) -> u8 {
        const WHITE: u8 = 102;
        const DARKENING: u8 = 103;
        const BLACK: u8 = 113;
        match self {
            Self::Tired | Self::Ordinary => WHITE,
            Self::Infected => DARKENING,
            Self::Black => BLACK,
        }
    }

    /// The side the routine gives the sheep: nobody's for a black sheep and anyone's for
    /// the other three.
    fn side(self) -> Side {
        if self == Self::Black {
            Side::Nobody
        } else {
            Side::Anyone
        }
    }
}

/// The side a part's maker gives it: a radar dish its player's, and wheels, an engine and a
/// weapon anyone's.
fn part_side(part: Part) -> Side {
    radar_owner(part).map_or(Side::Anyone, Side::Player)
}

/// The most parts `World::put_on` adds to one tank.
pub const MAX_TANK_PARTS: usize = 10;

/// How many entries a part-o-matic's list has room for.
pub const MAX_ENTRIES: usize = 128;

/// The game's standard or tough setting, which a game keeps from level to level and a save
/// holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Setting {
    /// A new game's setting (0): the parts of an era other than the keyboard player's are made
    /// at half strength.
    #[default]
    Standard,
    /// No part is halved (1).
    Tough,
}

impl Setting {
    /// The setting of a tough byte that is set (`true`) or clear.
    #[must_use]
    pub const fn of_tough(tough: bool) -> Self {
        if tough { Self::Tough } else { Self::Standard }
    }
}

/// What a record that becomes one object gives it.
#[derive(Clone, Copy)]
struct Single {
    kind: Kind,
    type_number: Option<TypeNumber>,
    flags: Flags,
    side: Side,
    placement: Placement,
}

struct Maker<'a> {
    world: &'a mut World,
    players: &'a [level::Player],
    tables: &'a Tables<'a>,
}

impl Maker<'_> {
    /// Adds `object` with the weight of its type in the mass table and its strength in the
    /// table of hit points, as the makers of the parts take theirs, halved for a part as
    /// [`halve`] has it. An object with no type keeps what it comes with.
    fn add(&mut self, record: Record, mut object: Object) -> Result<ObjectNumber, Error> {
        weigh(&mut object, self.tables);
        if object.kind.is_sheep() {
            object.strength = SHEEP_STRENGTH;
        }
        halve(self.world, &mut object, self.tables);
        self.world
            .add(object, self.tables.trig)
            .ok_or(Error::Full { record })
    }

    /// The box of a thing of type `number`: its picture's when the type is drawn as one, and
    /// its model's otherwise.
    fn bounds(&self, record: Record, number: TypeNumber) -> Result<Bounds, Error> {
        bounds_of(self.tables, number).ok_or(Error::NoModel { record, number })
    }

    /// A plain piece of a gate, a turret or a part-o-matic, as the one routine that makes
    /// them leaves it: of type `number` and its model, with `flags`, the box of the type,
    /// nobody's side, and the weight and strength of the type.
    fn plain_piece(
        &self,
        record: Record,
        number: Option<TypeNumber>,
        kind: Kind,
        flags: Flags,
    ) -> Result<Object, Error> {
        let number = number.ok_or(Error::NoType { record })?;
        let bounds = self.bounds(record, number)?;
        let mut object = Object {
            type_number: Some(number),
            model: Some(number),
            flags,
            side: Side::Nobody,
            bounds,
            model_bounds: bounds,
            ..Object::new(kind, Pose::NEW)
        };
        weigh(&mut object, self.tables);
        Ok(object)
    }

    /// The set of the era of player `player`, which is the kind every type that goes by era is
    /// chosen with.
    fn era_set(&self, record: Record, player: Player) -> Result<EraSet, Error> {
        let found = self.players.get(player.index()).ok_or(Error::NoPlayer {
            record,
            player,
            players: self.players.len(),
        })?;
        found.era_set().map_err(|source| Error::PlayerEra {
            record,
            player,
            source,
        })
    }

    fn single(&mut self, record: Record, single: Single) -> Result<ObjectNumber, Error> {
        let number = single.type_number.ok_or(Error::NoType { record })?;
        let pose = Pose::from(single.placement);
        let model_bounds = self.bounds(record, number)?;
        let bounds = match single.kind {
            Kind::Switch(_) => Bounds {
                lowest: [model_bounds.lowest[0], Fixed::ZERO, model_bounds.lowest[2]],
                ..model_bounds
            },
            _ => model_bounds,
        };
        let object = Object {
            type_number: Some(number),
            model: Some(number),
            flags: single.flags,
            bounds,
            model_bounds,
            side: single.side,
            frames: match single.kind {
                Kind::Switch(_) => Frames::Shown,
                _ => Frames::Hidden,
            },
            picture: match single.kind {
                Kind::Switch(switch) => switch.picture(),
                _ => None,
            },
            ..Object::new(single.kind, pose)
        };
        self.add(record, object)
    }

    /// The type of `part`: a radar dish takes the type of its owner's era.
    fn part_type(&self, record: Record, part: Part) -> Result<Option<TypeNumber>, Error> {
        Ok(match part {
            Part::Radar(player) => radar_type_number(self.era_set(record, Player::new(player))?),
            other => other.type_number(),
        })
    }

    /// A tank and its parts.
    ///
    /// The tank has no model and starts in the air, with a box of zeros until its first step
    /// fills it. Each part gets [`Flags::PART`] from its maker and is put on the tank
    /// ([`World::put_on`]), and a part record of a kind above 3 makes nothing. The tank's
    /// weight starts at record 980 of the mass table and gains each part's. Its side becomes
    /// that of each part put on it, so it ends as its last part's. It then takes its record's
    /// position and turn, and last its flags.
    fn tank(&mut self, record: Record, tank: &Tank, parts: &[(Record, TankPart)]) -> Result<(), Error> {
        if parts.len() > MAX_TANK_PARTS {
            return Err(Error::TankParts {
                record,
                parts: parts.len(),
            });
        }
        let pose = Pose::from(tank.placement);
        let number = self
            .world
            .make_tank(pose, self.tables)
            .ok_or(Error::Full { record })?;
        for (record, part) in parts {
            let part = match Part::new(part.kind, part.number) {
                Ok(part) => part,
                Err(PartError::Kind(_)) => {
                    tt_formats::unknown_id!(
                        tt_formats::report::Scope::Level,
                        wanted "tank part kind",
                        part.kind,
                        key = record.index,
                        record = ?record,
                        tank = ?tank,
                        number = part.number
                    );
                    continue;
                }
                Err(source) => {
                    return Err(Error::Part {
                        record: *record,
                        source,
                    });
                }
            };
            let type_number = self
                .part_type(*record, part)?
                .ok_or(Error::NoType { record: *record })?;
            let model_bounds = self.bounds(*record, type_number)?;
            let made = part_object(
                self.world,
                part,
                (type_number, model_bounds),
                Pose::NEW,
                self.tables,
            );
            let child = self.add(
                *record,
                Object {
                    colour: radar_owner(part).map(radar_colour),
                    ..made
                },
            )?;
            self.world.put_on(number.index(), child.index(), self.tables);
        }
        self.world.place(number.index(), pose, self.tables.trig);
        self.world.flag_level_tank(number, tank.flags, self.players.len());
        Ok(())
    }

    /// A pickup of the type for its record's kind. It takes no flags from its record, starts
    /// in the air and unarmed, and turns in the frames of its type's picture animation
    /// ([`pickup_picture`]). The lowest of the record's pickup bits makes it timed, and as
    /// nothing gives a timed pickup a count, its count starts at 0.
    fn pickup(&mut self, record: Record, thing: &PlacedPickup) -> Result<(), Error> {
        const TIMED: u8 = 1;
        let pickup = Pickup {
            kind: thing.kind,
            steps_left: (thing.pickup_bits & TIMED != 0).then_some(0),
            armed: false,
        };
        let number = ObjectClass::Pickup
            .type_number(thing.kind.raw(), 0)
            .ok_or(Error::NoType { record })?;
        let bounds = self.bounds(record, number)?;
        let object = pickup_object(pickup, (number, bounds), Pose::from(thing.placement));
        self.add(record, object).map(drop)
    }

    /// A loose part, which is given the flags, position and turn of its record, and the
    /// record's part bits in place of those its maker left. A radar dish takes the type of its
    /// owner's era.
    fn loose_part(&mut self, record: Record, part: &LoosePart) -> Result<(), Error> {
        let number = self
            .part_type(record, part.part)?
            .ok_or(Error::NoType { record })?;
        let model_bounds = self.bounds(record, number)?;
        let pose = Pose::from(part.placement);
        let made = part_object(self.world, part.part, (number, model_bounds), pose, self.tables);
        let object = Object {
            flags: Flags::from_bits_retain(part.flags),
            marks: PartMarks {
                bits: PartBits::from_bits_retain(part.part_bits),
                ..made.marks
            },
            ..made
        };
        self.add(record, object).map(drop)
    }

    /// A boulder, which takes its record's flags, or a sheep. A sheep takes the flags its
    /// maker leaves, a strength of 1,024 and the record and fleece of the routine its
    /// `sheep_start` picks, then chooses its first step unless that routine left it infected.
    /// An ordinary sheep counts as a white sheep made.
    fn boulder_or_sheep(&mut self, record: Record, placed: &Placed) -> Result<(), Error> {
        let maker = SheepMaker::of(placed.sheep_start);
        let (kind, flags, side) = if placed.number == SHEEP {
            let (sheep, more) = maker.record();
            (Kind::Sheep(sheep), Flags::SHEEP | more, maker.side())
        } else {
            (
                Kind::Boulder(Boulder::new(placed.number)),
                Flags::from_bits_retain(placed.flags),
                Side::Anyone,
            )
        };
        let made = self.single(
            record,
            Single {
                kind,
                type_number: ObjectClass::BoulderOrSheep.type_number(0, placed.number),
                flags,
                side,
                placement: placed.placement,
            },
        )?;
        if matches!(kind, Kind::Sheep(_)) {
            self.world.start_sheep(made.index(), maker.fleece());
            if maker == SheepMaker::Ordinary {
                self.world.count_white_sheep();
            }
        }
        Ok(())
    }

    /// A length of wall or its end piece, of the type for its record's kind and number.
    fn wall(&mut self, record: Record, placed: &Placed) -> Result<(), Error> {
        self.single(
            record,
            Single {
                kind: Kind::Wall,
                type_number: ObjectClass::Wall.type_number(placed.kind, placed.number),
                flags: Flags::WALL,
                side: Side::Nobody,
                placement: placed.placement,
            },
        )
        .map(drop)
    }

    /// A crate, a barrel or a canister, of the type for its record's kind and number.
    fn crate_or_barrel(&mut self, record: Record, placed: &Placed) -> Result<(), Error> {
        self.single(
            record,
            Single {
                kind: Kind::Crate,
                type_number: ObjectClass::Crate.type_number(placed.kind, placed.number),
                flags: Flags::CRATE,
                side: Side::Nobody,
                placement: placed.placement,
            },
        )
        .map(drop)
    }

    /// A switch, which takes its record's flags, mode and time and starts off. Its box's lowest
    /// y is 0, and it shows the frames of its picture animation.
    fn switch(&mut self, record: Record, switch: &Switch) -> Result<(), Error> {
        self.single(
            record,
            Single {
                kind: Kind::Switch(crate::object::Switch {
                    mode: switch.mode.into(),
                    kind: switch.era,
                    on: false,
                    pressed: false,
                    time: switch.time,
                    count: 0,
                }),
                type_number: ObjectClass::Switch.type_number(switch.era, switch.mode),
                flags: Flags::from_bits_retain(switch.flags),
                side: Side::Nobody,
                placement: switch.placement,
            },
        )
        .map(drop)
    }
}

/// The player a radar dish belongs to: the dish's number is a player's.
fn radar_owner(part: Part) -> Option<Player> {
    match part {
        Part::Radar(player) => Some(Player::new(player)),
        _ => None,
    }
}

/// The colour given the radar of a tank of `owner` when the radar is fitted: entry 0 for the
/// player at the keyboard and the owner's colour for any other.
pub(crate) fn radar_colour(owner: Player) -> TeamColour {
    if owner == LOCAL_PLAYER {
        TeamColour::RADAR
    } else {
        TeamColour::Player(owner)
    }
}

/// Gives `object` the weight of its type in the mass table, its strength in the table of
/// hit points and its type's armour. An object with no type keeps what it comes with.
pub(crate) fn weigh(object: &mut Object, tables: &Tables<'_>) {
    if let Some(number) = object.type_number {
        object.weight = tables.masses.get(number).0;
        object.strength = tables.hit_points.get(number).0;
        object.armour = Armour::of(*tables.armour.get(number));
    }
}

/// The box of a thing of type `number`: its picture's when the type is drawn as one, and its
/// model's otherwise. `None` for a type with neither.
pub(crate) fn bounds_of(tables: &Tables<'_>, number: TypeNumber) -> Option<Bounds> {
    if let Some(picture) = tables.pictures.of_type(number) {
        return Some(Bounds::of_picture(picture.rectangle()));
    }
    tables.models.model(number).map(Bounds::of)
}

/// A loose part as its maker leaves it when no level record places it: at no position,
/// level, with the flags of a tank part. It is taken to start in the air, though whether the
/// maker leaves it there has not been worked out. `None` for a part whose type is not known
/// or has no model, which makes nothing.
pub(crate) fn loose_part(world: &World, part: Part, tables: &Tables<'_>) -> Option<Object> {
    let number = match part {
        Part::Radar(player) => radar_type_number(world.player_era(Player::new(player))?),
        other => other.type_number(),
    }?;
    let model_bounds = bounds_of(tables, number)?;
    let mut object = Object {
        aloft: true,
        ..part_object(world, part, (number, model_bounds), Pose::NEW, tables)
    };
    weigh(&mut object, tables);
    halve(world, &mut object, tables);
    Some(object)
}

/// A part of type `number` with the box of its model `model_bounds`, at `pose`, as all the
/// part makers leave it before its weight: the flags of a tank part, the box its kind
/// widens, the radar's owner and colour entry 0, and the side of its owner or anyone's. A
/// part of an era other than the keyboard player's runs out in 600 steps.
fn part_object(
    world: &World,
    part: Part,
    (number, model_bounds): (TypeNumber, Bounds),
    pose: Pose,
    tables: &Tables<'_>,
) -> Object {
    let marks = if world.runs_out(part, tables) {
        PartMarks::RUNNING_OUT
    } else {
        PartMarks::NEW
    };
    Object {
        type_number: Some(number),
        model: Some(number),
        flags: Flags::PART,
        bounds: part_bounds(part, model_bounds),
        model_bounds,
        owner: radar_owner(part),
        colour: radar_owner(part).map(|_| TeamColour::RADAR),
        side: part_side(part),
        marks,
        ..Object::new(Kind::Part(part), pose)
    }
}

/// Halves the strength of a new part as each of the four part makers does: in a standard
/// game a part whose era is not the keyboard player's starts with its strength halved,
/// rounded down ([`World::halves`]).
fn halve(world: &World, object: &mut Object, tables: &Tables<'_>) {
    if let Kind::Part(part) = object.kind
        && world.halves(part, tables)
    {
        object.strength = object.strength.div_euclid(2);
    }
}

/// A pickup of type `kind` as its maker leaves it when no level record places it: in the air,
/// lasting, unarmed and turning in the frames of its picture animation. `None` for a type
/// with no picture.
pub(crate) fn pickup(kind: PickupType, tables: &Tables<'_>) -> Option<Object> {
    let number = ObjectClass::Pickup.type_number(kind.raw(), 0)?;
    let bounds = bounds_of(tables, number)?;
    let pickup = Pickup {
        kind,
        steps_left: None,
        armed: false,
    };
    let mut object = pickup_object(pickup, (number, bounds), Pose::NEW);
    weigh(&mut object, tables);
    Some(object)
}

/// A pickup of type `number` with the box `bounds`, at `pose`, as both pickup makers leave it
/// before its weight: anyone's, in the air and turning in the frames of its picture
/// animation.
fn pickup_object(pickup: Pickup, (number, bounds): (TypeNumber, Bounds), pose: Pose) -> Object {
    Object {
        type_number: Some(number),
        model: Some(number),
        flags: Flags::PICKUP,
        bounds,
        model_bounds: bounds,
        side: Side::Anyone,
        aloft: true,
        frames: Frames::Shown,
        picture: pickup_picture(pickup.kind),
        ..Object::new(Kind::Pickup(pickup), pose)
    }
}

/// The picture animation a pickup's maker starts for its type: 72 to 77 for types 0 to 5, 94
/// for type 6 and 78 to 82 for types 7 to 11. Each repeats, and its frames show the pickup
/// turning.
fn pickup_picture(kind: PickupType) -> Option<Picture> {
    picture::pickup(kind).and_then(Picture::start)
}

/// The box of a part whose model's box is `model`: the makers of wheels, engines and weapons
/// widen it, and the radar's maker leaves it.
fn part_bounds(part: Part, model: Bounds) -> Bounds {
    match part.kind() {
        PartKind::Radar => model,
        PartKind::Wheels | PartKind::Engine | PartKind::Weapon => model.widened(),
    }
}

/// Warns of each of the four unused arrays that has records, which make nothing.
fn warn_of_unused_arrays(objects: &Objects<'_>) {
    for array in [Array::Unused4, Array::Unused8, Array::Unused14, Array::Unused19] {
        let records = objects.array(array);
        if !records.is_empty() {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "object array",
                array.raw(),
                key = (),
                records = records.len(),
                late_arrays_created = objects.creates_late_arrays()
            );
        }
    }
}

/// Makes every object the arrays of `objects` are known to make.
pub(crate) fn all(
    world: &mut World,
    objects: &Objects<'_>,
    players: &[level::Player],
    tables: &Tables<'_>,
) -> Result<(), Error> {
    let mut maker = Maker {
        world,
        players,
        tables,
    };
    let record = |array: Array| move |index: usize| Record { array, index };
    warn_of_unused_arrays(objects);
    for (part, record) in objects
        .loose_parts()
        .iter()
        .zip((0..).map(record(Array::LooseParts)))
    {
        maker.loose_part(record, part)?;
    }
    for (placed, record) in objects
        .boulders_and_sheep()
        .zip((0..).map(record(Array::BouldersAndSheep)))
    {
        if placed.kind <= BOULDERS_AND_SHEEP_FAULTS {
            maker.boulder_or_sheep(record, &placed)?;
        }
        if placed.kind >= BOULDERS_AND_SHEEP_FAULTS {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "boulder or sheep record kind",
                placed.kind,
                key = record.index,
                record = ?record,
                number = placed.number
            );
        }
    }
    for (crane, record) in objects.cranes().iter().zip((0..).map(record(Array::Cranes))) {
        maker.crane(record, crane)?;
    }
    let mut parts = objects
        .tank_parts()
        .iter()
        .copied()
        .zip((0..).map(record(Array::TankParts)));
    for (tank, record) in objects.tanks().iter().zip((0..).map(record(Array::Tanks))) {
        let own: Vec<(Record, TankPart)> = parts
            .by_ref()
            .take(usize::from(tank.part_count))
            .map(|(part, record)| (record, part))
            .collect();
        if own.len() < usize::from(tank.part_count) {
            return Err(Error::NoParts {
                record,
                parts: objects.tank_parts().len(),
            });
        }
        maker.tank(record, tank, &own)?;
    }
    for (thing, record) in objects.pickups().zip((0..).map(record(Array::Pickups))) {
        maker.pickup(record, &thing)?;
    }
    if !objects.creates_late_arrays() {
        return Ok(());
    }
    for (placed, record) in objects.gates().zip((0..).map(record(Array::Gates))) {
        maker.gate(record, &placed)?;
    }
    for (placed, record) in objects.walls().zip((0..).map(record(Array::Walls))) {
        maker.wall(record, &placed)?;
    }
    for (switch, record) in objects.switches().zip((0..).map(record(Array::Switches))) {
        maker.switch(record, &switch)?;
    }
    for (placed, record) in objects.laid_shots().zip((0..).map(record(Array::LaidShots))) {
        maker.laid_shot(record, &placed)?;
    }
    for (placed, record) in objects.crates().zip((0..).map(record(Array::Crates))) {
        maker.crate_or_barrel(record, &placed)?;
    }
    for (machine, record) in objects.part_o_matics().zip((0..).map(record(Array::PartOMatics))) {
        maker.part_o_matic(record, &machine)?;
    }
    maker.world.make_sprites(objects.terrain_sprites(), tables)?;
    for (placed, record) in objects
        .transmitters_and_receivers()
        .zip((0..).map(record(Array::TransmittersAndReceivers)))
    {
        if placed.receiver == 0 {
            maker.transmitter(record, &placed)?;
        } else {
            maker.receiver(record, &placed)?;
        }
    }
    for (turret, record) in objects.turrets().zip((0..).map(record(Array::Turrets))) {
        maker.turret(record, &turret)?;
    }
    Ok(())
}
