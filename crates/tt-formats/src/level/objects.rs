//! The object section of a level: two count headers and 19 arrays of fixed-size records.

use std::convert::Infallible;

use super::machine::PartOMatic;
use super::placement::{Placement, Position};
use super::{Error, check_version, reserved};
use crate::bytes::Reader;
use crate::era::EraNumber;
use crate::objects::{Part, PartError};
use crate::parse::Parse;
use crate::pickup::PickupType;
use crate::player::Player;
use crate::raw::{Unknown, raw_enum};
use crate::record::{self, Fields, Record, RecordBytes};

raw_enum! {
    /// One of the 19 arrays, by its place in the file. The four that no level on the disc
    /// uses keep only their record size and count, so the reader can step over them.
    pub enum Array(u8) as "object array" {
        /// Tank parts lying loose on the map.
        LooseParts = 1,
        /// Boulders and sheep.
        BouldersAndSheep = 2,
        /// Cranes.
        Cranes = 3,
        /// No level on the disc has a record. The original would make a part-o-matic
        /// of each, with less set-up than it gives one of [`Array::PartOMatics`].
        Unused4 = 4,
        /// Tanks.
        Tanks = 5,
        /// The parts of the tanks.
        TankParts = 6,
        /// Pickups, things of class 20 drawn as flat pictures.
        Pickups = 7,
        /// No level on the disc has a record. The original loads the records and
        /// nothing reads them after.
        Unused8 = 8,
        /// Gates.
        Gates = 9,
        /// Lengths of wall.
        Walls = 10,
        /// Switches.
        Switches = 11,
        /// Mines, Hidden Mines and Bombs (projectiles 49 to 51) lying in the level.
        LaidShots = 12,
        /// Crates, barrels and canisters.
        Crates = 13,
        /// No level on the disc has a record. The original would treat each as a
        /// record of [`Array::PartOMatics`] with a longer list of parts.
        Unused14 = 14,
        /// Part-o-matics.
        PartOMatics = 15,
        /// Terrain sprites.
        TerrainSprites = 16,
        /// Transmitters and receivers.
        TransmittersAndReceivers = 17,
        /// Turrets, a holder of three stacked pieces.
        Turrets = 18,
        /// No level on the disc has a record. The original would run
        /// [`TriggerAction::CloseObject`](super::TriggerAction::CloseObject) on the object each
        /// record names.
        Unused19 = 19,
    }
}

/// Which of the two count headers holds an array's count.
#[derive(Clone, Copy)]
enum CountHeader {
    First,
    Second,
}

/// How wide an array's count is.
#[derive(Clone, Copy)]
enum CountWidth {
    Byte,
    Word,
}

/// An array's record size and where its count is.
#[derive(Clone, Copy)]
struct Shape {
    record_bytes: usize,
    header: CountHeader,
    count_at: usize,
    width: CountWidth,
}

const fn shape(record_bytes: usize, header: CountHeader, count_at: usize, width: CountWidth) -> Shape {
    Shape {
        record_bytes,
        header,
        count_at,
        width,
    }
}

impl Array {
    /// How many arrays the section has.
    pub const COUNT: usize = Self::ALL.len();

    /// The size of one of the array's records in bytes.
    #[must_use]
    pub const fn record_bytes(self) -> usize {
        self.shape().record_bytes
    }

    const fn index(self) -> usize {
        self as usize - 1
    }

    const fn shape(self) -> Shape {
        use CountHeader::{First, Second};
        use CountWidth::{Byte, Word};
        match self {
            Self::LooseParts => shape(36, First, 10, Word),
            Self::BouldersAndSheep => shape(32, First, 8, Word),
            Self::Cranes => shape(32, First, 0, Byte),
            Self::Unused4 => shape(92, First, 2, Byte),
            Self::Tanks => shape(36, First, 12, Word),
            Self::TankParts => shape(36, First, 14, Word),
            Self::Pickups => shape(84, First, 3, Byte),
            Self::Unused8 => shape(32, First, 4, Byte),
            Self::Gates => shape(32, Second, 0, Byte),
            Self::Walls => shape(32, Second, 2, Word),
            Self::Switches => shape(36, Second, 4, Byte),
            Self::LaidShots => shape(32, Second, 6, Word),
            Self::Crates => shape(32, Second, 12, Byte),
            Self::Unused14 => shape(296, Second, 14, Byte),
            Self::PartOMatics => shape(552, Second, 13, Byte),
            Self::TerrainSprites => shape(12, Second, 16, Word),
            Self::TransmittersAndReceivers => shape(32, Second, 15, Byte),
            Self::Turrets => shape(32, Second, 1, Byte),
            Self::Unused19 => shape(4, Second, 8, Byte),
        }
    }
}

/// The two count headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Headers {
    first: [u8; Headers::FIRST_BYTES],
    second: [u8; Headers::SECOND_BYTES],
}

impl Headers {
    const FIRST_BYTES: usize = 24;
    const SECOND_BYTES: usize = 20;

    /// Where the first header holds the format version.
    const FIRST_VERSION_AT: usize = 5;

    /// Where the first header holds the byte that gates the creation of arrays 9 to 19.
    const LATE_ARRAYS_AT: usize = 6;

    /// Where the second header holds the format version.
    const SECOND_VERSION_AT: usize = 10;

    fn count(&self, array: Array) -> usize {
        let shape = array.shape();
        let header: &[u8] = match shape.header {
            CountHeader::First => &self.first,
            CountHeader::Second => &self.second,
        };
        let low = header[shape.count_at];
        match shape.width {
            CountWidth::Byte => usize::from(low),
            CountWidth::Word => usize::from(u16::from_le_bytes([low, header[shape.count_at + 1]])),
        }
    }

    /// Checks the two version bytes, and that every byte with no known use is 0.
    fn check(&self) -> Result<(), Error> {
        check_version("first object header", self.first[Self::FIRST_VERSION_AT])?;
        check_version("second object header", self.second[Self::SECOND_VERSION_AT])?;
        let mut first = self.first;
        let mut second = self.second;
        first[Self::FIRST_VERSION_AT] = 0;
        first[Self::LATE_ARRAYS_AT] = 0;
        second[Self::SECOND_VERSION_AT] = 0;
        for array in Array::ALL {
            let shape = array.shape();
            let header: &mut [u8] = match shape.header {
                CountHeader::First => &mut first,
                CountHeader::Second => &mut second,
            };
            let width = match shape.width {
                CountWidth::Byte => 1,
                CountWidth::Word => 2,
            };
            header[shape.count_at..shape.count_at + width].fill(0);
        }
        for spare in first.iter().chain(&second) {
            reserved("a spare byte of the object headers", *spare)?;
        }
        Ok(())
    }
}

/// The records of one array, as the blob holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Records<'a> {
    record_bytes: usize,
    data: &'a [u8],
}

impl<'a> Records<'a> {
    /// The size of one record.
    #[must_use]
    pub fn record_bytes(&self) -> usize {
        self.record_bytes
    }

    /// How many records the array has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len() / self.record_bytes
    }

    /// Whether the array has no records.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// The records in file order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &'a [u8]> + use<'a> {
        self.data.chunks_exact(self.record_bytes)
    }
}

/// A record of one of the arrays whose layout is established.
pub(super) trait ArrayRecord: Record {
    const ARRAY: Array;
}

/// The bytes of the records of `R`'s array. A record type whose size is not its array's does
/// not compile.
fn records_of<'a, R: ArrayRecord>(arrays: &[Records<'a>; Array::COUNT]) -> &'a [R::Bytes] {
    const { assert!(record::size_of::<R>() == R::ARRAY.record_bytes()) };
    let (records, _) = R::Bytes::split(arrays[R::ARRAY.index()].data);
    records
}

/// Reads every record of `records`, which `array` holds, or gives the first whose turn has an
/// order above 6.
fn read_placed<R: Record<Error = Unknown>>(array: Array, records: &[R::Bytes]) -> Result<Vec<R>, Error> {
    record::try_read_all(records).map_err(|(index, source)| Error::TurnOrder { array, index, source })
}

/// Checks the turn order of every record of `records`, which `array` holds.
fn check_turns<R: Record<Error = Unknown>>(array: Array, records: &[R::Bytes]) -> Result<(), Error> {
    records.iter().enumerate().try_for_each(|(index, bytes)| {
        R::read(bytes)
            .map(drop)
            .map_err(|source| Error::TurnOrder { array, index, source })
    })
}

/// Reads a record whose turn order [`read`] has checked.
fn checked<R: Record<Error = Unknown>>(bytes: &R::Bytes) -> R {
    R::read(bytes).unwrap_or_else(|unknown| unreachable!("read checks every turn order: {unknown}"))
}

/// What can be wrong with a record of the loose parts array (1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LoosePartError {
    /// The record's kind and number name no part.
    #[error(transparent)]
    Part(#[from] PartError),
    /// The record's turn has an order above 6.
    #[error(transparent)]
    TurnOrder(#[from] Unknown),
}

/// A tank part lying loose on the map: a record of array 1, from which the game creates one
/// object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LoosePart {
    /// The new object's flags, set before it is placed.
    pub flags: u32,
    /// Byte 4: the new part's part bits, which replace whatever its maker set.
    pub part_bits: u8,
    /// Where the part lies and how it is turned.
    pub placement: Placement,
    /// Which part it is. A radar's number is the player that owns it.
    pub part: Part,
}

impl LoosePart {
    const FLAGS_AT: usize = 0;
    const PART_BITS_AT: usize = 4;
    const PLACEMENT_AT: usize = 8;
    const KIND_AT: usize = 32;
    const NUMBER_AT: usize = 33;
}

impl Record for LoosePart {
    const NAME: &'static str = "loose part array";
    type Bytes = [u8; 36];
    type Error = LoosePartError;

    fn read(bytes: &Self::Bytes) -> Result<Self, LoosePartError> {
        Ok(Self {
            flags: bytes.u32_at::<{ Self::FLAGS_AT }>(),
            part_bits: bytes.u8_at::<{ Self::PART_BITS_AT }>(),
            placement: Placement::read(bytes.bytes_at::<{ Self::PLACEMENT_AT }, { Placement::BYTES }>())?,
            part: Part::new(
                bytes.u8_at::<{ Self::KIND_AT }>(),
                bytes.u8_at::<{ Self::NUMBER_AT }>(),
            )?,
        })
    }
}

impl ArrayRecord for LoosePart {
    const ARRAY: Array = Array::LooseParts;
}

/// A crane: a record of array 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Crane {
    /// Where the crane stands. The game replaces the height with a fixed one on one of the two
    /// objects it places.
    pub position: Position,
    /// Byte 25: the player whose crane it is.
    pub owner: Player,
}

impl Crane {
    const X_AT: usize = 0;
    const HEIGHT_AT: usize = 4;
    const Z_AT: usize = 8;
    const OWNER_AT: usize = 25;
}

impl Record for Crane {
    const NAME: &'static str = "crane array";
    type Bytes = [u8; 32];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            position: [
                bytes.fixed_at::<{ Self::X_AT }>(),
                bytes.fixed_at::<{ Self::HEIGHT_AT }>(),
                bytes.fixed_at::<{ Self::Z_AT }>(),
            ],
            owner: Player::new(bytes.u8_at::<{ Self::OWNER_AT }>()),
        })
    }
}

impl ArrayRecord for Crane {
    const ARRAY: Array = Array::Cranes;
}

/// A tank: a record of array 5. The game makes one tank of it and gives the tank the next
/// `part_count` records of array 6 as its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tank {
    /// The flags of the tank's driver, taken whole.
    pub flags: u32,
    /// Where the tank stands and how it is turned.
    pub placement: Placement,
    /// How many records of array 6 are the tank's parts.
    pub part_count: u8,
}

impl Tank {
    const FLAGS_AT: usize = 0;
    const PLACEMENT_AT: usize = LoosePart::PLACEMENT_AT;
    const PART_COUNT_AT: usize = 33;
}

impl Record for Tank {
    const NAME: &'static str = "tank array";
    type Bytes = [u8; 36];
    type Error = Unknown;

    fn read(bytes: &Self::Bytes) -> Result<Self, Unknown> {
        Ok(Self {
            flags: bytes.u32_at::<{ Self::FLAGS_AT }>(),
            placement: Placement::read(bytes.bytes_at::<{ Self::PLACEMENT_AT }, { Placement::BYTES }>())?,
            part_count: bytes.u8_at::<{ Self::PART_COUNT_AT }>(),
        })
    }
}

impl ArrayRecord for Tank {
    const ARRAY: Array = Array::Tanks;
}

/// One part of a tank: a record of array 6, with a kind and a number where a loose part has
/// its own. A kind above 3 makes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TankPart {
    /// The kind byte: 0 for wheels, 1 for an engine, 2 for a weapon and 3 for a radar dish.
    pub kind: u8,
    /// The number byte, which for a radar dish is the player that owns it.
    pub number: u8,
}

impl TankPart {
    const KIND_AT: usize = LoosePart::KIND_AT;
    const NUMBER_AT: usize = LoosePart::NUMBER_AT;
}

impl Record for TankPart {
    const NAME: &'static str = "tank part array";
    type Bytes = [u8; 36];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            kind: bytes.u8_at::<{ Self::KIND_AT }>(),
            number: bytes.u8_at::<{ Self::NUMBER_AT }>(),
        })
    }
}

impl ArrayRecord for TankPart {
    const ARRAY: Array = Array::TankParts;
}

/// A pickup placed in the level: a record of the pickups array (7), of which the game makes one
/// object of class 20. No object flags are taken from the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlacedPickup {
    /// Byte 0: the pickup's type, which also picks its type within class 20.
    pub kind: PickupType,
    /// Byte 4: the pickup's own bits, of which bit 0 makes it timed.
    pub pickup_bits: u8,
    /// Where the thing stands and how it is turned.
    pub placement: Placement,
}

impl PlacedPickup {
    const KIND_AT: usize = 0;
    const PICKUP_BITS_AT: usize = 4;
    const PLACEMENT_AT: usize = 12;
}

impl Record for PlacedPickup {
    const NAME: &'static str = "pickup array";
    type Bytes = [u8; 84];
    type Error = Unknown;

    fn read(bytes: &Self::Bytes) -> Result<Self, Unknown> {
        Ok(Self {
            kind: PickupType::from(bytes.u8_at::<{ Self::KIND_AT }>()),
            pickup_bits: bytes.u8_at::<{ Self::PICKUP_BITS_AT }>(),
            placement: Placement::read(bytes.bytes_at::<{ Self::PLACEMENT_AT }, { Placement::BYTES }>())?,
        })
    }
}

impl ArrayRecord for PlacedPickup {
    const ARRAY: Array = Array::Pickups;
}

/// A thing standing on the map: a record of array 2, 9, 10, 12 or 13, which share one layout. Each
/// becomes one object, placed at the record's position and turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placed {
    /// Flag bits. The creator of a boulder copies them to the new object.
    pub flags: u32,
    /// Where the thing stands and how it is turned.
    pub placement: Placement,
    /// Byte 28, the kind the type lookup is given: the era of a gate or a wall, the kind of a
    /// crate, and the owner of a Hidden Mine (projectile 50). For a boulder or a sheep it picks
    /// the path: 0 makes the thing and any value above 1 skips the record.
    pub kind: u8,
    /// Byte 29, the number the type lookup is given: 0 for a boulder and 4 for a sheep, 0 for
    /// a length of wall and 1 for its end piece, and the projectile's number, 49 to 51. Gates
    /// and crates do not read it.
    pub number: u8,
    /// The word at offset 30, read for a sheep only: its lowest set bit of 0 to 2 picks how the
    /// sheep starts.
    pub sheep_start: u16,
}

impl Placed {
    /// The arrays with this layout that are read into [`Placed`] records.
    const ARRAYS: [Array; 5] = [
        Array::BouldersAndSheep,
        Array::Gates,
        Array::Walls,
        Array::LaidShots,
        Array::Crates,
    ];

    const FLAGS_AT: usize = 0;
    const PLACEMENT_AT: usize = 4;
    const KIND_AT: usize = 28;
    const NUMBER_AT: usize = 29;
    const SHEEP_START_AT: usize = 30;

    /// The records of `array`, which must be one of [`Placed::ARRAYS`].
    fn of<'a>(
        arrays: &[Records<'a>; Array::COUNT],
        array: Array,
    ) -> impl ExactSizeIterator<Item = Self> + use<'a> {
        Self::records(arrays, array).iter().map(checked)
    }

    /// The bytes of the records of `array`, which must be one of [`Placed::ARRAYS`].
    fn records<'a>(arrays: &[Records<'a>; Array::COUNT], array: Array) -> &'a [<Self as Record>::Bytes] {
        const {
            let mut index = 0;
            while index < Placed::ARRAYS.len() {
                assert!(Placed::ARRAYS[index].record_bytes() == record::size_of::<Placed>());
                index += 1;
            }
        };
        debug_assert!(Self::ARRAYS.contains(&array));
        let (records, _) = <Self as Record>::Bytes::split(arrays[array.index()].data);
        records
    }
}

impl Record for Placed {
    const NAME: &'static str = "object array";
    type Bytes = [u8; 32];
    type Error = Unknown;

    fn read(bytes: &Self::Bytes) -> Result<Self, Unknown> {
        Ok(Self {
            flags: bytes.u32_at::<{ Self::FLAGS_AT }>(),
            placement: Placement::read(bytes.bytes_at::<{ Self::PLACEMENT_AT }, { Placement::BYTES }>())?,
            kind: bytes.u8_at::<{ Self::KIND_AT }>(),
            number: bytes.u8_at::<{ Self::NUMBER_AT }>(),
            sheep_start: bytes.u16_at::<{ Self::SHEEP_START_AT }>(),
        })
    }
}

/// A switch: a record of array 11, from which the game makes one object of class 25. Its types are
/// drawn as the flat pictures the developers' text names switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Switch {
    /// Flag bits, copied to the new object.
    pub flags: u32,
    /// Where it lies and how it is turned.
    pub placement: Placement,
    /// Byte 28: the switch's era, 0 to 3, or 4 for the shared set's type.
    pub era: u8,
    /// Byte 29: the switch's mode, 0 once, 1 toggle and 2 timed.
    pub mode: u8,
    /// The word at offset 32: the steps a toggle ignores presses for, and a timed switch stays
    /// on.
    pub time: u16,
}

impl Switch {
    const FLAGS_AT: usize = 0;
    const PLACEMENT_AT: usize = 4;
    const ERA_AT: usize = 28;
    const MODE_AT: usize = 29;
    const TIME_AT: usize = 32;
}

impl Record for Switch {
    const NAME: &'static str = "switch array";
    type Bytes = [u8; 36];
    type Error = Unknown;

    fn read(bytes: &Self::Bytes) -> Result<Self, Unknown> {
        Ok(Self {
            flags: bytes.u32_at::<{ Self::FLAGS_AT }>(),
            placement: Placement::read(bytes.bytes_at::<{ Self::PLACEMENT_AT }, { Placement::BYTES }>())?,
            era: bytes.u8_at::<{ Self::ERA_AT }>(),
            mode: bytes.u8_at::<{ Self::MODE_AT }>(),
            time: bytes.u16_at::<{ Self::TIME_AT }>(),
        })
    }
}

impl ArrayRecord for Switch {
    const ARRAY: Array = Array::Switches;
}

/// A transmitter or a receiver: a record of array 17. The game makes a transmitter of a record
/// whose `receiver` byte is 0, and a receiver of any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TransmitterOrReceiver {
    /// Where it stands and how it is turned.
    pub placement: Placement,
    /// Byte 24: 0 makes a transmitter (kind 17), and any other value a receiver (kind 30)
    /// with its three pieces.
    pub receiver: u8,
    /// Byte 25: not 0 starts the new object closed, and 0 open.
    pub starts_closed: u8,
    /// Byte 26: the era, 0 to 4, which picks the type of a transmitter and of each piece of a
    /// receiver.
    pub era: EraNumber,
}

impl TransmitterOrReceiver {
    const PLACEMENT_AT: usize = 0;
    const RECEIVER_AT: usize = 24;
    const STARTS_CLOSED_AT: usize = 25;
    const ERA_AT: usize = 26;
}

impl Record for TransmitterOrReceiver {
    const NAME: &'static str = "array of transmitters and receivers";
    type Bytes = [u8; 32];
    type Error = Unknown;

    fn read(bytes: &Self::Bytes) -> Result<Self, Unknown> {
        Ok(Self {
            placement: Placement::read(bytes.bytes_at::<{ Self::PLACEMENT_AT }, { Placement::BYTES }>())?,
            receiver: bytes.u8_at::<{ Self::RECEIVER_AT }>(),
            starts_closed: bytes.u8_at::<{ Self::STARTS_CLOSED_AT }>(),
            era: EraNumber::from(bytes.u8_at::<{ Self::ERA_AT }>()),
        })
    }
}

impl ArrayRecord for TransmitterOrReceiver {
    const ARRAY: Array = Array::TransmittersAndReceivers;
}

/// A turret, the game's Boss Floss: a record of array 18, where a holder and its three stacked
/// pieces are placed. Bytes 22 to 31 are not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Turret {
    /// Where it stands, with the height used as it is, and how it is turned.
    pub placement: Placement,
}

impl Turret {
    const PLACEMENT_AT: usize = 0;
}

impl Record for Turret {
    const NAME: &'static str = "turret array";
    type Bytes = [u8; 32];
    type Error = Unknown;

    fn read(bytes: &Self::Bytes) -> Result<Self, Unknown> {
        Ok(Self {
            placement: Placement::read(bytes.bytes_at::<{ Self::PLACEMENT_AT }, { Placement::BYTES }>())?,
        })
    }
}

impl ArrayRecord for Turret {
    const ARRAY: Array = Array::Turrets;
}

/// A piece of scenery: a record of array 16, from which the game creates one sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TerrainSprite {
    /// The x position in map points. The game reads only the low byte.
    pub x: u16,
    /// The y position in map points, which is the map's z.
    pub y: u16,
    /// The 32-bit value at offset 4, which nothing reads: 1 or 17 on the retail disc.
    pub unused_4: u32,
    /// The sprite type. The game reads only the low byte.
    pub sprite_type: u32,
}

impl TerrainSprite {
    /// The most sprites the game keeps.
    pub const MAX: usize = 512;

    const X_AT: usize = 0;
    const Y_AT: usize = 2;
    const UNUSED_4_AT: usize = 4;
    const SPRITE_TYPE_AT: usize = 8;
}

impl Record for TerrainSprite {
    const NAME: &'static str = "terrain sprite array";
    type Bytes = [u8; 12];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            x: bytes.u16_at::<{ Self::X_AT }>(),
            y: bytes.u16_at::<{ Self::Y_AT }>(),
            unused_4: bytes.u32_at::<{ Self::UNUSED_4_AT }>(),
            sprite_type: bytes.u32_at::<{ Self::SPRITE_TYPE_AT }>(),
        })
    }
}

impl ArrayRecord for TerrainSprite {
    const ARRAY: Array = Array::TerrainSprites;
}

/// The object section of a level.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Objects<'a> {
    headers: Headers,
    arrays: [Records<'a>; Array::COUNT],
    loose_parts: Vec<LoosePart>,
    cranes: Vec<Crane>,
    tanks: Vec<Tank>,
    tank_parts: Vec<TankPart>,
    terrain_sprites: Vec<TerrainSprite>,
}

impl<'a> Objects<'a> {
    /// Whether the game creates objects from arrays 9 to 19, which it does only when byte 6 of
    /// the first header is not 0.
    #[must_use]
    pub fn creates_late_arrays(&self) -> bool {
        self.headers.first[Headers::LATE_ARRAYS_AT] != 0
    }

    /// The raw records of `array`.
    #[must_use]
    pub fn array(&self, array: Array) -> Records<'a> {
        self.arrays[array.index()]
    }

    /// The loose tank parts of array 1.
    #[must_use]
    pub fn loose_parts(&self) -> &[LoosePart] {
        &self.loose_parts
    }

    /// The cranes of array 3.
    #[must_use]
    pub fn cranes(&self) -> &[Crane] {
        &self.cranes
    }

    /// The tanks of array 5.
    #[must_use]
    pub fn tanks(&self) -> &[Tank] {
        &self.tanks
    }

    /// The parts of array 6, every tank's one after another in the order of the tanks.
    #[must_use]
    pub fn tank_parts(&self) -> &[TankPart] {
        &self.tank_parts
    }

    /// The pickups of array 7.
    pub fn pickups(&self) -> impl ExactSizeIterator<Item = PlacedPickup> + use<'a> {
        records_of::<PlacedPickup>(&self.arrays).iter().map(checked)
    }

    /// The part-o-matics of array 15.
    pub fn part_o_matics(&self) -> impl ExactSizeIterator<Item = PartOMatic> + use<'a> {
        records_of::<PartOMatic>(&self.arrays).iter().map(checked)
    }

    /// The terrain sprites of array 16.
    #[must_use]
    pub fn terrain_sprites(&self) -> &[TerrainSprite] {
        &self.terrain_sprites
    }

    /// The boulders and sheep of array 2.
    pub fn boulders_and_sheep(&self) -> impl ExactSizeIterator<Item = Placed> + use<'a> {
        Placed::of(&self.arrays, Array::BouldersAndSheep)
    }

    /// The gates of array 9.
    pub fn gates(&self) -> impl ExactSizeIterator<Item = Placed> + use<'a> {
        Placed::of(&self.arrays, Array::Gates)
    }

    /// The lengths of wall of array 10.
    pub fn walls(&self) -> impl ExactSizeIterator<Item = Placed> + use<'a> {
        Placed::of(&self.arrays, Array::Walls)
    }

    /// The projectiles of array 12 that lie in the level.
    pub fn laid_shots(&self) -> impl ExactSizeIterator<Item = Placed> + use<'a> {
        Placed::of(&self.arrays, Array::LaidShots)
    }

    /// The crates, barrels and canisters of array 13.
    pub fn crates(&self) -> impl ExactSizeIterator<Item = Placed> + use<'a> {
        Placed::of(&self.arrays, Array::Crates)
    }

    /// The switches of array 11.
    pub fn switches(&self) -> impl ExactSizeIterator<Item = Switch> + use<'a> {
        records_of::<Switch>(&self.arrays).iter().map(checked)
    }

    /// The transmitters and receivers of array 17.
    pub fn transmitters_and_receivers(
        &self,
    ) -> impl ExactSizeIterator<Item = TransmitterOrReceiver> + use<'a> {
        records_of::<TransmitterOrReceiver>(&self.arrays)
            .iter()
            .map(checked)
    }

    /// The turrets of array 18.
    pub fn turrets(&self) -> impl ExactSizeIterator<Item = Turret> + use<'a> {
        records_of::<Turret>(&self.arrays).iter().map(checked)
    }
}

impl<'a> Parse<'a> for Objects<'a> {
    type Error = Error;

    /// Parses an object section on its own, which must end on the last record's last byte.
    fn parse(section: &'a [u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(section);
        let objects = read(&mut reader)?;
        if !reader.is_empty() {
            return Err(Error::Trailing(reader.remaining()));
        }
        Ok(objects)
    }
}

/// An object section that holds `arrays`, each a list of whole records, for tests. Both
/// headers carry the format version and the byte that has arrays 9 to 19 created.
///
/// # Panics
///
/// When a record is not the size of its array's, an array is named twice, a count does not fit
/// its field, or array 6 has records and array 5 none.
#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub fn section(arrays: &[(Array, &[&[u8]])]) -> Vec<u8> {
    let mut headers = Headers {
        first: [0; Headers::FIRST_BYTES],
        second: [0; Headers::SECOND_BYTES],
    };
    headers.first[Headers::FIRST_VERSION_AT] = super::FORMAT_VERSION;
    headers.first[Headers::LATE_ARRAYS_AT] = 1;
    headers.second[Headers::SECOND_VERSION_AT] = super::FORMAT_VERSION;
    let mut records = Vec::new();
    for array in Array::ALL {
        let mut listed = arrays.iter().filter(|(listed, _)| *listed == array);
        let list = listed.next().map_or(&[][..], |(_, list)| *list);
        assert!(listed.next().is_none(), "{array:?} is listed twice");
        let shape = array.shape();
        let header: &mut [u8] = match shape.header {
            CountHeader::First => &mut headers.first,
            CountHeader::Second => &mut headers.second,
        };
        let count = u16::try_from(list.len())
            .expect("the count fits 16 bits")
            .to_le_bytes();
        match shape.width {
            CountWidth::Byte => {
                assert_eq!(count[1], 0, "{array:?} has a one-byte count");
                header[shape.count_at] = count[0];
            }
            CountWidth::Word => header[shape.count_at..shape.count_at + 2].copy_from_slice(&count),
        }
        for record in list {
            assert_eq!(record.len(), shape.record_bytes, "a record of {array:?}");
            records.extend_from_slice(record);
        }
    }
    let has = |array: Array| headers.count(array) > 0;
    assert!(
        has(Array::Tanks) || !has(Array::TankParts),
        "array 6 needs array 5"
    );
    [&headers.first[..], &headers.second[..], &records].concat()
}

/// Reads the two headers and the arrays they size, as the game does. Array 6 is read only when
/// array 5 has records.
pub(super) fn read<'a>(reader: &mut Reader<'a>) -> Result<Objects<'a>, Error> {
    let headers = Headers {
        first: reader.array()?,
        second: reader.array()?,
    };
    headers.check()?;
    let mut arrays = [Records {
        record_bytes: 1,
        data: &[],
    }; Array::COUNT];
    for array in Array::ALL {
        let skipped = array == Array::TankParts && arrays[Array::Tanks.index()].is_empty();
        let count = if skipped { 0 } else { headers.count(array) };
        let record_bytes = array.record_bytes();
        arrays[array.index()] = Records {
            record_bytes,
            data: reader.bytes(count * record_bytes)?,
        };
    }
    let loose_parts =
        record::try_read_all(records_of::<LoosePart>(&arrays)).map_err(|(index, source)| match source {
            LoosePartError::Part(source) => Error::LoosePart { index, source },
            LoosePartError::TurnOrder(source) => Error::TurnOrder {
                array: Array::LooseParts,
                index,
                source,
            },
        })?;
    let tanks = read_placed(Array::Tanks, records_of::<Tank>(&arrays))?;
    check_turns::<PlacedPickup>(Array::Pickups, records_of::<PlacedPickup>(&arrays))?;
    for array in Placed::ARRAYS {
        check_turns::<Placed>(array, Placed::records(&arrays, array))?;
    }
    check_turns::<Switch>(Array::Switches, records_of::<Switch>(&arrays))?;
    check_turns::<PartOMatic>(Array::PartOMatics, records_of::<PartOMatic>(&arrays))?;
    check_turns::<TransmitterOrReceiver>(
        Array::TransmittersAndReceivers,
        records_of::<TransmitterOrReceiver>(&arrays),
    )?;
    check_turns::<Turret>(Array::Turrets, records_of::<Turret>(&arrays))?;
    let terrain_sprites: Vec<TerrainSprite> = record::read_all(records_of::<TerrainSprite>(&arrays));
    if terrain_sprites.len() > TerrainSprite::MAX {
        return Err(Error::TerrainSprites(terrain_sprites.len()));
    }
    Ok(Objects {
        headers,
        loose_parts,
        cranes: record::read_all(records_of::<Crane>(&arrays)),
        tanks,
        tank_parts: record::read_all(records_of::<TankPart>(&arrays)),
        terrain_sprites,
        arrays,
    })
}
