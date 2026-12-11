//! The square table, the squares tanks hold, and the test of whether a tank may enter a
//! square.

#[cfg(test)]
mod tests;

use tt_formats::liquid::Liquid;
use tt_formats::objects::{ObjectClass, Projectile, Wheel};
use tt_formats::player::Player;

use super::{SIDE, Square, TankNumber};
use crate::object::NOBODY;

bitflags::bitflags! {
    /// What the square table knows of one square.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct SquareBits: u32 {
        /// A bit for each class of wheels, 0 to 5, that cannot drive on the square's terrain
        /// band.
        const BANDS = 0b11_1111;
        /// A bit for each class of wheels, 0 to 5, that cannot cross the liquid on the square.
        const LIQUIDS = 0b11_1111 << 6;
        /// The liquid shuts player 0 out.
        const PLAYER_0_LIQUID = 1 << 12;
        /// The liquid shuts player 1 out.
        const PLAYER_1_LIQUID = 1 << 13;
        /// The square has a terrain sprite.
        const SPRITE = 1 << 14;
        /// The load of an object standing there, 1 or 3.
        const LOAD = 0b1111 << 16;
        /// Objects standing there, by player and by which of the two tests of [`Standing`]
        /// they pass.
        const OBJECTS = 0b1111_1111 << 24;
        const _ = !0;
    }
}

/// A load of 1 in the bits of [`SquareBits::LOAD`].
const LOAD_UNIT: u32 = 1 << 16;

/// How many classes of wheels there are.
pub const CLASSES: u8 = 6;

/// The classes of wheels with a known meaning. Classes 0 to 3 are known only by the bands
/// that the multipliers of wheels 9 to 12 shut them out of.
pub mod classes {
    /// Class 4: the amphibious wheels (3, 8, 13, 19 and 23), which also cross water and
    /// oil.
    pub const AMPHIBIOUS: u8 = 4;
    /// Class 5: the hover bases (wheels 14, 20 and 24), which cross every liquid and whose
    /// mask adds no player bits.
    pub const HOVER: u8 = 5;
}

/// The first of the wheels whose multipliers say which bands a class is shut out of: class
/// k goes by wheels 9 + k.
const FIRST_CLASS_WHEELS: usize = 9;

/// The class of each of the 25 sets of wheels: a table in the executable.
const WHEEL_CLASSES: [u8; 25] = [
    0, 1, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 5, 0, 1, 2, 3, 4, 5, 0, 3, 4, 5,
];

/// What a class of wheels does at a liquid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cross {
    /// The class is shut out.
    Shut,
    /// The class may cross.
    Open,
    /// The class may cross, but a player the liquid's system shuts out
    /// ([`Crossing::shut_out`]) may not.
    ByPlayer,
}

/// The column of [`CROSSINGS`] for a square with no liquid system (kind 7), never met on the
/// disc.
const NO_SYSTEM: usize = 7;

/// What a class of wheels does at each of the seven liquids, from a table in the executable.
/// The eighth column, [`NO_SYSTEM`], holds what the original reads past the end of the row:
/// the first entry of the next row.
const CROSSINGS: [[Cross; 8]; CLASSES as usize] = {
    use Cross::{ByPlayer as P, Open as O, Shut as S};
    [
        [S, S, O, O, O, S, P, S],
        [S, S, O, O, O, S, P, S],
        [S, S, O, O, O, S, P, S],
        [S, S, O, O, O, S, P, S],
        [S, O, O, O, O, O, P, O],
        [O, O, O, O, O, O, O, O],
    ]
};

/// The class of wheels `wheels`, or `None` past the 25 the table holds.
#[must_use]
pub fn wheel_class(wheels: u8) -> Option<u8> {
    WHEEL_CLASSES.get(usize::from(wheels)).copied()
}

/// The bit of `first` + `number`, or no bit when that is past bit 31.
fn bit(first: u32, number: u8) -> u32 {
    1_u32.checked_shl(first + u32::from(number)).unwrap_or(0)
}

/// A liquid on a square, as [`SquareTable::set_liquid`] reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Crossing {
    /// The square's liquid, or `None` for a square with no liquid system.
    pub liquid: Option<Liquid>,
    /// The players the liquid's system shuts out: bit 0 for player 0 and bit 1 for player 1.
    pub shut_out: u8,
}

/// An object as [`Standing::first_test`] and [`Standing::second_test`] see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Standing {
    /// The object's class.
    pub kind: ObjectClass,
    /// Whether the object is [`Flags::LOADED_BY_TANKS`](crate::Flags::LOADED_BY_TANKS).
    pub loaded_by_tanks: bool,
    /// The first 32 bits of the object's own record. The tests read a shot's projectile
    /// number, a gate's [`GateBits`](crate::GateBits) and a boulder's or sheep's first byte
    /// from it.
    pub record_value: u32,
    /// A shot's owner.
    pub shot_owner: Player,
}

impl Standing {
    /// The projectile the record value names, for a shot.
    fn projectile(self) -> Option<Projectile> {
        let number = u8::try_from(self.record_value).ok()?;
        Projectile::try_from(number).ok()
    }

    /// The rule for a shot, which both tests share: a [`Projectile::Bomb`] is in every
    /// player's way and a [`Projectile::HiddenMine`] in its owner's.
    fn shot_in_the_way(self, player: Player) -> bool {
        match self.projectile() {
            Some(Projectile::Bomb) => true,
            Some(Projectile::HiddenMine) => self.shot_owner == player && player != NOBODY,
            _ => false,
        }
    }

    /// The rule for the rest: an object tanks cannot load is in the way, and one they can is in
    /// the way only of a player `away` says is not at the keyboard.
    fn rest(self, player: Player, away: impl Fn(Player) -> bool) -> bool {
        !self.loaded_by_tanks || (player.is_player() && away(player))
    }

    /// The first of the two tests of the object for `player`, whose answers
    /// [`Standing::bits`] turns into square bits. `away` says whether a player is not the one
    /// at the keyboard.
    #[must_use]
    pub fn first_test(self, player: Player, away: impl Fn(Player) -> bool) -> bool {
        let [low, ..] = self.record_value.to_le_bytes();
        match self.kind {
            ObjectClass::TankPart | ObjectClass::BoulderOrSheep => true,
            ObjectClass::Projectile => self.shot_in_the_way(player),
            ObjectClass::Flyer | ObjectClass::Carrier => false,
            ObjectClass::GateHolder => low & 0b1_0000 != 0,
            _ => self.rest(player, away),
        }
    }

    /// The second of the two tests of the object for `player`. A boulder or sheep is in the
    /// way here only when the first byte of its record is not 0, where the first test always
    /// counts it.
    #[must_use]
    pub fn second_test(self, player: Player, away: impl Fn(Player) -> bool) -> bool {
        let [low, ..] = self.record_value.to_le_bytes();
        match self.kind {
            ObjectClass::Projectile => self.shot_in_the_way(player),
            ObjectClass::BoulderOrSheep => low != 0,
            ObjectClass::TankPart
            | ObjectClass::Tank
            | ObjectClass::Flyer
            | ObjectClass::Carrier
            | ObjectClass::Machine
            | ObjectClass::Funnel
            | ObjectClass::Pickup
            | ObjectClass::GateHolder => false,
            _ => self.rest(player, away),
        }
    }

    /// The bits the squares under the object get. The two tests for players 0 and 1 fill four
    /// bits of [`SquareBits::OBJECTS`], picked by the object's [`HitBits`](crate::HitBits),
    /// `word_481`: bits 24, 25, 28 and 29 with [`HitBits::BY_POINT`](crate::HitBits::BY_POINT),
    /// bits 26, 27, 30 and 31 with [`HitBits::FILED`](crate::HitBits::FILED) alone, and none
    /// with neither. An object tanks can load adds its load: 1 for a transmitter and 3 for
    /// anything else.
    #[must_use]
    pub fn bits(self, word_481: u16, away: impl Fn(Player) -> bool + Copy) -> SquareBits {
        const FIRST: u32 = 24;
        let shift = match word_481 & 0b11 {
            0 => return SquareBits::empty(),
            1 => 2,
            _ => 0,
        };
        let tests = [
            self.first_test(Player::new(0), away),
            self.second_test(Player::new(0), away),
            false,
            false,
            self.first_test(Player::new(1), away),
            self.second_test(Player::new(1), away),
        ];
        let mut bits = 0;
        for (number, passed) in (0_u8..).zip(tests) {
            if passed {
                bits |= bit(FIRST + shift, number);
            }
        }
        if self.loaded_by_tanks {
            let load: u32 = if self.kind == ObjectClass::Transmitter {
                1
            } else {
                3
            };
            bits |= load * LOAD_UNIT;
        }
        SquareBits::from_bits_retain(bits)
    }
}

/// The table of what stands in the way on each square, one entry a square at z × 128 + x.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct SquareTable(Vec<u32>);

impl Default for SquareTable {
    fn default() -> Self {
        Self(vec![0; SIDE * SIDE])
    }
}

/// The entry of `square` in a [`SquareTable`], which runs along x within each z.
fn index((x, z): Square) -> usize {
    usize::from(z) * SIDE + usize::from(x)
}

/// The entry of `square` in [`Held`], which runs along z within each x.
fn held_index((x, z): Square) -> usize {
    usize::from(x) * SIDE + usize::from(z)
}

impl SquareTable {
    /// A square's entry. A square past the table has none of the bits.
    #[must_use]
    pub fn at(&self, square: Square) -> SquareBits {
        SquareBits::from_bits_retain(self.0.get(index(square)).copied().unwrap_or(0))
    }

    fn insert(&mut self, square: Square, bits: u32) {
        if let Some(entry) = self.0.get_mut(index(square)) {
            *entry |= bits;
        }
    }

    /// Writes the whole entry of every square of a map `width` by `height` from its band. A
    /// class is shut out of a band where its wheels' multiplier for it is 0, and a band the
    /// wheels have no multiplier for shuts no class out.
    pub fn set_bands(&mut self, (width, height): (u8, u8), wheels: &[Wheel], band: impl Fn(Square) -> u8) {
        for z in 0..height {
            for x in 0..width {
                let band = usize::from(band((x, z)));
                let mut bits = 0;
                for class in 0..CLASSES {
                    let wheels = wheels.get(FIRST_CLASS_WHEELS + usize::from(class));
                    let multiplier = wheels.and_then(|wheels| wheels.band_multipliers.get(band));
                    if multiplier.is_some_and(|multiplier| multiplier.0 == 0) {
                        bits |= bit(0, class);
                    }
                }
                self.0[index((x, z))] = bits;
            }
        }
    }

    /// Marks the liquid on one square, as the original does for each point of a system's
    /// first pool. Each class of wheels may cross, is shut out by its own bit, or leaves it to
    /// the players the system shuts out.
    pub fn set_liquid(&mut self, square: Square, liquid: Crossing) {
        const FIRST: u32 = 6;
        let Some(entry) = self.0.get_mut(index(square)) else {
            return;
        };
        *entry &= !(SquareBits::PLAYER_0_LIQUID | SquareBits::PLAYER_1_LIQUID).bits();
        let column = liquid.liquid.map_or(NO_SYSTEM, Liquid::index);
        for class in 0..CLASSES {
            match CROSSINGS[usize::from(class)][column] {
                Cross::Open => {}
                Cross::ByPlayer => {
                    let players = [SquareBits::PLAYER_0_LIQUID, SquareBits::PLAYER_1_LIQUID];
                    for (player, shut) in (0_u8..).zip(players) {
                        if u32::from(liquid.shut_out) & bit(0, player) != 0 {
                            *entry |= shut.bits();
                        }
                    }
                }
                Cross::Shut => *entry |= bit(FIRST, class),
            }
        }
    }

    /// Marks a terrain sprite on a square.
    pub fn set_sprite(&mut self, square: Square) {
        self.insert(square, SquareBits::SPRITE.bits());
    }

    /// Takes the terrain sprite's mark off a square.
    pub fn clear_sprite(&mut self, square: Square) {
        if let Some(entry) = self.0.get_mut(index(square)) {
            *entry &= !SquareBits::SPRITE.bits();
        }
    }

    /// Clears the loads and objects of every square, before the objects are marked again.
    pub fn clear_objects(&mut self) {
        const KEPT: u32 = 0xFFFF;
        for entry in &mut self.0 {
            *entry &= KEPT;
        }
    }

    /// Adds an object's bits to every square from (`x0`, `z0`) to (`x1`, `z1`), both
    /// included: the squares under its box.
    pub fn add_object(&mut self, bits: SquareBits, (x0, z0): Square, (x1, z1): Square) {
        if bits.is_empty() {
            return;
        }
        for z in z0..=z1 {
            for x in x0..=x1 {
                self.insert((x, z), bits.bits());
            }
        }
    }
}

/// The bits that shut a square to a tank: [`SquareBits::SPRITE`] always, the band and liquid
/// bits of its wheels' class, and for owner 0 or 1 that player's liquid bit (unless its
/// wheels hover) and two of that player's object bits, which two going by `flag`.
#[must_use]
pub fn mask(class: u8, owner: Player, flag: bool) -> SquareBits {
    const LIQUIDS: u32 = 6;
    const PLAYER_LIQUIDS: u32 = 12;
    const OBJECTS: u32 = 24;
    let mut bits = SquareBits::SPRITE.bits() | bit(0, class) | bit(LIQUIDS, class);
    if owner.raw() < 2 {
        if class != classes::HOVER {
            bits |= bit(PLAYER_LIQUIDS, owner.raw());
        }
        let first = OBJECTS + 4 * u32::from(owner.raw()) + u32::from(!flag);
        bits |= bit(first, 0) | bit(first, 2);
    }
    SquareBits::from_bits_retain(bits)
}

/// The squares tanks hold, by the tank that holds each, and the square each tank last
/// claimed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Held {
    holders: Vec<u8>,
    claims: Vec<Option<Square>>,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            holders: vec![Self::FREE; SIDE * SIDE],
            claims: vec![None; Self::TANKS],
        }
    }
}

impl Held {
    /// A square nothing holds.
    const FREE: u8 = 255;

    /// How many tanks a level has room for.
    pub const TANKS: usize = 96;

    fn block((x, z): Square) -> impl Iterator<Item = usize> {
        let before = |value: u8| value.checked_sub(1);
        [
            (before(x), before(z)),
            (Some(x), before(z)),
            (before(x), Some(z)),
            (Some(x), Some(z)),
        ]
        .into_iter()
        .filter_map(|(x, z)| Some(held_index((x?, z?))))
    }

    /// The tank that holds a square, if any.
    #[must_use]
    pub fn holder(&self, square: Square) -> Option<TankNumber> {
        self.holders
            .get(held_index(square))
            .copied()
            .filter(|holder| *holder != Self::FREE)
            .map(TankNumber::new)
    }

    /// The square `tank` last claimed and has not given up.
    #[must_use]
    pub fn claim_of(&self, tank: TankNumber) -> Option<Square> {
        self.claims.get(tank.index()).copied().flatten()
    }

    /// Takes for `tank` each free square of the block of 2 by 2 that has `square` at its far
    /// corner, leaving out any off the map's low edges. The tank remembers the square.
    pub fn claim(&mut self, tank: TankNumber, square: Square) {
        for at in Self::block(square) {
            if let Some(holder) = self.holders.get_mut(at).filter(|holder| **holder == Self::FREE) {
                *holder = tank.raw();
            }
        }
        if let Some(claim) = self.claims.get_mut(tank.index()) {
            *claim = Some(square);
        }
    }

    /// Gives up the block `tank` last claimed: its four squares become free whoever holds
    /// them. A tank with no claim frees nothing.
    pub fn free(&mut self, tank: TankNumber) {
        let Some(square) = self.claims.get_mut(tank.index()).and_then(Option::take) else {
            return;
        };
        for at in Self::block(square) {
            if let Some(holder) = self.holders.get_mut(at) {
                *holder = Self::FREE;
            }
        }
    }
}

/// What [`shut`] weighs a tank by when a square carries a load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Load {
    /// Whether the tank's owner is one of the four players but not the one at the keyboard,
    /// which shuts every loaded square.
    pub away: bool,
    /// The tank's own load: 1 for each transmitter it carries and 3 for anything else.
    pub carried: u32,
}

/// Whether a tank may not enter `square`: the square has a bit of `mask`, another tank than
/// `number` holds it, or its load and the tank's own come to more than 3.
#[must_use]
pub fn shut(
    table: &SquareTable,
    held: &Held,
    square: Square,
    number: TankNumber,
    mask: SquareBits,
    load: Load,
) -> bool {
    const MOST: u32 = 3;
    let entry = table.at(square);
    let holder = held.holder(square);
    let on_square = (entry & SquareBits::LOAD).bits() / LOAD_UNIT;
    entry.intersects(mask)
        || holder.is_some_and(|holder| holder != number)
        || (on_square != 0 && (load.away || on_square + load.carried > MOST))
}

/// What [`shut`] is given for a tank: its number among the tank records, the [`mask`] for
/// it with `flag` set, and its load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Entrant {
    /// The tank's number among the tank records.
    pub number: TankNumber,
    /// The bits that shut a square to it.
    pub mask: SquareBits,
    /// What a loaded square weighs it by.
    pub load: Load,
}

/// Squares as offsets in x and z from another.
type Offsets = &'static [(i8, i8)];

/// The squares tested in each direction of `route::direction` from the first of two way
/// points, as offsets from it, and the least x and z they need.
const AHEAD: [(Offsets, (u8, u8)); 8] = [
    (&[(-1, -2), (0, -2)], (1, 2)),
    (&[(-1, -2), (0, -2), (1, -2), (1, -1), (1, 0)], (1, 2)),
    (&[(1, -1), (1, 0)], (0, 1)),
    (&[(1, -1), (1, 0), (1, 1), (0, 1), (-1, 1)], (1, 1)),
    (&[(-1, 1), (0, 1)], (1, 0)),
    (&[(-2, -1), (-2, 0), (-2, 1), (-1, 1), (0, 1)], (2, 1)),
    (&[(-2, -1), (-2, 0)], (2, 1)),
    (&[(-2, 0), (-2, -1), (-2, -2), (-1, -2), (0, -2)], (2, 2)),
];

/// Whether a tank may go on from way point `from` to way point `to`.
///
/// The squares tested are those ahead in the direction from `from` to `to`: two for a
/// straight move and five for a diagonal one. They lie two map points ahead towards −x or −z
/// and one towards +x or +z, as a tank stands on the points x − 1 to x and z − 1 to z. None
/// is tested when one would lie off the map, which for a move towards +x or +z means within
/// 2 points of the far edge of the map, `width` by `height`. Two way points of a route are
/// never the same square, so the random direction `route::direction` gives for one is
/// never drawn.
///
/// # Errors
///
/// The squares tested that are shut to the tank, in the order tested. A tank
/// with no wheels (`entrant` is `None`) may not go on and names no square.
pub fn shut_between(
    table: &SquareTable,
    held: &Held,
    entrant: Option<Entrant>,
    from: Square,
    to: Square,
    (width, height): (u8, u8),
) -> Result<(), Vec<Square>> {
    let Some(entrant) = entrant else {
        return Err(Vec::new());
    };
    let direction = super::route::direction(from, to);
    let (offsets, (least_x, least_z)) = AHEAD[direction];
    let (x, z) = (i16::from(from.0), i16::from(from.1));
    let towards_x = offsets.iter().any(|(dx, _)| *dx > 0);
    let towards_z = offsets.iter().any(|(_, dz)| *dz > 0);
    let fits = from.0 >= least_x
        && from.1 >= least_z
        && (!towards_x || x < i16::from(width) - 2)
        && (!towards_z || z < i16::from(height) - 2);
    let refused: Vec<Square> = if fits {
        offsets
            .iter()
            .filter_map(|(dx, dz)| {
                let square = (
                    u8::try_from(x + i16::from(*dx)).ok()?,
                    u8::try_from(z + i16::from(*dz)).ok()?,
                );
                let load = entrant.load;
                shut(table, held, square, entrant.number, entrant.mask, load).then_some(square)
            })
            .collect()
    } else {
        Vec::new()
    };
    if refused.is_empty() { Ok(()) } else { Err(refused) }
}
