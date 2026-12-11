//! Armour: how much of each value of a hit an object takes, by a table of shares the game
//! fills at each level's set-up.

use tt_formats::Fixed;
use tt_formats::objects::Armour as Stored;

use crate::liquid::record::HIT_SLOTS;

/// How many armour classes the table has a row for.
pub const CLASSES: usize = ArmourClass::ALL.len();

tt_formats::raw_enum! {
    /// The seven slots of a hit, each a kind of damage that the armour classes take their
    /// own share of. The names are inferred from what fills each slot.
    pub enum HitSlot(u8) as "hit slot" {
        /// Impact. The rocks of the Stalag Blaster, the stone age Catapult and the Rock Cannon,
        /// the cannons' shots and a boulder's hit fill it, and a flash multiplies it by 4.
        Impact = 0,
        /// Piercing. The flechettes and bullets of the Flechette Gun, the Machine Gun, the Heavy
        /// Machine Gun and the Twin Autocannon fill it, and acid as well, and a flash doubles
        /// it.
        Piercing = 1,
        /// Fire, which a burning object's timer, lava and the flamethrowers' shots fill.
        Fire = 2,
        /// An explosion. The mines, the bomb and the cannons' shots fill it.
        Explosive = 3,
        /// Cold. The Ice Blaster's shot alone fills it.
        Cold = 4,
        /// Electricity. The shots of the Lightning Rod, the Electro Beam and the Hunter Killer
        /// fill it.
        Electric = 5,
        /// Scenery, which only [`ArmourClass::Scenery`] takes. Burning terrain sprites and
        /// [`TriggerAction::ClearCell`](tt_formats::level::TriggerAction::ClearCell) hit
        /// sprites there, and the flamethrowers' shots fill it with 100.
        Scenery = 6,
    }
}

impl HitSlot {
    /// The slot as an index into a hit's values.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.raw())
    }
}

tt_formats::raw_enum! {
    /// The armour classes: the rows of the table of shares.
    ///
    /// Classes 1 to 4 set the eras' parts against the kinds of damage. Stone age and future
    /// parts take impact at one and a half and fire at half, medieval and modern parts the
    /// reverse. Stone age and modern parts take piercing at three quarters and explosions at
    /// one and a quarter, medieval and future parts the reverse.
    pub enum ArmourClass(u8) as "armour class" {
        /// Every slot but [`HitSlot::Scenery`] in full. 697 types have it, every type the
        /// other classes leave.
        Plain = 0,
        /// The stone age set's tank parts, radar and part-o-matic pieces (types 0
        /// to 53 and 60 to 63), and the boulder (type 575).
        StoneAge = 1,
        /// The medieval set's tank parts, radar and part-o-matic pieces (types 134
        /// to 192, 199 and 214 to 216).
        Medieval = 2,
        /// The modern set's tank parts, radar and part-o-matic pieces (types 283
        /// to 326 and 337 to 340), and its flyer (type 349).
        Modern = 3,
        /// The future set's tank parts, radar and part-o-matic pieces (types 422
        /// to 468 and 475 to 478), and its flyer (type 487).
        Future = 4,
        /// Half of every slot but [`HitSlot::Scenery`]. The shared set's weapons, weapons 64
        /// to 70 (types 834 to 879), carry it.
        Halved = 5,
        /// [`HitSlot::Scenery`] alone. Every terrain sprite has it, and types 577 to 592.
        Scenery = 6,
    }
}

const NONE: i32 = 0;
const HALF: i32 = Fixed::ONE.0 / 2;
const THREE_QUARTERS: i32 = 3 * Fixed::ONE.0 / 4;
const WHOLE: i32 = Fixed::ONE.0;
const FIVE_QUARTERS: i32 = 5 * Fixed::ONE.0 / 4;
const THREE_HALVES: i32 = 3 * Fixed::ONE.0 / 2;

/// The shares a level's set-up fills the table with, from values in the executable: the
/// share of each value of a hit that each class takes, in 16.16.
const SHARES: [[i32; HIT_SLOTS]; CLASSES] = [
    [WHOLE, WHOLE, WHOLE, WHOLE, WHOLE, WHOLE, NONE],
    [
        THREE_HALVES,
        THREE_QUARTERS,
        HALF,
        FIVE_QUARTERS,
        WHOLE,
        WHOLE,
        NONE,
    ],
    [
        HALF,
        FIVE_QUARTERS,
        THREE_HALVES,
        THREE_QUARTERS,
        WHOLE,
        WHOLE,
        NONE,
    ],
    [
        HALF,
        THREE_QUARTERS,
        THREE_HALVES,
        FIVE_QUARTERS,
        WHOLE,
        WHOLE,
        NONE,
    ],
    [
        THREE_HALVES,
        FIVE_QUARTERS,
        HALF,
        THREE_QUARTERS,
        WHOLE,
        WHOLE,
        NONE,
    ],
    [HALF, HALF, HALF, HALF, HALF, HALF, NONE],
    [NONE, NONE, NONE, NONE, NONE, NONE, WHOLE],
];

/// The table of shares as it stands: the shares it is filled with at each level's set-up,
/// with row 1 doubled each time the stone age armour cheat is made. A doubling lasts to the
/// level's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Shares([[i32; HIT_SLOTS]; CLASSES]);

impl Default for Shares {
    fn default() -> Self {
        Self(SHARES)
    }
}

impl Shares {
    /// Doubles the seven shares of row 1.
    pub fn double_stone_age(&mut self) {
        for share in &mut self.0[usize::from(ArmourClass::StoneAge.raw())] {
            *share = share.wrapping_mul(2);
        }
    }

    /// The share of `slot` for class `class`, none for a class past 6.
    fn of(&self, class: u8, slot: usize) -> Option<i32> {
        self.0
            .get(usize::from(class))
            .and_then(|row| row.get(slot))
            .copied()
    }
}

/// What an object has against a hit, which its maker copies from its type's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Armour {
    /// What comes off every share of the class. It is 0 for every type.
    pub less: i32,
    /// The armour class, 0 to 6 ([`ArmourClass`]).
    pub class: u8,
}

impl Armour {
    /// The armour an object of a type with `stored` is made with.
    #[must_use]
    pub fn of(stored: Stored) -> Self {
        Self {
            less: stored.resistance().cast_signed(),
            class: stored.class(),
        }
    }

    /// What `value` in slot `slot` of a hit takes off the strength of an object with this
    /// armour, by the table as the game starts ([`Armour::taken_by`]).
    #[must_use]
    pub fn taken(self, slot: usize, value: i16) -> i16 {
        self.taken_by(&Shares::default(), slot, value)
    }

    /// What `value` in slot `slot` of a hit takes off the strength of an object with this
    /// armour by the table `shares`.
    ///
    /// The share is the table's entry for the class and the slot less [`Armour::less`], and 0
    /// when that is negative. The value times the share in 16.16 is rounded towards 0 and
    /// kept to 16 bits. The original multiplies as floats; with nothing taken off the shares,
    /// as in every type's record, the product is exact. A class past 6 has no row and takes
    /// nothing.
    #[must_use]
    pub fn taken_by(self, shares: &Shares, slot: usize, value: i16) -> i16 {
        let share = shares
            .of(self.class, slot)
            .map_or(NONE, |share| share.wrapping_sub(self.less).max(NONE));
        let whole = i64::from(value) * i64::from(share) / i64::from(Fixed::ONE.0);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the routine keeps the low 16 bits"
        )]
        let kept = whole as i16;
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(class: u8) -> Armour {
        Armour { less: 0, class }
    }

    #[test]
    fn each_class_takes_its_row_of_shares() {
        let taken = |armour: Armour| std::array::from_fn(|slot| armour.taken(slot, 100));
        let rows: [[i16; HIT_SLOTS]; CLASSES] = std::array::from_fn(|row| {
            let row = u8::try_from(row).unwrap();
            taken(class(row))
        });
        assert_eq!(
            rows,
            [
                [100, 100, 100, 100, 100, 100, 0],
                [150, 75, 50, 125, 100, 100, 0],
                [50, 125, 150, 75, 100, 100, 0],
                [50, 75, 150, 125, 100, 100, 0],
                [150, 125, 50, 75, 100, 100, 0],
                [50, 50, 50, 50, 50, 50, 0],
                [0, 0, 0, 0, 0, 0, 100],
            ]
        );
        assert_eq!(taken(class(7)), [0; HIT_SLOTS], "no row, so nothing");
    }

    #[test]
    fn the_stone_age_cheat_doubles_row_1_alone_each_time() {
        let mut shares = Shares::default();
        shares.double_stone_age();
        shares.double_stone_age();
        let taken = |class: u8| {
            std::array::from_fn::<_, HIT_SLOTS, _>(|slot| {
                Armour { less: 0, class }.taken_by(&shares, slot, 100)
            })
        };
        assert_eq!(taken(1), [600, 300, 200, 500, 400, 400, 0]);
        assert_eq!(taken(2), [50, 125, 150, 75, 100, 100, 0]);
    }

    #[test]
    fn a_share_is_rounded_toward_0_and_kept_to_16_bits() {
        assert_eq!(class(5).taken(0, 3), 1);
        assert_eq!(class(5).taken(0, -3), -1);
        assert_eq!(class(1).taken(0, 30_000), -20_536, "45,000 as 16 bits");
        assert_eq!(class(1).taken(0, -30_000), 20_536);
        assert_eq!(class(0).taken(9, 100), 0, "a slot past the last");
    }

    #[test]
    fn the_value_at_436_comes_off_every_share_and_stops_at_none() {
        let armour = Armour { less: HALF, class: 1 };
        assert_eq!(armour.taken(0, 100), 100);
        assert_eq!(armour.taken(2, 100), 0);
        assert_eq!(armour.taken(6, 100), 0);
    }

    #[test]
    fn the_class_is_the_low_byte_of_the_second_value() {
        let armour = Armour::of(Stored([u32::MAX, 258]));
        assert_eq!(armour, Armour { less: -1, class: 2 });
    }
}
