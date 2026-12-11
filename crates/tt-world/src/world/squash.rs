//! Flattening: what a falling boulder or tank does to the thing it lands on.

use tt_maths::Matrix;

use super::World;
use crate::object::{Flags, ObjectNumber};

/// The steps a squashed copy lasts.
const COPY_LIFE: u16 = 12;

/// What a squashed copy's matrix is multiplied by each step: 0.9, 0.8 and 0.9 on the three
/// axes.
const SQUEEZE: Matrix = Matrix::new([[58_982, 0, 0, 0], [0, 52_428, 0, 0], [0, 0, 58_982, 0]]);

impl World {
    /// Flattens the object at `index`: it is destroyed, to be freed when the
    /// step ends, with everything below it when it has no parent, and a
    /// squashed copy of each model is left.
    ///
    /// The copies are made for the object, the siblings after it in its parent's list
    /// and everything below each of them, so flattening a part of a tank also copies
    /// the parts put on before it, which are not destroyed. Each copy is the model at
    /// the object's world matrix for 12 steps, squeezed again each step. No random
    /// number is drawn.
    pub(super) fn flatten(&mut self, index: usize) {
        self.destroy(index);
        if self.sim.objects[index].parent.is_none() {
            let mut below: Vec<usize> = self.live_children(index).collect();
            while let Some(child) = below.pop() {
                self.sim.objects[child].flags.insert(Flags::DESTROYED);
                below.extend(self.live_children(child));
            }
        }
        let mut copied = Vec::new();
        self.squashed(index, &mut copied);
        for index in copied {
            let object = &self.sim.objects[index];
            let (Some(model), matrix) = (object.model, object.world) else {
                continue;
            };
            if let Some(copy) = self.make_model(model.get(), COPY_LIFE, None) {
                self.change_effect(copy, |effect| effect.matrix = matrix);
                self.set_spinning(copy, SQUEEZE);
            }
        }
    }

    /// The order flattening makes its copies in from the object at `index`: the sibling
    /// after it and all that leads to, its first child and all that leads to, and then
    /// the object itself.
    fn squashed(&self, index: usize, order: &mut Vec<usize>) {
        let live = |number: &ObjectNumber| !self.sim.objects[number.index()].gone;
        let parent = self.sim.objects[index].parent.map(ObjectNumber::index);
        let next = parent.and_then(|parent| {
            let listed = &self.sim.objects[parent].children;
            let place = listed.iter().position(|child| child.index() == index)?;
            listed.get(place + 1).copied().filter(live)
        });
        if let Some(next) = next {
            self.squashed(next.index(), order);
        }
        if let Some(first) = self.sim.objects[index].children.first().copied().filter(live) {
            self.squashed(first.index(), order);
        }
        order.push(index);
    }

    /// The live children of the object at `index`.
    fn live_children(&self, index: usize) -> impl Iterator<Item = usize> + use<> {
        let children: Vec<usize> = self.sim.objects[index]
            .children
            .iter()
            .map(|child| child.index())
            .filter(|child| !self.sim.objects[*child].gone)
            .collect();
        children.into_iter()
    }
}
