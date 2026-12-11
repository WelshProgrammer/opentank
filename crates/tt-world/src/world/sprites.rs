//! The step of the terrain sprites: the routines three types have, the count of a hit, the
//! burning and the freeing of a destroyed sprite.

use tt_formats::Fixed;
use tt_maths::{float_term, float_term_of_singles};

use super::World;
use super::blast::SPRITE_ARMOUR;
use crate::armour::HitSlot;
use crate::drawing::GLOW_LIT;
use crate::effect::{Effect, EffectNumber, Explosion, picture};
use crate::shade::ShadeTable;
use crate::sound::Sample;

/// The types whose step does something of its own, named for what they do; what each looks
/// like is not known.
mod types {
    /// Type 78: plays [`BURST`](crate::effect::picture::BURST) now and then and throws an
    /// effect off at its last frame.
    pub(super) const BURSTS: u8 = 78;
    /// Type 88: plays [`STIR`](crate::effect::picture::STIR) while a crane's flyer is over it.
    pub(super) const STIRS: u8 = 88;
    /// Type 112: plays [`TURN`](crate::effect::picture::TURN) for good.
    pub(super) const TURNS: u8 = 112;
}

/// A sprite that bursts starts its animation on a step whose random number, modulo 1,000,
/// is above 965: about 3 steps in 100.
const BURST_ROLL: (u16, u16) = (1_000, 965);

/// The last frame of [`picture::BURST`], at which a sprite that bursts throws its effect off.
const LAST_BURST_FRAME: u16 = 376;

/// What a sprite that bursts throws off: explosion 5, which starts half a map point above
/// the sprite and rises half a map point a step.
const THROWN: Explosion = Explosion(5);
const THROWN_RISE: i32 = 32_768;

/// The shade tables of the effect thrown off, by a random number modulo 3.
const THROWN_ROWS: [ShadeTable; 3] = [ShadeTable::Green, ShadeTable::Red, ShadeTable::Yellow];

/// What a flyer's reach gains in the test of a sprite that stirs.
const FLYER_MARGIN: i32 = 32_768;

/// A difference squared in map units ([`float_term`]). With `stored`, the difference is
/// rounded to single precision first ([`float_term_of_singles`]), as the original's test
/// of a flyer over a map point does for two of its three values.
pub(super) fn squared(difference: i32, stored: bool) -> i32 {
    if stored {
        float_term_of_singles(difference, difference)
    } else {
        float_term(difference, difference)
    }
}

/// The number the table of sprites by map point holds for a point with no sprite.
const NO_SPRITE: u16 = 65_535;

impl World {
    /// The sprite in use on map point (`x`, `z`), as its place in the level's records, or
    /// 65,535 for a point with none.
    pub(super) fn sprite_number_at(&self, (x, z): (u8, u8)) -> u16 {
        self.sim
            .sprites
            .iter()
            .position(|sprite| sprite.in_use() && sprite.point() == (x, z))
            .and_then(|number| u16::try_from(number).ok())
            .unwrap_or(NO_SPRITE)
    }

    /// Steps every terrain sprite. For each, in this order: the routine of its type, the
    /// clearing of [`SpriteBits::HIT`](crate::sprite::SpriteBits::HIT), the burning, and
    /// the freeing of a destroyed sprite. A freed sprite leaves its square and map point,
    /// and its effect is queued to be freed whatever it is doing, so it goes back to the
    /// pool in the next step's pass of the effects.
    pub(super) fn step_sprites(&mut self) {
        for index in 0..self.sim.sprites.len() {
            self.step_sprite_type(index);
            self.sim.sprites[index].count_hit();
            self.burn_sprite(index);
            if self.sim.sprites[index].free_destroyed() {
                self.sim
                    .driving
                    .squares
                    .clear_sprite(self.sim.sprites[index].point());
                if let Some(record) = self.sim.sprites[index].record() {
                    self.sim.effects.queue(record);
                }
            }
        }
    }

    /// The routine of the type of the sprite at `index`, which works on the sprite's
    /// effect and does nothing without one. "Idle" is no picture animation running.
    ///
    /// - A sprite that bursts, idle, starts bursting at random ([`BURST_ROLL`]). While it
    ///   bursts no number is drawn, and at the last frame it throws an effect off.
    /// - A sprite that stirs, idle, starts stirring while a crane's flyer is over it.
    /// - A sprite that turns, idle, starts turning, which repeats.
    fn step_sprite_type(&mut self, index: usize) {
        let sprite = self.sim.sprites[index];
        let Some(record) = sprite.record().filter(|_| sprite.in_use()) else {
            return;
        };
        let Some(running) = self.sim.effects.get(record).map(|effect| effect.picture) else {
            return;
        };
        let start = match (sprite.sprite_type().get(), running) {
            (types::BURSTS, None) => {
                let (modulus, above) = BURST_ROLL;
                (self.sim.random.draw() % modulus > above).then_some(picture::BURST)
            }
            (types::BURSTS, Some(picture)) => {
                if picture.shown() == Some(LAST_BURST_FRAME) {
                    self.burst(record);
                }
                None
            }
            (types::STIRS, None) => self.flyer_over(sprite.point()).then_some(picture::STIR),
            (types::TURNS, None) => Some(picture::TURN),
            _ => None,
        };
        if let Some(number) = start {
            self.change_effect(record, |effect| effect.show_picture(number));
        }
    }

    /// What a sprite that bursts throws off at the last frame of its animation:
    /// [`THROWN`] in a random colour, drawn [`GLOW_LIT`], with [`Sample::SPRITE_BURST`].
    /// When no effect can be made nothing is played or drawn.
    fn burst(&mut self, record: EffectNumber) {
        let Some([x, y, z]) = self.sim.effects.get(record).map(Effect::position) else {
            return;
        };
        let Some(thrown) = self.make_explosion(THROWN) else {
            return;
        };
        self.sound_at(Sample::SPRITE_BURST, (Fixed(x), Fixed(z)), None);
        let row = THROWN_ROWS[usize::from(self.sim.random.draw()) % THROWN_ROWS.len()];
        self.change_effect(thrown, |effect| {
            effect.drawing = GLOW_LIT;
            effect.shade_row = row.number();
        });
        self.send_effect(thrown, [x, y.wrapping_add(THROWN_RISE), z], [0, THROWN_RISE, 0]);
    }

    /// Whether the flyer of any crane is over the map point `point`: within the reach it
    /// was made with, plus half a map point, across the ground. The squares are rounded as
    /// the original's are ([`squared`]), dz and the reach through single precision and dx
    /// not.
    fn flyer_over(&self, (x, z): (u8, u8)) -> bool {
        let corner = |point: u8| i32::from(point) * Fixed::ONE.0;
        self.sim.cranes.iter().any(|crane| {
            let Some(flyer) = self
                .sim
                .objects
                .get(crane.flyer.index())
                .filter(|flyer| !flyer.gone)
            else {
                return false;
            };
            let [fx, _, fz] = flyer.world.translation();
            let reach = flyer.made_reach().0.wrapping_add(FLYER_MARGIN);
            let (across, along) = (fx.wrapping_sub(corner(x)), fz.wrapping_sub(corner(z)));
            squared(across, false).wrapping_add(squared(along, true)) < squared(reach, true)
        })
    }

    /// The burning of the sprite at `index`: when its wait is over it takes its fire's hit
    /// as scenery damage through the sprites' armour, which can destroy it.
    fn burn_sprite(&mut self, index: usize) {
        let Some(hit) = self.sim.sprites[index].burn() else {
            return;
        };
        let sum = SPRITE_ARMOUR.taken(HitSlot::Scenery.index(), i16::from(hit));
        if sum != 0 && self.sim.sprites[index].harm(sum) {
            self.leave_sprite(index);
        }
    }

    /// Sets the terrain sprite numbered `sprite` alight: it burns with a fire beside it and
    /// takes a scenery hit of `hit` every `wait` + 1 steps, `hits` times, or once when
    /// `hits` is 0. Says whether the sprite took light, which a
    /// [`SpriteBits::FIREPROOF`](crate::sprite::SpriteBits::FIREPROOF) sprite does not.
    pub(crate) fn light_sprite(&mut self, sprite: u16, hits: u8, wait: u8, hit: u8) -> bool {
        let Some(lit) = self.sim.sprites.get_mut(usize::from(sprite)) else {
            return false;
        };
        if !lit.set_alight(hits, wait, hit) {
            return false;
        }
        let Some(record) = lit.record() else {
            return true;
        };
        let position = self.sim.effects.get(record).map(Effect::position);
        if let (Some(position), Some(fire)) = (position, self.make_fire(0, sprite)) {
            self.send_effect(fire, position, [0; 3]);
        }
        true
    }
}
