//! The blast a projectile with a blast radius ends in: the push and the damage to every
//! object in reach, the splash and the harm to the terrain sprites.

use tt_formats::Fixed;
use tt_formats::objects::ProjectileRecord;
use tt_maths::{float_ratio, float_term, unit};

use super::{Tables, World};
use crate::armour::{Armour, ArmourClass};
use crate::liquid::record::HIT_SLOTS;
use crate::object::{Flags, Reaches};
use crate::shot::Shot;

/// The armour class of every terrain sprite, which the original writes for all 123 types.
pub(super) const SPRITE_ARMOUR: Armour = Armour {
    less: 0,
    class: ArmourClass::Scenery.raw(),
};

/// The most a blast adds to a velocity along the line from it.
const HARDEST_PUSH: i32 = 16_384;

/// The drops a splash throws, and how far over the surface it and they start.
const SPLASH_DROPS: usize = 16;
const SPLASH_RISE: i32 = 6_553;

/// The last map point along x and along z.
const LAST_POINT: i32 = 127;

fn square(value: i32) -> i32 {
    float_term(value, value)
}

/// What a blast of strength `k` adds to the velocity of an object of weight `weight` at
/// `line` from it, with `d` the square of the distance: along the line, by k
/// over d² and over the weight, and never more than 16,384. Nothing for no weight.
#[must_use]
pub fn push(line: [i32; 3], d: i32, k: i16, weight: i32) -> [i32; 3] {
    if k == 0 || weight == 0 {
        return [0; 3];
    }
    let d = d.max(Fixed::ONE.0);
    let q = float_ratio(i32::from(k).wrapping_mul(Fixed::ONE.0), square(d));
    let scale = float_ratio(q, weight).min(HARDEST_PUSH);
    let (unit, _) = unit(line);
    unit.map(|part| float_term(part, scale))
}

impl World {
    /// The blast of the projectile at `p` as it ends.
    ///
    /// A projectile in a liquid whose record's first and fourth damage values do not sum to 0
    /// splashes first. Then every object within the blast's radius plus its own reach,
    /// the projectile included, is pushed and takes the record's full damage, and the terrain
    /// sprites in reach are harmed.
    pub(super) fn blast(&mut self, p: usize, shot: Shot, record: &ProjectileRecord, tables: &Tables<'_>) {
        let k = record.damage[0].wrapping_add(record.damage[3]);
        let centre = self.sim.objects[p].world.translation();
        if self.sim.objects[p].soak.in_liquid && k != 0 {
            let reach = Reaches::of(&self.sim.objects[p].model_bounds).sphere.0;
            self.splash(centre, reach);
        }
        for index in 0..self.sim.objects.len() {
            let object = &self.sim.objects[index];
            if object.gone {
                continue;
            }
            let at = object.world.translation();
            let line = [0, 1, 2].map(|axis| at[axis].wrapping_sub(centre[axis]));
            let d = line
                .iter()
                .fold(0_i32, |sum, part| sum.wrapping_add(square(*part)));
            let reach = record.blast_radius.0.wrapping_add(object.reaches.sphere.0);
            if d > square(reach) {
                continue;
            }
            let push = push(line, d, k, object.weight.0);
            if k != 0 {
                let object = &mut self.sim.objects[index];
                for (speed, push) in object.velocity.iter_mut().zip(push) {
                    *speed = Fixed(speed.0.wrapping_add(push));
                }
                object.flags.insert(Flags::MOVED);
                object.lift();
            }
            self.damage(shot, record, index, true, tables);
        }
        self.blast_sprites(centre, record);
    }

    /// The splash of a blast at `centre` over a liquid: a splash a tenth of a map point over
    /// the surface, and 16 drops thrown from within `reach` of the centre, each moving up to
    /// a map point a step either way and rising by a tenth to three tenths of one. Each
    /// drop's place is drawn from the random numbers before the drop is made, its velocity
    /// after. The liquid is then stirred at the centre's map point. A reach of 0, which the
    /// original would divide by, puts every drop at the centre.
    fn splash(&mut self, centre: [i32; 3], reach: i32) {
        let Some((level, liquid)) = self.liquid_at(Fixed(centre[0]), Fixed(centre[2])) else {
            return;
        };
        let over = level.wrapping_add(SPLASH_RISE);
        if let Some(splash) = self.make_splash(Some(liquid)) {
            self.send_effect(splash, [centre[0], over, centre[2]], [0; 3]);
        }
        let spread = u32::try_from(reach).unwrap_or(0).wrapping_mul(2);
        for _ in 0..SPLASH_DROPS {
            let mut near = |middle: i32| {
                let off = i32::try_from(self.sim.random.below(spread)).unwrap_or(0);
                middle.wrapping_add(off).wrapping_sub(reach)
            };
            let at = [near(centre[0]), over, near(centre[2])];
            let Some(drop) = self.make_drop_effect(Some(liquid)) else {
                continue;
            };
            let across = self.sim.random.far_either_way();
            let up = i32::from(self.sim.random.draw() % 13_107) + SPLASH_RISE;
            let velocity = [across, up, self.sim.random.far_either_way()];
            self.send_effect(drop, at, velocity);
        }
        if let (Some(x), Some(z)) = (Self::whole_point(centre[0]), Self::whole_point(centre[2])) {
            self.sim.liquids.raise(x, z, super::wet::STIRRED_SPLASHING);
        }
    }

    /// The harm of a blast to the terrain sprites. Each sprite on a map point within the
    /// blast's radius of `centre` along x and z, whose height overlaps the radius about the
    /// centre's y, takes the record's damage through [`SPRITE_ARMOUR`], which keeps only the
    /// seventh value. The damage is not scaled by the shot's multiplier.
    fn blast_sprites(&mut self, centre: [i32; 3], record: &ProjectileRecord) {
        let radius = record.blast_radius.0;
        let span = |middle: i32| {
            let point = |at: i32| (at >> 16).clamp(0, LAST_POINT);
            point(middle.wrapping_sub(radius))..=point(middle.wrapping_add(radius))
        };
        let (across, along) = (span(centre[0]), span(centre[2]));
        let sum = (0..HIT_SLOTS).fold(0_i16, |sum, slot| {
            sum.wrapping_add(SPRITE_ARMOUR.taken(slot, record.damage[slot]))
        });
        if sum == 0 {
            return;
        }
        let mut destroyed = Vec::new();
        for (number, sprite) in self.sim.sprites.iter_mut().enumerate() {
            let (x, z) = sprite.point();
            let (foot, part_way) = sprite.heights();
            let in_reach = across.contains(&i32::from(x))
                && along.contains(&i32::from(z))
                && part_way.0 >= centre[1].wrapping_sub(radius)
                && foot.0 <= centre[1].wrapping_add(radius);
            if sprite.in_use() && in_reach && sprite.harm(sum) {
                destroyed.push(number);
            }
        }
        for number in destroyed {
            self.leave_sprite(number);
        }
    }
}
