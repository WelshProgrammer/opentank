//! Shakes of the ground: the list a boulder that breaks and a part-o-matic that blows up
//! add to, and the view of the map reads.

/// One shake. Its strength is also the steps it has left and how many map points it reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Shake {
    /// The strength, which drops by 1 a step.
    pub strength: u16,
    /// The map point of its middle along x.
    pub x: i32,
    /// The map point of its middle along z.
    pub z: i32,
}

/// The shakes that are running, in the order they were queued.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Shakes(Vec<Shake>);

impl Shakes {
    /// How many shakes the list holds at most.
    pub const MOST: usize = 16;

    /// The shakes that are running.
    #[must_use]
    pub fn running(&self) -> &[Shake] {
        &self.0
    }

    /// Queues a shake of `strength` about the map point (`x`, `z`). A full list takes no more.
    pub fn queue(&mut self, strength: u16, x: i32, z: i32) {
        if self.0.len() < Self::MOST {
            self.0.push(Shake { strength, x, z });
        }
    }

    /// One step of the list: a shake with strength left loses 1, and one with none is taken out. So
    /// a shake queued with a strength of n is in the list for n + 1 steps.
    pub fn count_down(&mut self) {
        self.0.retain_mut(|shake| {
            let running = shake.strength != 0;
            shake.strength = shake.strength.saturating_sub(1);
            running
        });
    }

    /// The shake at the map point (`x`, `z`): the greatest strength among the shakes that reach the
    /// point, kept to a byte, or 0. A shake reaches the points whose distance from its middle,
    /// squared, is no more than its strength squared; the products are 32 bits wide.
    #[must_use]
    pub fn at(&self, x: i32, z: i32) -> u8 {
        let square = |value: i32| value.wrapping_mul(value);
        self.0.iter().fold(0, |strongest: u8, shake| {
            let apart = square(x.wrapping_sub(shake.x)).wrapping_add(square(z.wrapping_sub(shake.z)));
            if apart > square(i32::from(shake.strength)) {
                return strongest;
            }
            let [kept, _] = shake.strength.max(u16::from(strongest)).to_le_bytes();
            kept
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shake_lasts_one_step_more_than_its_strength() {
        let mut shakes = Shakes::default();
        shakes.queue(2, 5, 5);
        let mut strengths = Vec::new();
        while let [shake] = shakes.running() {
            strengths.push(shake.strength);
            shakes.count_down();
        }
        assert_eq!(strengths, [2, 1, 0]);
    }

    #[test]
    fn the_list_holds_sixteen_and_closes_up_behind_one_that_ends() {
        let mut shakes = Shakes::default();
        for strength in 0..20 {
            shakes.queue(strength, i32::from(strength), 0);
        }
        assert_eq!(shakes.running().len(), Shakes::MOST);
        shakes.count_down();
        let left: Vec<(u16, i32)> = shakes
            .running()
            .iter()
            .map(|shake| (shake.strength, shake.x))
            .collect();
        let expected: Vec<(u16, i32)> = (1..16).map(|made: u16| (made - 1, i32::from(made))).collect();
        assert_eq!(left, expected);
    }

    #[test]
    fn the_strongest_shake_in_reach_is_felt() {
        let mut shakes = Shakes::default();
        shakes.queue(16, 10, 10);
        shakes.queue(32, 40, 10);
        assert_eq!(
            shakes.at(10, 10),
            32,
            "30 points from the second, which reaches 32"
        );
        assert_eq!(shakes.at(10, 26), 16, "16 from the first and past the second");
        assert_eq!(shakes.at(10, 27), 0);
        assert_eq!(shakes.at(0, 0), 16, "200 is no more than 256");
        assert_eq!(shakes.at(72, 10), 32);
        assert_eq!(shakes.at(73, 10), 0);
    }

    #[test]
    fn a_strength_past_a_byte_keeps_its_low_byte() {
        let mut shakes = Shakes::default();
        shakes.queue(300, 0, 0);
        assert_eq!(shakes.at(0, 0), 44);
    }
}
