//! The random number source of `tanktics.exe`.
//!
//! The game draws every random number from one 32-bit state, so a level plays out the same way
//! only when each draw is made in the game's order from the game's seed.

#![forbid(unsafe_code)]

/// The game's random source: one 32-bit state, stepped at each draw.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Random {
    state: u32,
}

impl Random {
    /// The seed the level set-up gives the source before a level loads.
    /// Its four bytes read `TOMK` from the high byte down.
    pub const LEVEL_SEED: u32 = 1_414_483_275;

    /// How many values a draw takes: a draw runs from 0 to 32,767.
    pub const DRAW_VALUES: u16 = 32_768;

    /// What a step multiplies the state by.
    const MULTIPLIER: u32 = 1_103_515_243;

    /// What a step then adds.
    const INCREMENT: u32 = 12_345;

    /// The middle of a draw's range, which [`Random::either_way`] centres on.
    const MIDDLE: i32 = 16_384;

    /// What [`Random::far_either_way`] multiplies a draw by.
    const FAR: i32 = 4;

    /// A source that starts from `seed`, as the game seeds it.
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// The state, which the next draw steps from.
    #[must_use]
    pub const fn state(&self) -> u32 {
        self.state
    }

    /// Steps the state and gives bits 16 to 30 of the new one, as the game does: the upper
    /// half of the state without its top bit.
    pub const fn draw(&mut self) -> u16 {
        self.state = self
            .state
            .wrapping_mul(Self::MULTIPLIER)
            .wrapping_add(Self::INCREMENT);
        let [_, _, low, high] = self.state.to_le_bytes();
        u16::from_le_bytes([low, high]) % Self::DRAW_VALUES
    }

    /// A draw modulo `bound`, as the game gives it: a number below `bound`. A bound of 0 gives
    /// 0 and leaves the state as it was.
    pub fn below(&mut self, bound: u32) -> u32 {
        if bound == 0 {
            return 0;
        }
        u32::from(self.draw()) % bound
    }

    /// A draw times `scale`, less `less`: from −`less` up to 32,767 × `scale` − `less`. The
    /// game takes a draw's 15 bits this way for the spread of a velocity or a place.
    pub fn scaled(&mut self, scale: i32, less: i32) -> i32 {
        i32::from(self.draw()) * scale - less
    }

    /// A draw less 16,384: from −16,384 to 16,383, a quarter of a map point either way.
    pub fn either_way(&mut self) -> i32 {
        self.scaled(1, Self::MIDDLE)
    }

    /// A draw times 4, less 65,536: from −65,536 to 65,532, a map point either way.
    pub fn far_either_way(&mut self) -> i32 {
        self.scaled(Self::FAR, Self::FAR * Self::MIDDLE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One step of the state by 64-bit arithmetic, cut to its low 32 bits.
    fn stepped(state: u32) -> u32 {
        let wide = u64::from(state) * 1_103_515_243 + 12_345;
        u32::try_from(wide % 4_294_967_296).unwrap()
    }

    /// Bits 16 to 30 of a state.
    fn drawn_from(state: u32) -> u32 {
        state / 65_536 % 32_768
    }

    #[test]
    fn a_draw_is_bits_16_to_30_of_the_stepped_state() {
        let mut random = Random::new(0);
        assert_eq!(random.draw(), 0);
        assert_eq!(random.state(), 12_345);

        let mut random = Random::new(1);
        assert_eq!(random.draw(), 16_838);
        assert_eq!(random.state(), 1_103_527_588);

        let mut random = Random::new(u32::MAX);
        let state = stepped(u32::MAX);
        assert_eq!(u32::from(random.draw()), drawn_from(state));
        assert_eq!(random.state(), state);
    }

    #[test]
    fn draws_follow_one_another_from_the_state() {
        let mut random = Random::new(Random::LEVEL_SEED);
        let mut state = Random::LEVEL_SEED;
        for _ in 0..1000 {
            state = stepped(state);
            let draw = random.draw();
            assert_eq!(u32::from(draw), drawn_from(state));
            assert!(draw < Random::DRAW_VALUES);
        }
        assert_eq!(random.state(), state);
    }

    #[test]
    fn the_level_seed_reads_as_four_letters() {
        assert_eq!(Random::LEVEL_SEED.to_be_bytes(), *b"TOMK");
    }

    #[test]
    fn a_bounded_draw_is_a_draw_modulo_the_bound() {
        let mut bounded = Random::new(Random::LEVEL_SEED);
        let mut plain = bounded.clone();
        for bound in [1, 2, 3, 7, 100, 32_768, 40_000, u32::MAX] {
            let value = bounded.below(bound);
            assert_eq!(value, u32::from(plain.draw()) % bound);
            assert_eq!(bounded, plain);
        }
    }

    #[test]
    fn a_spread_is_a_draw_scaled_and_moved_down() {
        let mut spread = Random::new(Random::LEVEL_SEED);
        let mut plain = spread.clone();
        for _ in 0..100 {
            assert_eq!(spread.either_way(), i32::from(plain.draw()) - 16_384);
            assert_eq!(spread.far_either_way(), i32::from(plain.draw()) * 4 - 65_536);
            assert_eq!(spread.scaled(2, 19_661), i32::from(plain.draw()) * 2 - 19_661);
        }
        assert_eq!(spread, plain);
    }

    #[test]
    fn a_bound_of_0_gives_0_without_a_draw() {
        let mut random = Random::new(7);
        assert_eq!(random.below(0), 0);
        assert_eq!(random.state(), 7);
    }
}
