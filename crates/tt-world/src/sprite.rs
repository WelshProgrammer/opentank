//! Terrain sprites: flat pictures that stand on the ground, one to a map point.

use tt_formats::Fixed;
use tt_formats::level::{Array, Position, TerrainSprite};
use tt_formats::model::FaceFlags;
use tt_formats::objects::TypeNumber;
use tt_formats::pictures::SpriteType;
use tt_map::Map;

use crate::create::{Error, Record};
use crate::drawing;
use crate::effect::EffectNumber;
use crate::object::Bounds;
use crate::world::Tables;

/// How far into a map point a sprite stands along x and along z: half way.
const MIDDLE: i32 = Fixed::ONE.0 / 2;

/// The strength a sprite is made with.
const STRENGTH: i16 = 1_024;

/// The steps a sprite that was hit is drawn see-through.
const SEE_THROUGH_STEPS: u8 = 8;

/// What [`Sprite::set_alight`] stores in a sprite it sets alight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
struct Burn {
    /// The hit it takes in [`HitSlot::Scenery`](crate::armour::HitSlot::Scenery).
    hit: u8,
    /// The hits still to come.
    hits: u8,
    /// The steps between two hits.
    wait: u8,
    /// The steps before the next hit.
    count: u8,
}

bitflags::bitflags! {
    /// The state of a terrain sprite.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct SpriteBits: u8 {
        /// The record holds a sprite.
        const IN_USE = 1 << 0;
        /// The sprite's strength has run out, and its next step frees it.
        const DESTROYED = 1 << 1;
        /// The sprite cannot be set alight. Nothing sets it, though lighting a sprite and a
        /// slab's hit on one both test it.
        const FIREPROOF = 1 << 2;
        /// The sprite burns.
        const BURNING = 1 << 3;
        /// Hits do nothing to the sprite.
        const UNHARMED = 1 << 4;
        /// The sprite was hit on this step.
        const HIT = 1 << 5;
        const _ = !0;
    }
}

/// One terrain sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Sprite {
    kind: SpriteType,
    model: TypeNumber,
    point: (u8, u8),
    position: Position,
    bits: SpriteBits,
    strength: i16,
    foot: Fixed,
    part_way: Fixed,
    see_through: u8,
    record: Option<EffectNumber>,
    burn: Burn,
}

impl Sprite {
    /// The sprite's type.
    #[must_use]
    pub fn sprite_type(&self) -> SpriteType {
        self.kind
    }

    /// The model number of the sprite's type, which is an object type that is
    /// drawn as a flat picture.
    #[must_use]
    pub fn model(&self) -> TypeNumber {
        self.model
    }

    /// The map point the sprite stands on, as x and z.
    #[must_use]
    pub fn point(&self) -> (u8, u8) {
        self.point
    }

    /// Where the middle of the sprite's picture is, in map points.
    #[must_use]
    pub fn position(&self) -> Position {
        self.position
    }

    /// The sprite's state.
    #[must_use]
    pub fn bits(&self) -> SpriteBits {
        self.bits
    }

    /// The sprite's effect record, once it has one. The record's instance is what a frame
    /// draws the sprite as.
    #[must_use]
    pub fn record(&self) -> Option<EffectNumber> {
        self.record
    }

    /// Gives the sprite its effect record.
    pub(crate) fn set_record(&mut self, record: Option<EffectNumber>) {
        self.record = record;
    }

    /// Whether the record still holds a sprite: one that was destroyed is freed by its
    /// next step.
    #[must_use]
    pub fn in_use(&self) -> bool {
        self.bits.contains(SpriteBits::IN_USE)
    }

    /// The strength left, which starts at 1,024.
    #[must_use]
    pub fn strength(&self) -> i16 {
        self.strength
    }

    /// Whether the sprite is drawn see-through, as it is for 8 steps after a hit.
    #[must_use]
    pub fn is_see_through(&self) -> bool {
        self.see_through != 0
    }

    /// The flags added to the sprite's picture: 16,393 for the 8 steps after a hit, and
    /// otherwise 0.
    #[must_use]
    pub fn added_flags(&self) -> FaceFlags {
        if self.is_see_through() {
            FaceFlags::from_bits_retain(drawing::BRIGHT_LIT)
        } else {
            FaceFlags::empty()
        }
    }

    /// Two heights of the sprite: its foot, at the height of the ground, and its middle plus
    /// two thirds of the top of its picture's box, rounded towards 0.
    pub(crate) fn heights(&self) -> (Fixed, Fixed) {
        (self.foot, self.part_way)
    }

    /// Takes `sum` off the sprite's strength, unless hits do nothing to it. Says whether the
    /// hit destroyed the sprite, which then leaves an effect.
    pub(crate) fn harm(&mut self, sum: i16) -> bool {
        if self.bits.contains(SpriteBits::UNHARMED) {
            return false;
        }
        self.bits.insert(SpriteBits::HIT);
        self.strength = self.strength.wrapping_sub(sum);
        let destroyed = self.strength <= 0;
        if destroyed {
            self.bits.insert(SpriteBits::DESTROYED);
        }
        destroyed
    }

    /// The part of the sprite's step that counts its hits: a sprite hit since the last step
    /// is see-through for 8 steps, and otherwise its count runs down.
    pub(crate) fn count_hit(&mut self) {
        if self.bits.contains(SpriteBits::HIT) {
            self.bits.remove(SpriteBits::HIT);
            self.see_through = SEE_THROUGH_STEPS;
        } else {
            self.see_through = self.see_through.saturating_sub(1);
        }
    }

    /// The last part of the sprite's step: a destroyed sprite is freed. Says whether it was.
    pub(crate) fn free_destroyed(&mut self) -> bool {
        let destroyed = self.bits.contains(SpriteBits::DESTROYED);
        if destroyed {
            self.bits = SpriteBits::empty();
            self.see_through = 0;
        }
        destroyed
    }

    /// Sets the sprite alight to take `hit` every `wait` + 1 steps, `hits` times, and says
    /// whether it took light. A [`SpriteBits::FIREPROOF`] sprite does not.
    pub(crate) fn set_alight(&mut self, hits: u8, wait: u8, hit: u8) -> bool {
        if self.bits.contains(SpriteBits::FIREPROOF) {
            return false;
        }
        self.bits.insert(SpriteBits::BURNING);
        self.burn = Burn {
            hit,
            hits,
            wait,
            count: wait,
        };
        true
    }

    /// Puts the sprite out.
    pub(crate) fn put_out(&mut self) {
        self.bits.remove(SpriteBits::BURNING);
    }

    /// Whether the sprite burns.
    pub(crate) fn is_burning(&self) -> bool {
        self.bits.contains(SpriteBits::BURNING)
    }

    /// The fire the sprite passes on to an object that bounces off it: the hits still to
    /// come, the steps between two and the hit.
    pub(crate) fn fire(&self) -> (u8, u8, u8) {
        (self.burn.hits, self.burn.wait, self.burn.hit)
    }

    /// One step of a burning sprite, which gives the hit it is to take on a step its wait is
    /// over. With more than one hit to come the wait starts again, and after the last the
    /// sprite stops burning.
    pub(crate) fn burn(&mut self) -> Option<u8> {
        if !self.bits.contains(SpriteBits::BURNING) {
            return None;
        }
        if self.burn.count != 0 {
            self.burn.count -= 1;
            return None;
        }
        if self.burn.hits > 1 {
            self.burn.hits -= 1;
            self.burn.count = self.burn.wait;
        } else {
            self.bits.remove(SpriteBits::BURNING);
        }
        Some(self.burn.hit)
    }
}

/// Whether hits do nothing to a sprite of type `number`, by the original's list of such
/// types.
fn unharmed(number: u8) -> bool {
    matches!(number, 82..=87 | 90..=95 | 99..=102 | 104..=109 | 117..=122)
}

/// Where a sprite is put on map point (`x`, `z`) whose picture has the box `bounds`:
/// the middle of the point, at the height of the ground there less the lowest y of the box.
fn place(map: &Map, x: u8, z: u8, bounds: &Bounds) -> Position {
    let middle = |point: u8| Fixed(i32::from(point) * Fixed::ONE.0 + MIDDLE);
    let (x, z) = (middle(x), middle(z));
    let [_, lowest, _] = bounds.lowest;
    let ground = map.ground_at(x, z).height;
    [x, Fixed(ground.0.wrapping_sub(lowest.0)), z]
}

/// Makes the sprites of a level's [`Array::TerrainSprites`] on `map`, in the order of the
/// records. Every type may be made.
///
/// # Errors
///
/// [`Error`] for a record whose type has no model, whose point is off the map, or whose
/// point already has a sprite.
pub(crate) fn all(map: &Map, records: &[TerrainSprite], tables: &Tables<'_>) -> Result<Vec<Sprite>, Error> {
    let mut taken = vec![false; Map::SIDE * Map::SIDE];
    records
        .iter()
        .enumerate()
        .map(|(index, sprite)| {
            let record = Record {
                array: Array::TerrainSprites,
                index,
            };
            let no_model = Error::SpriteType {
                record,
                sprite_type: sprite.sprite_type,
            };
            let sprite_type = u8::try_from(sprite.sprite_type)
                .ok()
                .and_then(SpriteType::new)
                .ok_or(no_model)?;
            let model = sprite_type.model().ok_or(no_model)?;
            let picture = tables.pictures.of_type(model).ok_or(Error::NoPicture {
                record,
                number: model,
            })?;
            let off_map = Error::SpritePoint {
                record,
                x: sprite.x,
                z: sprite.y,
            };
            let point = |value: u16, side: u8| u8::try_from(value).ok().filter(|value| *value < side);
            let (Some(x), Some(z)) = (point(sprite.x, map.width()), point(sprite.y, map.height())) else {
                return Err(off_map);
            };
            let slot = &mut taken[usize::from(x) * Map::SIDE + usize::from(z)];
            if std::mem::replace(slot, true) {
                return Err(Error::SpriteTaken { record, x, z });
            }
            let bounds = Bounds::of_picture(picture.rectangle());
            let position = place(map, x, z, &bounds);
            let ([_, lowest, _], [_, highest, _]) = (bounds.lowest, bounds.highest);
            let above = |by: i32| Fixed(position[1].0.wrapping_add(by));
            let mut bits = SpriteBits::IN_USE;
            bits.set(SpriteBits::UNHARMED, unharmed(sprite_type.get()));
            Ok(Sprite {
                kind: sprite_type,
                model,
                point: (x, z),
                position,
                bits,
                strength: STRENGTH,
                foot: above(lowest.0),
                part_way: above(highest.0 * 2 / 3),
                see_through: 0,
                record: None,
                burn: Burn::default(),
            })
        })
        .collect()
}
