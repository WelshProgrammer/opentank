//! One object's matrix as another sees it.

use tt_formats::trig::TrigTable;
use tt_maths::Matrix;

use super::World;
use crate::object::ObjectNumber;
use crate::seen;

/// One entry of the path from one object to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Step 3, on the way up: the object's own matrix is multiplied in.
    Up(usize),
    /// Step 2, on the way down: the object's own matrix undone is multiplied in.
    Down(usize),
}

impl World {
    /// The object at `index` and each parent above it, the nearest first.
    fn upwards(&self, index: usize) -> impl Iterator<Item = usize> {
        let parent = |index: &usize| self.sim.objects[*index].parent.map(ObjectNumber::index);
        std::iter::successors(Some(index), parent)
    }

    /// Whether `above` is `below` or one of its parents.
    fn is_ancestor(&self, above: usize, below: usize) -> bool {
        self.upwards(below).any(|index| index == above)
    }

    /// The objects from `from` up to and including `top`, or up to the last when `top` is
    /// the world.
    fn up_to(&self, from: usize, top: Option<usize>) -> Vec<usize> {
        let mut path = Vec::new();
        for index in self.upwards(from) {
            path.push(index);
            if Some(index) == top {
                break;
            }
        }
        path
    }

    /// The objects below `top` on the way down to `to`, the highest first. The world as
    /// `top` gives the whole way down.
    fn down_from(&self, top: Option<usize>, to: usize) -> Vec<usize> {
        let mut path: Vec<usize> = self.upwards(to).take_while(|index| Some(*index) != top).collect();
        path.reverse();
        path
    }

    /// The path from `x` to `y`, with the world as `None`.
    ///
    /// When `y` is above `x`, or is the world, the path goes up from `x` to `y`. When `x`
    /// is above `y` it goes down from below `x` to `y`. Otherwise it goes up from `x` to
    /// the first object above both, looked for from the parent of `y` upwards,
    /// or to the top when there is none, and then down to `y`.
    fn path(&self, x: usize, y: Option<usize>) -> Vec<Step> {
        let Some(y) = y else {
            return self.up_to(x, None).into_iter().map(Step::Up).collect();
        };
        if self.is_ancestor(x, y) {
            return self.down_from(Some(x), y).into_iter().map(Step::Down).collect();
        }
        if self.is_ancestor(y, x) {
            return self.up_to(x, Some(y)).into_iter().map(Step::Up).collect();
        }
        let above_y = self.sim.objects[y].parent.map(ObjectNumber::index);
        let shared =
            above_y.and_then(|parent| self.upwards(parent).find(|index| self.is_ancestor(*index, x)));
        let up = self.up_to(x, shared).into_iter().map(Step::Up);
        let down = self.down_from(shared, y).into_iter().map(Step::Down);
        up.chain(down).collect()
    }

    /// The matrix of the object at `x` as the object at `y` sees it, or as the world does
    /// for `None`.
    ///
    /// The way up takes in the matrix of the object it ends at, so with a shared parent, or
    /// with `y` above `x`, the answer is as the parent of that object sees it. With `x`
    /// above `y` the original starts from a product it has not yet written; the identity
    /// stands for it here.
    pub(super) fn seen(&self, x: usize, y: Option<usize>, trig: &TrigTable) -> Matrix {
        self.path(x, y)
            .into_iter()
            .fold(Matrix::IDENTITY, |so_far, step| match step {
                Step::Up(index) => self.sim.objects[index].own.product(&so_far),
                Step::Down(index) => seen::inverse(&self.sim.objects[index].pose, trig).product(&so_far),
            })
    }
}
