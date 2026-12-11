//! A tank's parts settling on one another.

use std::cmp::Ordering;

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;
use tt_maths::rounded;

use super::World;
use super::velocity::GRAVITY;
use crate::hit;

/// The drag on a part moving up or down its stack each step.
const DRAG: f64 = 63_898.0 / 65_536.0;

/// The ceiling of the top part: 999 map points.
const NO_CEILING: i32 = 65_470_464;

/// The share of the speed two parts give back when they meet: a half.
const BOUNCE: i32 = 32_768;

impl World {
    /// Moves each part of the tank at `tank` up or down its stack by its own y velocity,
    /// after the tank's mover on every step the tank is moved.
    ///
    /// The bottom part never moves. Each other part, from the top down, slows by [`DRAG`]
    /// and falls by [`GRAVITY`] unless it sits exactly on the part below. A part that runs
    /// into the part above or below stops against it, and the two meet with half the speed
    /// given back. A part landing on the bottom part bounces off it alone, at a quarter of
    /// its speed, and a part left rising slower than gravity after landing stops. The top
    /// part can rise 999 map points.
    pub(super) fn settle_parts(&mut self, tank: usize, trig: &TrigTable) {
        let parts: Vec<usize> = self.sim.objects[tank]
            .parts()
            .iter()
            .map(|part| part.index())
            .collect();
        let Some(&bottom) = parts.first() else {
            return;
        };
        self.sim.objects[bottom].velocity[1] = Fixed::ZERO;
        for k in (1..parts.len()).rev() {
            let (part, below) = (parts[k], parts[k - 1]);
            let above = parts.get(k + 1).copied();
            let y = |index: usize| self.sim.objects[index].pose.position[1].0;
            let floor = y(below).wrapping_add(self.sim.objects[below].model_bounds.highest[1].0);
            let ceiling = above.map_or(NO_CEILING, |above| {
                y(above).wrapping_add(self.sim.objects[above].model_bounds.lowest[1].0)
            });
            let object = &self.sim.objects[part];
            let (least, greatest) = (object.model_bounds.lowest[1].0, object.model_bounds.highest[1].0);
            let mut v = rounded(f64::from(object.velocity[1].0) * DRAG);
            if y(part).wrapping_add(least) != floor {
                v = v.wrapping_sub(GRAVITY);
            }
            let object = &mut self.sim.objects[part];
            object.velocity[1] = Fixed(v);
            let mut pose = object.pose;
            pose.position[1].0 = pose.position[1].0.wrapping_add(v);
            let at = pose.position[1].0;
            match v.cmp(&0) {
                Ordering::Greater => {
                    if at.wrapping_add(greatest) > ceiling {
                        pose.position[1].0 = ceiling.wrapping_sub(greatest);
                        if let Some(above) = above {
                            self.meet(part, above);
                        }
                    }
                }
                Ordering::Less => {
                    if at.wrapping_add(least) < floor {
                        pose.position[1].0 = floor.wrapping_sub(least);
                        if k > 1 {
                            self.meet(part, below);
                        } else {
                            self.sim.objects[part].velocity[1] = Fixed(v.wrapping_neg() >> 2);
                        }
                        let speed = &mut self.sim.objects[part].velocity[1];
                        if speed.0 > 0 && speed.0 < GRAVITY {
                            *speed = Fixed::ZERO;
                        }
                    }
                }
                Ordering::Equal => continue,
            }
            self.place(part, pose, trig);
        }
    }

    /// Two parts meeting along y, with half the speed given back.
    fn meet(&mut self, part: usize, other: usize) {
        let along = |index: usize| {
            let object = &self.sim.objects[index];
            (object.weight.0, object.velocity[1].0)
        };
        let (first, second) = hit::collide(along(part), along(other), BOUNCE);
        self.sim.objects[part].velocity[1] = Fixed(first);
        self.sim.objects[other].velocity[1] = Fixed(second);
    }
}
