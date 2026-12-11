//! The records of the seven liquids, which the game fills in when it starts.

use tt_formats::liquid::Liquid;

use crate::armour::HitSlot;

/// The slots of a hit: seven 16-bit values.
pub const HIT_SLOTS: usize = HitSlot::ALL.len();

/// A hit on an object, one value a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Hit(pub [i16; HIT_SLOTS]);

impl Hit {
    /// The value in the slot of fire.
    #[must_use]
    pub fn fire(self) -> i16 {
        self.0[HitSlot::Fire.index()]
    }

    /// A hit of `amount` in `slot` and nothing in the others.
    #[must_use]
    pub fn of(slot: u8, amount: i16) -> Self {
        let mut values = [0; HIT_SLOTS];
        if let Some(value) = values.get_mut(usize::from(slot)) {
            *value = amount;
        }
        Self(values)
    }

    /// The seven values added up, with wrapping.
    #[must_use]
    pub fn sum(self) -> i16 {
        self.0.into_iter().fold(0, i16::wrapping_add)
    }
}

/// What a liquid does to each object of a tree that goes under its level. The names are
/// inferred from what each routine does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entering {
    /// A sheep may be destroyed.
    Scalds,
    /// A part that is slowed or muddy gets its speed back.
    Washes,
    /// Wheels and weapons are slowed to half.
    Muddies,
    /// The object can be set burning from then on.
    Soaks,
    /// A tank loses its wheels, and a lone object is destroyed.
    Swallows,
}

/// What a liquid does each step to an object that stays in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Staying {
    /// Everything in the object's tree is set burning.
    Burns,
    /// An effect now and then, and nothing else.
    Fumes,
}

/// One liquid's record. No liquid has a routine for an object that leaves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Record {
    /// The liquid's flags. Bit 0 says it harms what is in it ([`Record::harms`]). Bit 1, set
    /// for liquids 2 to 4, is read by nothing.
    pub flags: u8,
    /// A byte no routine reads, kept so the table holds the whole record.
    pub byte_1: u8,
    /// The slot of a hit the liquid fills.
    pub slot: u8,
    /// The amount it hits for.
    pub amount: i16,
    /// The share of a velocity the liquid takes each step.
    pub drag: i32,
    /// A value no routine reads, kept so the table holds the whole record.
    pub value_9: i32,
    /// What the liquid does to what goes under it.
    pub entering: Entering,
    /// What the liquid does each step to what stays in it.
    pub staying: Option<Staying>,
}

const fn record(
    bytes: (u8, u8),
    hit: (u8, i16),
    drag: i32,
    value_9: i32,
    entering: Entering,
    staying: Option<Staying>,
) -> Record {
    Record {
        flags: bytes.0,
        byte_1: bytes.1,
        slot: hit.0,
        amount: hit.1,
        drag,
        value_9,
        entering,
        staying,
    }
}

/// A fifth of a velocity, the drag of the thicker liquids.
const THICK: i32 = 13_107;

/// A tenth of a velocity, the drag of the thinner ones.
const THIN: i32 = 6_553;

/// The records of liquids 0 to 6.
const RECORDS: [Record; Liquid::COUNT] = [
    record(
        (1, 10),
        (HitSlot::Fire.raw(), 20),
        THICK,
        -13_926,
        Entering::Scalds,
        Some(Staying::Burns),
    ),
    record((0, 4), (0, 0), THIN, -12_288, Entering::Washes, None),
    record((2, 7), (0, 0), THICK, -13_107, Entering::Muddies, None),
    record(
        (3, 9),
        (HitSlot::Piercing.raw(), 10),
        THIN,
        -10_240,
        Entering::Scalds,
        Some(Staying::Fumes),
    ),
    record((2, 8), (0, 0), THIN, -13_517, Entering::Washes, None),
    record((0, 5), (0, 0), THICK, -9_421, Entering::Soaks, None),
    record((1, 6), (0, 0), THIN, -13_312, Entering::Swallows, None),
];

impl Record {
    /// The flag that says the liquid harms what is in it.
    const HARMS: u8 = 1 << 0;

    /// Whether the liquid harms what is in it.
    #[must_use]
    pub fn harms(&self) -> bool {
        self.flags & Self::HARMS != 0
    }

    /// The record of `liquid`.
    #[must_use]
    pub fn of(liquid: Liquid) -> &'static Self {
        &RECORDS[liquid.index()]
    }

    /// The hit the liquid gives what is in it and what its drops touch: its amount in its
    /// slot, when it harms and the amount is not 0. So quicksand, which harms with no amount,
    /// hits for nothing.
    #[must_use]
    pub fn hit(&self) -> Option<Hit> {
        (self.harms() && self.amount != 0).then(|| Hit::of(self.slot, self.amount))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_liquids_hit_what_is_in_them() {
        let hits: Vec<Option<Hit>> = Liquid::ALL
            .iter()
            .map(|liquid| Record::of(*liquid).hit())
            .collect();
        let lava = Hit([0, 0, 20, 0, 0, 0, 0]);
        let acid = Hit([0, 10, 0, 0, 0, 0, 0]);
        assert_eq!(hits, [Some(lava), None, None, Some(acid), None, None, None]);
        assert_eq!(lava.sum(), 20);
        assert_eq!(
            Hit::of(7, 5),
            Hit::default(),
            "a slot past the last fills nothing"
        );
    }

    #[test]
    fn each_liquid_has_its_drag_and_its_routines() {
        let of = |liquid: Liquid| *Record::of(liquid);
        let drags = Liquid::ALL.map(|liquid| of(liquid).drag);
        assert_eq!(drags, [13_107, 6_553, 13_107, 6_553, 6_553, 13_107, 6_553]);
        let staying = Liquid::ALL.map(|liquid| of(liquid).staying);
        let none = None;
        assert_eq!(
            staying,
            [
                Some(Staying::Burns),
                none,
                none,
                Some(Staying::Fumes),
                none,
                none,
                none
            ]
        );
        assert_eq!(of(Liquid::Water).entering, of(Liquid::Slime).entering);
        assert_eq!(of(Liquid::Lava).entering, of(Liquid::Acid).entering);
        assert_eq!(of(Liquid::Quicksand).entering, Entering::Swallows);
    }
}
