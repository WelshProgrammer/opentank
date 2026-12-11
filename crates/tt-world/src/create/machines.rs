//! The part-o-matic of four objects and the crane of three.

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::level::{Crane, PartOMatic, Position};
use tt_formats::objects::{ObjectClass, TypeNumber};
use tt_maths::{Turn, TurnOrder};

use super::{Error, FLYER_HEIGHT, MAGNET_Y_ANGLE, MAX_ENTRIES, Maker, Record};
use crate::animation::{Animation, flyer};
use crate::chrome::ChromeAnimation;
use crate::machine::{ListBits, Machine};
use crate::object::{Bounds, Flags, HitBits, Kind, Object, Pose, Side, TeamColour};

/// What the maker of a part-o-matic's piece gives it in place of its model's: how far its
/// box reaches along x and z, the highest y of the box when that is the maker's own, and
/// the flags.
struct Piece {
    reach: i32,
    highest: Option<i32>,
    flags: Flags,
}

impl Piece {
    /// The hopper.
    const HOPPER: Self = Self {
        reach: 98_304,
        highest: None,
        flags: Flags::HOPPER_OR_RING,
    };
    /// The ring.
    const RING: Self = Self {
        reach: 245_760,
        highest: None,
        flags: Flags::HOPPER_OR_RING,
    };
    /// The funnel on its post.
    const FUNNEL: Self = Self {
        reach: 65_536,
        highest: Some(131_072),
        flags: Flags::FUNNEL,
    };
}

impl Maker<'_> {
    /// A part-o-matic: a holder with no model, a ring and a hopper below it, and a funnel on
    /// a post beside it, each piece of its class's type for the record's era. A piece's box
    /// is its model's along y and its maker's own along x and z, and it is nobody's. All four
    /// objects are filed by their map points, so the holder and the funnel are found from the
    /// marks under them, and the ring and the hopper, which have a parent, only through the
    /// holder. The holder takes the record's owner, era and list.
    pub(super) fn part_o_matic(&mut self, record: Record, machine: &PartOMatic) -> Result<(), Error> {
        if usize::from(machine.count) > MAX_ENTRIES {
            return Err(Error::ListTooLong {
                record,
                count: machine.count,
            });
        }
        let piece = |class: ObjectClass, kind: Kind, piece: &Piece| -> Result<Object, Error> {
            let made =
                self.plain_piece(record, class.type_number(machine.era.raw(), 0), kind, piece.flags)?;
            let [_, lowest, _] = made.model_bounds.lowest;
            let [_, highest, _] = made.model_bounds.highest;
            let bounds = Bounds {
                lowest: [Fixed(-piece.reach), lowest, Fixed(-piece.reach)],
                highest: [
                    Fixed(piece.reach),
                    piece.highest.map_or(highest, Fixed),
                    Fixed(piece.reach),
                ],
            };
            let mut object = Object {
                hit_bits: HitBits::BY_POINT,
                bounds,
                model_bounds: bounds,
                ..made
            };
            object.lift();
            Ok(object)
        };
        let pieces = [
            piece(ObjectClass::Ring, Kind::Ring, &Piece::RING)?,
            piece(ObjectClass::Hopper, Kind::Hopper, &Piece::HOPPER)?,
            piece(ObjectClass::Funnel, Kind::Funnel, &Piece::FUNNEL)?,
        ];
        let kept = Machine {
            era: machine.era,
            owner: machine.owner,
            list: ListBits::from_bits_retain(machine.list_bits),
            ..Machine::default()
        };
        let [x, _, z] = machine.placement.position;
        let [_, y_angle, _] = machine.placement.turn.angles;
        self.world
            .make_machine(
                kept,
                (x, z, y_angle),
                pieces,
                machine.list().to_vec(),
                self.tables.trig,
            )
            .map(drop)
            .ok_or(Error::Full { record })
    }

    /// A crane for the player who owns the record, whose side its three objects take. The
    /// carrier is made first, then the flyer, then the magnet, after the next free number has
    /// been put behind number 511, so on a level being set up they are n, n + 1 and n + 3.
    ///
    /// The flyer is aloft, and in the first three eras runs its animation. In the future the
    /// flyer is chromed all over at once ([`ChromeAnimation::Whole`]), and the magnet is only
    /// marked for re-texturing, which leaves it on chrome animation 0. The magnet sits at the
    /// carrier's middle a quarter turn about y, keeps a new object's flags and is aloft. The
    /// carrier is aloft, takes the magnet's box and hangs at the flyer's height plus the
    /// lowest y of the flyer's box less the highest y of the magnet's.
    pub(super) fn crane(&mut self, record: Record, crane: &Crane) -> Result<(), Error> {
        let era_set = self.era_set(record, crane.owner)?;
        let era = era_set.raw();
        let type_of = |class: ObjectClass| class.type_number(era, 0).ok_or(Error::NoType { record });
        let flyer_type = type_of(ObjectClass::Flyer)?;
        let magnet_type = type_of(ObjectClass::Magnet)?;
        let mut animation = Animation::default();
        let first_frame = flyer(era_set.into())
            .and_then(|number| animation.start(number))
            .and_then(TypeNumber::new);
        let flyer_bounds = self.bounds(record, flyer_type)?;
        let magnet_bounds = self.bounds(record, magnet_type)?;
        let [x, _, z] = crane.position;
        let [_, flyer_lowest, _] = flyer_bounds.lowest;
        let [_, magnet_highest, _] = magnet_bounds.highest;
        let hang = FLYER_HEIGHT
            .0
            .wrapping_add(flyer_lowest.0)
            .wrapping_sub(magnet_highest.0);
        let level = |order: TurnOrder| Turn {
            order,
            x: 0,
            y: 0,
            z: 0,
        };
        let pose = |position: Position, turn: Turn| Pose { position, turn };

        let carrier = self.add(
            record,
            Object {
                bounds: magnet_bounds,
                model_bounds: magnet_bounds,
                flags: Flags::CARRIER,
                aloft: true,
                owner: Some(crane.owner),
                side: Side::Player(crane.owner),
                ..Object::new(Kind::Carrier, pose([x, Fixed(hang), z], level(TurnOrder::Yxy)))
            },
        )?;
        let flyer = self.add(
            record,
            Object {
                model_bounds: flyer_bounds,
                flags: Flags::FLYER,
                hit_bits: HitBits::SEARCHES_ALL,
                type_number: Some(flyer_type),
                model: first_frame.or(Some(flyer_type)),
                animation,
                bounds: flyer_bounds,
                aloft: true,
                owner: Some(crane.owner),
                side: Side::Player(crane.owner),
                colour: Some(TeamColour::Player(crane.owner)),
                ..Object::new(Kind::Flyer, pose([x, FLYER_HEIGHT, z], level(TurnOrder::Yzx)))
            },
        )?;
        self.world.skip_number();
        let quarter_turn = Turn {
            y: MAGNET_Y_ANGLE,
            ..level(TurnOrder::Zxy)
        };
        let magnet = self.add(
            record,
            Object {
                type_number: Some(magnet_type),
                model: Some(magnet_type),
                bounds: magnet_bounds,
                model_bounds: magnet_bounds,
                flags: Flags::NEW,
                aloft: true,
                owner: Some(crane.owner),
                side: Side::Player(crane.owner),
                colour: Some(TeamColour::MAGNET),
                ..Object::new(Kind::Magnet, pose([Fixed::ZERO; 3], quarter_turn))
            },
        )?;
        if era_set == EraSet::Future {
            self.world
                .start_chrome(flyer.index(), ChromeAnimation::Whole, self.tables);
            self.world.retexture(magnet.index());
        }
        self.world.attach(magnet, carrier);
        self.world.add_crane(crane.owner, [flyer, magnet, carrier]);
        Ok(())
    }
}
