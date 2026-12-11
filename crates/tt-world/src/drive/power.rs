//! A tank's power-ups, with the three counts that run them down, and its rank.

use crate::effect::EffectNumber;
use crate::shade::ShadeTable;

bitflags::bitflags! {
    /// A tank's power-ups. The names are inferred from what each one does.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct PowerUps: u8 {
        /// A power-up of 400 steps. Its only effect is the one every power-up has, tripling
        /// the strength of the tank's shots.
        const POWER_UP = 1 << 0;
        /// The tank's wheels and weapons are slowed to half for 400 steps.
        const SLOWED = 1 << 1;
        /// For 400 steps the tank gives up its attacks.
        const CEASEFIRE = 1 << 2;
        /// The next pass of the timers ends [`Self::SLOWED`] and [`Self::CEASEFIRE`] and clears
        /// [`Self::MUDDY`].
        const CURE = 1 << 3;
        /// A part of the tank has been slowed by mud.
        const MUDDY = 1 << 4;
        const _ = !0;
    }
}

/// One of the three power-ups that run for a count of steps, in the order their timers run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Timed {
    /// [`PowerUps::SLOWED`].
    Slowed,
    /// [`PowerUps::POWER_UP`].
    PowerUp,
    /// [`PowerUps::CEASEFIRE`].
    Ceasefire,
}

impl Timed {
    /// The three, in the order their timers run.
    pub const ALL: [Self; 3] = [Self::Slowed, Self::PowerUp, Self::Ceasefire];

    /// The steps a pickup starts the count at.
    pub const STEPS: u16 = 400;

    /// The power-up's flag.
    #[must_use]
    pub fn bit(self) -> PowerUps {
        match self {
            Self::Slowed => PowerUps::SLOWED,
            Self::PowerUp => PowerUps::POWER_UP,
            Self::Ceasefire => PowerUps::CEASEFIRE,
        }
    }

    /// The shade table the tank is drawn with while the count runs.
    #[must_use]
    pub fn shade_table(self) -> ShadeTable {
        match self {
            Self::Slowed => ShadeTable::Sand,
            Self::PowerUp | Self::Ceasefire => ShadeTable::Yellow,
        }
    }
}

/// A tank's power-ups and the counts that run them down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Power {
    /// The power-ups the tank has.
    pub bits: PowerUps,
    counts: [u16; Timed::ALL.len()],
    marks: [Option<EffectNumber>; Timed::ALL.len()],
}

impl Power {
    /// The effect that marks `timed` over the tank.
    #[must_use]
    pub fn mark(&self, timed: Timed) -> Option<EffectNumber> {
        self.marks[timed as usize]
    }

    /// Keeps `mark` as the mark for `timed`.
    pub fn set_mark(&mut self, timed: Timed, mark: Option<EffectNumber>) {
        self.marks[timed as usize] = mark;
    }

    /// The steps `timed` has left.
    #[must_use]
    pub fn steps_left(&self, timed: Timed) -> u16 {
        self.counts[timed as usize]
    }

    /// Sets the steps `timed` has left.
    pub fn set_steps(&mut self, timed: Timed, steps: u16) {
        self.counts[timed as usize] = steps;
    }

    /// Starts `timed` as a pickup does, for 400 steps.
    pub fn start(&mut self, timed: Timed) {
        self.bits.insert(timed.bit());
        self.set_steps(timed, Timed::STEPS);
    }
}

/// A tank's rank and what counts towards the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Rank {
    /// The rank, 0 to 5.
    pub rank: u8,
    /// The enemy parts destroyed towards the next rank. A new rank sets it to 0.
    pub kills: u8,
    /// A count of steps, which a new rank sets to 0 and the step of a tank nobody owns runs
    /// down.
    pub count: u16,
}

impl Rank {
    /// The highest rank.
    pub const TOP: u8 = 5;
    /// The enemy parts a tank destroys for each rank it gains.
    pub const KILLS_A_RANK: u8 = 4;

    /// Sets the rank, with no kills and a count of 0.
    pub fn set(&mut self, rank: u8) {
        *self = Self {
            rank,
            kills: 0,
            count: 0,
        };
    }

    /// Raises the rank by 1 when it is under 5, setting it afresh, and says whether it did.
    pub fn raise(&mut self) -> bool {
        let raised = self.rank < Self::TOP;
        if raised {
            self.set(self.rank + 1);
        }
        raised
    }

    /// Lowers the rank by 1 when it is above 0, setting it afresh, and says whether it did.
    pub fn lower(&mut self) -> bool {
        let lowered = self.rank > 0;
        if lowered {
            self.set(self.rank - 1);
        }
        lowered
    }

    /// The kill of an enemy's part, which raises the rank on the fourth. Says whether the rank
    /// went up.
    pub fn credit(&mut self) -> bool {
        self.kills = self.kills.wrapping_add(1);
        self.kills == Self::KILLS_A_RANK && self.raise()
    }

    /// The kill of a part of the tank's own side, which takes back one kill. With no kills to
    /// take, the rank is lowered instead and leaves 3 kills towards the next. Says whether the
    /// rank went down.
    pub fn debit(&mut self) -> bool {
        if self.kills > 0 {
            self.kills -= 1;
            return false;
        }
        let lowered = self.lower();
        if lowered {
            self.kills = Self::KILLS_A_RANK - 1;
        }
        lowered
    }
}

/// The strength of a shot at each rank: 1.0 at rank 0 and 1.3 at rank 5.
const SHOT_STRENGTHS: [i32; Rank::TOP as usize + 1] = [65_536, 68_812, 72_089, 75_366, 78_643, 85_196];

/// What a power-up multiplies the strength of a shot by.
const POWERED: i32 = 3;

/// The strength of a tank's shots for its rank, tripled while it has any power-up, even
/// [`PowerUps::SLOWED`] or [`PowerUps::MUDDY`]. A rank past 5 counts as 5.
#[must_use]
pub fn shot_strength(rank: u8, power: PowerUps) -> i32 {
    let entry = SHOT_STRENGTHS[usize::from(rank.min(Rank::TOP))];
    if power.is_empty() { entry } else { entry * POWERED }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_power_up_triples_the_strength_of_a_shot() {
        assert_eq!(shot_strength(0, PowerUps::empty()), 65_536);
        assert_eq!(shot_strength(5, PowerUps::empty()), 85_196);
        assert_eq!(shot_strength(2, PowerUps::POWER_UP), 3 * 72_089);
        assert_eq!(
            shot_strength(0, PowerUps::SLOWED),
            196_608,
            "a slowed tank fires as hard"
        );
        assert_eq!(
            shot_strength(0, PowerUps::MUDDY),
            196_608,
            "and so does a muddy one"
        );
    }

    #[test]
    fn a_rank_moves_a_step_at_a_time_between_0_and_5() {
        let mut rank = Rank {
            rank: 4,
            kills: 9,
            count: 7,
        };
        rank.raise();
        rank.raise();
        assert_eq!(
            (rank.rank, rank.kills, rank.count),
            (5, 0, 0),
            "set afresh on the way up, and held at the top"
        );
        rank.set(1);
        assert_eq!(
            rank,
            Rank {
                rank: 1,
                ..Rank::default()
            }
        );
        rank.lower();
        assert!(!rank.lower());
        assert_eq!(rank.rank, 0);
    }

    #[test]
    fn every_fourth_part_of_an_enemy_is_a_rank_and_a_part_of_ones_own_side_counts_against() {
        let mut rank = Rank::default();
        for _ in 0..3 {
            assert!(!rank.credit());
        }
        assert_eq!((rank.rank, rank.kills), (0, 3));
        assert!(rank.credit());
        assert_eq!((rank.rank, rank.kills), (1, 0));
        assert!(rank.debit());
        assert_eq!(
            (rank.rank, rank.kills),
            (0, 3),
            "a rank down leaves three to the next"
        );
        assert!(!rank.debit());
        assert_eq!((rank.rank, rank.kills), (0, 2));
        rank.set(0);
        assert!(!rank.debit());
        assert_eq!((rank.rank, rank.kills), (0, 0), "no rank to lose");
    }

    #[test]
    fn a_pickup_starts_a_count_of_400() {
        let mut power = Power::default();
        power.start(Timed::Ceasefire);
        assert_eq!(power.bits, PowerUps::CEASEFIRE);
        assert_eq!(power.steps_left(Timed::Ceasefire), 400);
        assert_eq!(power.steps_left(Timed::Slowed), 0);
        assert_eq!(
            Timed::ALL.map(Timed::shade_table),
            [ShadeTable::Sand, ShadeTable::Yellow, ShadeTable::Yellow]
        );
    }
}
