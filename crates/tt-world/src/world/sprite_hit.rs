//! A mover that hits a terrain sprite: the search over the map points under its box, the
//! move undone and the answer by the mover's kind.

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::objects::Projectile;
use tt_formats::trig::{TURN, TrigTable};
use tt_maths::{angle_of, cross, float_term, float_term_of_singles, rounded, single, unit};

use super::blast::SPRITE_ARMOUR;
use super::effects::SMOKE_RISE;
use super::sprites::squared;
use super::{Tables, World};
use crate::effect::{Effect, Smoke};
use crate::liquid::record::Record;
use crate::object::{Flags, Kind, Pose};
use crate::shot::Shot;
use crate::sound::Sample;
use crate::sprite::SpriteBits;

/// How far a tank's middle may be from a point's middle, squared in map units: one map
/// point.
const TANK_NEAR: i32 = Fixed::ONE.0;

/// Half a map point, which reaches add to their own.
const HALF_POINT: i32 = Fixed::ONE.0 / 2;

/// The speed an object with no speed across a sprite's normal is pushed off at.
const PUSHED_OFF: i32 = 32_768;

/// The least speed whose bounce off a sprite is heard.
const HEARD_BOUNCE: i32 = 32_768;

/// The places a projectile's record has for damage.
const DAMAGE_SLOTS: usize = 7;

/// The damage value whose hit a sprite set alight by a flame takes, the third.
const BURN_VALUE: usize = 2;

/// The steps between two hits of a sprite a flame sets alight.
const SLAB_BURN_WAIT: u8 = 20;

/// The smoke a flame leaves as it hits a sprite.
const SLAB_SMOKE: Smoke = Smoke::Slow;

impl World {
    /// The terrain sprite the mover at `index` hit, if any: the first, x by x and then z
    /// by z, on a map point under its box whose sprite is near enough and above the
    /// bottom of the box. A tank is near enough within one map point of the point's
    /// middle, anything else within its reach and half a point.
    pub(super) fn sprite_hit(&self, index: usize) -> Option<usize> {
        let object = &self.sim.objects[index];
        let [x, y, z] = object.world.translation();
        let span = |middle: i32, axis: usize, last: u8| {
            let point = |edge: Fixed| middle.wrapping_add(edge.0) / Fixed::ONE.0;
            let low = point(object.bounds.lowest[axis]).max(0);
            let high = point(object.bounds.highest[axis]).min(i32::from(last) - 1);
            low..=high
        };
        let limit = if object.kind == Kind::Tank {
            TANK_NEAR
        } else {
            squared(object.reaches.sphere.0.wrapping_add(HALF_POINT), true)
        };
        let bottom = y.wrapping_add(object.bounds.lowest[1].0);
        let near = |(px, pz): (u8, u8)| {
            let off = |at: i32, point: u8| at.wrapping_sub(i32::from(point) * Fixed::ONE.0 + HALF_POINT);
            squared(off(x, px), true).wrapping_add(squared(off(z, pz), true)) < limit
        };
        let (across, along) = (
            span(x, 0, self.sim.map.width()),
            span(z, 2, self.sim.map.height()),
        );
        across
            .flat_map(|px| along.clone().map(move |pz| (px, pz)))
            .find_map(|(px, pz)| {
                self.sim.sprites.iter().position(|sprite| {
                    sprite.in_use()
                        && (i32::from(sprite.point().0), i32::from(sprite.point().1)) == (px, pz)
                        && near(sprite.point())
                        && bottom < sprite.heights().1.0
                })
            })
    }

    /// What follows a hit on the sprite at `sprite` by the mover at `index`: the mover is
    /// [`Flags::TOUCHED`] and put back where it was as the step began. Then a tank simply
    /// stops, a projectile goes by its number, a drop of liquid has its own answer, and
    /// anything else bounces off the sprite.
    pub(super) fn meet_sprite(&mut self, index: usize, sprite: usize, tables: &Tables<'_>) {
        let object = &mut self.sim.objects[index];
        object.flags.insert(Flags::TOUCHED);
        let pose = Pose {
            position: object.copy.position,
            turn: object.pose.turn,
        };
        self.place(index, pose, tables.trig);
        match self.sim.objects[index].kind {
            Kind::Tank => {}
            Kind::Drop(drop) => self.drop_meets_sprite(index, drop.liquid, sprite),
            Kind::Shot(shot) => self.shot_meets_sprite(index, shot, sprite, tables),
            _ => self.bounce_off_sprite(index, sprite, tables.trig),
        }
    }

    /// A projectile's answer to a sprite. A flamethrower's flame is freed with a puff of
    /// smoke and sets an unlit sprite alight, enough hits of its third damage value 20
    /// steps apart to burn the sprite down; a sprite already burning or fireproof is hit
    /// as below. The Ripper's shot plays [`Sample::RIPPER_HIT`], moves on through and hits
    /// the sprite. Any other is freed, hits the sprite and bounces off it. Only a
    /// projectile with no blast radius hits the sprite. The freeing, the hit and the
    /// bounce come in that order.
    fn shot_meets_sprite(&mut self, index: usize, shot: Shot, sprite: usize, tables: &Tables<'_>) {
        let record = *tables.projectiles.get(shot.number);
        let (freed, bounces) = match shot.projectile() {
            crate::shot::numbered!() => {
                self.warn_of_numbered_shot(index, shot, "hit a terrain sprite");
                (true, true)
            }
            Projectile::StoneAgeFlamethrower
            | Projectile::MedievalFlamethrower
            | Projectile::ModernFlamethrower
            | Projectile::FutureFlamethrower => {
                self.destroy(index);
                let at = self.sim.objects[index].world.translation();
                if let Some(smoke) = self.make_smoke(SLAB_SMOKE) {
                    self.send_effect(smoke, at, [0, SMOKE_RISE, 0]);
                }
                let unlit = SpriteBits::FIREPROOF | SpriteBits::BURNING;
                if !self.sim.sprites[sprite].bits().intersects(unlit) {
                    let value = record.damage[BURN_VALUE];
                    if let Some(hits) = self.sim.sprites[sprite].strength().checked_div(value) {
                        let byte = |value: i16| value.to_le_bytes()[0];
                        let number = u16::try_from(sprite).unwrap_or(u16::MAX);
                        self.light_sprite(number, byte(hits.wrapping_add(1)), SLAB_BURN_WAIT, byte(value));
                    }
                    return;
                }
                (true, false)
            }
            Projectile::Ripper => {
                self.play(Sample::RIPPER_HIT, index);
                let object = &self.sim.objects[index];
                let mut pose = object.pose;
                for (place, speed) in pose.position.iter_mut().zip(object.velocity) {
                    place.0 = place.0.wrapping_add(speed.0);
                }
                self.place(index, pose, tables.trig);
                (false, false)
            }
            _ => (true, true),
        };
        if freed {
            self.destroy(index);
        }
        if record.blast_radius == Fixed::ZERO {
            self.harm_sprite(sprite, record.damage);
        }
        if bounces {
            self.bounce_off_sprite(index, sprite, tables.trig);
        }
    }

    /// The answer of a drop of liquid `liquid` at `index` to the sprite at `sprite`: the
    /// drop is freed, a liquid that harms hits the sprite, and any liquid but lava puts a
    /// burning sprite out. A drop of no liquid, as its maker leaves it, hits nothing where
    /// the original would read a record past the seven liquids'.
    fn drop_meets_sprite(&mut self, index: usize, liquid: Option<Liquid>, sprite: usize) {
        self.destroy(index);
        if let Some(liquid) = liquid {
            let record = Record::of(liquid);
            if record.harms() {
                let mut values = [0; DAMAGE_SLOTS];
                if let Some(value) = values.get_mut(usize::from(record.slot)) {
                    *value = record.amount;
                }
                self.harm_sprite(sprite, values);
            }
        }
        if liquid != Some(Liquid::Lava) && self.sim.sprites[sprite].is_burning() {
            self.sim.sprites[sprite].put_out();
        }
    }

    /// Hits the sprite at `sprite` with seven damage values through the sprites' armour,
    /// which can destroy it and leave its effect.
    fn harm_sprite(&mut self, sprite: usize, values: [i16; DAMAGE_SLOTS]) {
        let sum = (0..DAMAGE_SLOTS).fold(0_i16, |sum, slot| {
            sum.wrapping_add(SPRITE_ARMOUR.taken(slot, values[slot]))
        });
        if sum != 0 && self.sim.sprites[sprite].harm(sum) {
            self.leave_sprite(sprite);
        }
    }

    /// The bounce of the object at `index` off the sprite at `sprite`.
    ///
    /// The object bounces off away from the sprite's middle at half its speed, or is pushed
    /// straight off at half a map point a step when it met the sprite head on. A burning
    /// object sets an unlit sprite alight with its own fire, and then a burning sprite sets
    /// an unlit object alight with the sprite's. A bounce faster than half a map point a
    /// step is heard. A sprite with no effect is passed over.
    fn bounce_off_sprite(&mut self, index: usize, sprite: usize, trig: &TrigTable) {
        let Some(centre) = self.sim.sprites[sprite]
            .record()
            .and_then(|record| self.sim.effects.get(record))
            .map(Effect::position)
        else {
            return;
        };
        let object = &self.sim.objects[index];
        let position = object.world.translation();
        let towards = [0, 1, 2].map(|axis| position[axis].wrapping_sub(centre[axis]));
        let (normal, _) = unit(towards);
        let (back, speed) = unit(object.velocity.map(|part| part.0.wrapping_neg()));
        let (side, _) = unit(cross(back, normal));
        let (along, _) = unit(cross(side, normal));
        let scale = |vector: [i32; 3], by: i32| vector.map(|part| float_term(part, by));
        let angle = angle_of(normal, back, trig);
        let velocity = if angle == 0 {
            scale(normal, PUSHED_OFF)
        } else {
            let entry = usize::from(angle) % TURN;
            let off = scale(normal, halved(trig.cos(entry).0, speed));
            let on = scale(along, halved(trig.sin(entry).0, speed));
            [0, 1, 2].map(|axis| off[axis].wrapping_add(on[axis]))
        };
        self.sim.objects[index].velocity = velocity.map(Fixed);
        let number = u16::try_from(sprite).unwrap_or(u16::MAX);
        let fire = self.sim.objects[index].fire;
        let burning = |world: &Self| world.sim.objects[index].flags.contains(Flags::BURNING);
        if burning(self) && !self.sim.sprites[sprite].is_burning() {
            self.light_sprite(number, fire.hits, fire.between, fire.amount);
        }
        if self.sim.sprites[sprite].is_burning() && !burning(self) {
            self.set_burning(index, self.sim.sprites[sprite].fire());
        }
        if speed > HEARD_BOUNCE {
            let [x, _, z] = self.sim.objects[index].world.translation();
            self.bounce_sound((Fixed(x), Fixed(z)), speed, index);
        }
    }
}

/// A trig table entry times a speed, halved, each product rounded through single precision
/// as the original does.
fn halved(entry: i32, speed: i32) -> i32 {
    let product = float_term_of_singles(entry, speed);
    rounded(single(product) * 0.5)
}
