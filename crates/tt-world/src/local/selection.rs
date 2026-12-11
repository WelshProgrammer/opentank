//! The tanks the player has chosen.

use crate::object::ObjectNumber;

/// The chosen tanks, in the order they were chosen.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Selection(Vec<ObjectNumber>);

impl Selection {
    /// The chosen tanks.
    #[must_use]
    pub fn tanks(&self) -> &[ObjectNumber] {
        &self.0
    }

    /// Whether `tank` is among them.
    #[must_use]
    pub fn contains(&self, tank: ObjectNumber) -> bool {
        self.0.contains(&tank)
    }

    /// Adds `tank` at the end. A tank already in the list is not added again;
    /// the original stores the number without looking for it.
    pub(crate) fn add(&mut self, tank: ObjectNumber) {
        if !self.contains(tank) {
            self.0.push(tank);
        }
    }

    /// Takes `tank` out and says whether it was there.
    pub(crate) fn remove(&mut self, tank: ObjectNumber) -> bool {
        let before = self.0.len();
        self.0.retain(|chosen| *chosen != tank);
        self.0.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tank(index: usize) -> ObjectNumber {
        ObjectNumber::new(index).unwrap()
    }

    #[test]
    fn tanks_go_in_once_and_come_out() {
        let mut selection = Selection::default();
        selection.add(tank(4));
        selection.add(tank(9));
        selection.add(tank(4));
        assert_eq!(selection.tanks(), [tank(4), tank(9)]);
        assert!(selection.contains(tank(9)) && !selection.contains(tank(5)));
        assert!(selection.remove(tank(4)));
        assert!(!selection.remove(tank(4)));
        assert_eq!(selection.tanks(), [tank(9)]);
    }
}
