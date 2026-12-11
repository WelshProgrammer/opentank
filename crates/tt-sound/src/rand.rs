//! The random numbers of the sound: the C library's `rand`.

/// The generator's state. Only the sound draws from it, it starts at 1 when the program
/// starts and it runs on across levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rand(u32);

impl Default for Rand {
    fn default() -> Self {
        Self(1)
    }
}

impl Rand {
    const MULTIPLIER: u32 = 214_013;
    const INCREMENT: u32 = 2_531_011;
    const MASK: u32 = 32_767;

    /// The next number, 0 to 32,767: the state becomes itself times 214,013 plus
    /// 2,531,011 in 32 bits, and the number is its top half without the sign bit.
    pub fn draw(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(Self::MULTIPLIER)
            .wrapping_add(Self::INCREMENT);
        (self.0 / 65_536) & Self::MASK
    }

    /// The next number modulo `bound`, or 0 with no draw when `bound` is 0, where the
    /// original would divide by 0.
    pub fn below(&mut self, bound: u32) -> u32 {
        if bound == 0 { 0 } else { self.draw() % bound }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_numbers_are_those_of_a_seed_of_1() {
        let mut rand = Rand::default();
        let first: Vec<u32> = (0..5).map(|_| rand.draw()).collect();
        assert_eq!(first, [41, 18_467, 6_334, 26_500, 19_169]);
        assert_eq!(rand.below(0), 0);
        assert_eq!(rand.below(3), 15_724 % 3);
    }
}
