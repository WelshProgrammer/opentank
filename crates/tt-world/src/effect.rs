//! The short-lived things of the world: fire, smoke, explosions, splashes and drops of liquid,
//! scorch marks, flying pieces and the record behind each terrain sprite. Each effect owns one
//! model instance, placed by its own matrix.

use tt_formats::liquid::Liquid;
use tt_formats::model::ModelTable;
use tt_formats::objects::TypeNumber;
use tt_maths::{Matrix, rounded};

use crate::animation::{Animation, AnimationNumber};
use crate::chrome::Retexture;
use crate::object::{ObjectNumber, TeamColour};

mod animation;
mod blast;
pub mod model;
pub mod picture;
pub use animation::{Frames, Picture, PictureAnimation};
pub use blast::{Explosion, Smoke};
#[cfg(test)]
mod tests;

/// How many effects there can be at once.
pub const RECORDS: usize = 912;

/// The model of the heat haze.
const HAZE_MODEL: u16 = 622;
/// The model of a fire.
const FIRE_MODEL: u16 = 636;
/// The first of the 11 models of an explosion.
const EXPLOSION_MODELS: u16 = 623;
/// The models of the two smokes.
const SMOKE_MODELS: [u16; 2] = [634, 635];
/// The first of the 7 models of a splash, and of a drop.
const SPLASH_MODELS: u16 = 639;
const DROP_MODELS: u16 = 646;
/// The models of the pointer's marker, one for each pair of its kinds from 0 to 7.
const MARKER_MODELS: [u16; 4] = [663, 664, 673, 665];
/// The model of a spark, and of a fading model.
const SPARK_MODEL: u16 = 679;
const FADING_MODEL: u16 = 725;
/// How many liquids have a splash and a drop.
const LIQUIDS: u8 = 7;

/// The liquid number a splash or a drop keeps: the liquid's, or 7 for none.
#[must_use]
pub fn liquid_number(liquid: Option<Liquid>) -> u8 {
    liquid.map_or(LIQUIDS, Liquid::raw)
}

/// The ambient level of the map view, which the fading of a model is held against.
const VIEW_AMBIENT: i16 = 16;
/// The highest ambient level a model fades to.
const BRIGHTEST: i16 = 31;

/// What gravity takes off the y velocity each step.
const GRAVITY: i32 = 8_192;
/// What drag leaves of a velocity each step.
const DRAG: f64 = 0.975_006_103_515_625;

bitflags::bitflags! {
    /// An effect's flags.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct EffectFlags: u16 {
        /// Set on the pieces that hits and shots throw as they end. Nothing reads it.
        const UNUSED_0 = 1 << 0;
        /// Below the ground the effect is put on it and lands.
        const GROUND_TEST = 1 << 1;
        /// Gravity leaves the effect alone.
        const NO_GRAVITY = 1 << 2;
        /// Set on a shot's leftover model and a wreck's flying pieces. Nothing reads it.
        const UNUSED_3 = 1 << 3;
        /// Drag leaves the effect alone.
        const NO_DRAG = 1 << 4;
        /// A landing ends the effect, where it would otherwise bounce.
        const ENDS_ON_LANDING = 1 << 5;
        /// The step does not move the effect.
        const NOT_MOVED = 1 << 7;
        /// The effect is queued to be freed.
        const QUEUED = 1 << 8;
        /// The effect lives on when it leaves the view.
        const KEPT_OUT_OF_VIEW = 1 << 9;
        const _ = !0;
    }
}

/// What a [`Sort::Model`] effect grows by each step: a matrix and a scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Growth {
    pub matrix: Matrix,
    pub rate: i32,
}

/// The data of a [`Sort::Model`] effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Model {
    /// The steps of life left, or [`Model::LASTS`].
    pub life: u16,
    /// The object whose world matrix the model takes.
    pub follows: Option<ObjectNumber>,
    /// What the ambient level gains each step once the life is over.
    pub fade: i8,
    /// How the model grows each step, if it does.
    pub growth: Option<Growth>,
    /// The two values that scale the instance's shadow: the size a growing model is given,
    /// scaled with it each step, and otherwise [`Model::BOX_SIZE`].
    pub size: [i32; 2],
}

impl Model {
    /// A model that lasts for ever.
    pub const LASTS: u16 = 65_535;

    /// The size every model but a magnet's is made with. It stands for the size of the
    /// model's box, and on an effect for a scale of 1.
    pub const BOX_SIZE: i32 = -131_072;
}

tt_formats::raw_enum! {
    /// The number of an effect's sort. Nothing makes sorts 2, 4, 8 and 9, which [`Sort`]
    /// leaves out, so they are named by number.
    pub enum SortNumber(u8) as "effect sort" {
        /// The heat haze over a fire (sort 0).
        Haze = 0,
        /// A fire (sort 1).
        Fire = 1,
        /// Sort 2, whose maker nothing calls.
        Sort2 = 2,
        /// An explosion (sort 3).
        Explosion = 3,
        /// Sort 4, which has no maker.
        Sort4 = 4,
        /// Smoke (sort 5).
        Smoke = 5,
        /// The splash of a liquid (sort 6).
        Splash = 6,
        /// A drop of a liquid (sort 7).
        Drop = 7,
        /// Sort 8, which has no maker.
        Sort8 = 8,
        /// Sort 9, which has no maker.
        Sort9 = 9,
        /// A model (sort 10).
        Model = 10,
        /// The pointer's marker (sort 11).
        Marker = 11,
        /// A spark (sort 12).
        Spark = 12,
        /// The record behind a terrain sprite (sort 13).
        Sprite = 13,
        /// A model that fades (sort 14).
        Fading = 14,
    }
}

/// An effect's sort, with the data that sort keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Sort {
    /// The heat haze over a fire.
    Haze,
    /// A fire on an object or a terrain sprite, by number.
    Fire { object: u16, sprite: u16 },
    /// An explosion.
    Explosion(u8),
    /// Smoke.
    Smoke(u8),
    /// The splash of a liquid.
    Splash(u8),
    /// A drop of a liquid.
    Drop(u8),
    /// A model.
    Model(Model),
    /// The pointer's marker, with its kind and the angles about x, y and z of its turn
    /// (turn order 5).
    Marker { kind: u8, angles: [i16; 3] },
    /// A spark.
    Spark(u8),
    /// The record behind a terrain sprite.
    Sprite,
    /// A model that fades, with its change of ambient level and its life.
    Fading { change: i8, life: u8 },
}

impl Sort {
    /// The sort's number.
    #[must_use]
    pub fn number(self) -> SortNumber {
        match self {
            Self::Haze => SortNumber::Haze,
            Self::Fire { .. } => SortNumber::Fire,
            Self::Explosion(_) => SortNumber::Explosion,
            Self::Smoke(_) => SortNumber::Smoke,
            Self::Splash(_) => SortNumber::Splash,
            Self::Drop(_) => SortNumber::Drop,
            Self::Model(_) => SortNumber::Model,
            Self::Marker { .. } => SortNumber::Marker,
            Self::Spark(_) => SortNumber::Spark,
            Self::Sprite => SortNumber::Sprite,
            Self::Fading { .. } => SortNumber::Fading,
        }
    }
}

/// The model the maker of `sort` gives an effect, with `a` the maker's number. A model or
/// sprite effect takes the model it is made with, so has none here. Sorts 2, 4, 8 and 9 have
/// no maker, give `None` and are reported.
#[must_use]
pub fn model_of(sort: SortNumber, a: u16) -> Option<u16> {
    let stepped = |first: u16, count: u16| (a < count).then(|| first + a);
    match sort {
        SortNumber::Haze => Some(HAZE_MODEL),
        SortNumber::Fire => Some(FIRE_MODEL),
        SortNumber::Explosion => stepped(EXPLOSION_MODELS, 11),
        SortNumber::Smoke => Some(SMOKE_MODELS.get(usize::from(a)).copied().unwrap_or(a)),
        SortNumber::Splash => stepped(SPLASH_MODELS, u16::from(LIQUIDS)),
        SortNumber::Drop => stepped(DROP_MODELS, u16::from(LIQUIDS)),
        SortNumber::Marker => Some(MARKER_MODELS.get(usize::from(a / 2)).copied().unwrap_or(a)),
        SortNumber::Spark => Some(SPARK_MODEL),
        SortNumber::Fading => Some(FADING_MODEL),
        SortNumber::Sort2 | SortNumber::Sort4 | SortNumber::Sort8 | SortNumber::Sort9 => {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "effect sort",
                sort.raw(),
                key = a,
                maker_number = a
            );
            None
        }
        SortNumber::Model | SortNumber::Sprite => None,
    }
}

/// What an effect runs each step, on landing or as it is freed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Routine {
    /// A drop's landing: a splash of its liquid where it lands.
    DropLands,
    /// An explosion numbered 6 near the effect.
    Trail,
    /// An explosion numbered 2 near the effect, drawn with added flags 32,777.
    Burn,
    /// The y velocity gains 6,554, and then what [`Routine::Burn`] does.
    BurnAndFloat,
    /// The y velocity gains 5,734, and then what [`Routine::Trail`] does.
    TrailAndFloat,
    /// An explosion numbered 1 with the given sample of bank 4, and a scorch mark.
    BlowUp(u8),
    /// An explosion numbered 1 with sample 31.
    Burst,
    /// The landing of a piece of the
    /// [`Projectile::BlastCannon`](tt_formats::objects::Projectile::BlastCannon) shot: an
    /// explosion numbered 1 with the piece's matrix, and a scorch mark under it.
    FlameLands,
    /// Each step of the wide scorch mark of the
    /// [`Projectile::TurretMainShot`](tt_formats::objects::Projectile::TurretMainShot): a
    /// spark that rises from near the mark.
    Flames,
    /// The end of an object going into a part-o-matic: sample 28 of bank 4 where the effect
    /// is.
    GoesIn,
    /// The end of a resource block thrown to a part-o-matic: sample 28 of bank 4 where the
    /// effect is.
    Thrown,
}

/// One effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Effect {
    /// How far the effect moves each step.
    pub velocity: [i32; 3],
    /// The model animation, when one runs.
    pub animation: Animation,
    /// Where the effect's instance is drawn.
    pub matrix: Matrix,
    /// The picture animation, when one runs.
    pub picture: Option<Picture>,
    /// Whether the instance shows its picture animation's frames.
    pub frames: Frames,
    /// When the effect was made, from a count that every object and effect takes the next
    /// value of.
    pub made: u64,
    /// The re-texturing of the effect's instance.
    pub retexture: Retexture,
    /// The effect's sort and its data.
    pub sort: Sort,
    /// The effect's flags.
    pub flags: EffectFlags,
    /// The model of the effect's instance.
    pub model: u16,
    /// The flags added to the instance's polygons.
    pub drawing: u16,
    /// The instance's ambient level.
    pub ambient: i8,
    /// The number of the [`ShadeTable`](crate::shade::ShadeTable) of the effect's instance.
    pub shade_row: u8,
    /// The instance casts no shadow.
    pub no_shadow: bool,
    /// The instance is not drawn.
    pub hidden: bool,
    /// The colour the instance's leading faces of colour 102 are drawn in.
    pub colour: Option<TeamColour>,
    /// What the effect runs each step, on landing and as it is freed.
    pub each_step: Option<Routine>,
    pub on_landing: Option<Routine>,
    pub when_freed: Option<Routine>,
}

impl Effect {
    /// A new effect of `sort` showing `model`.
    #[must_use]
    pub fn new(sort: Sort, model: u16) -> Self {
        Self {
            velocity: [0; 3],
            animation: Animation::default(),
            matrix: Matrix::IDENTITY,
            picture: None,
            frames: Frames::Hidden,
            made: 0,
            retexture: Retexture::default(),
            sort,
            flags: EffectFlags::empty(),
            model,
            drawing: 0,
            ambient: 0,
            shade_row: 0,
            no_shadow: false,
            hidden: false,
            colour: None,
            each_step: None,
            on_landing: None,
            when_freed: None,
        }
    }

    /// Starts model animation `number` on the effect, which takes the model of its first
    /// frame.
    pub fn animate(&mut self, number: AnimationNumber) {
        if let Some(model) = self.animation.start(number) {
            self.model = model;
        }
    }

    /// Shows the instance's frames and starts picture animation `number`.
    pub fn show_picture(&mut self, number: u8) {
        self.frames = Frames::Shown;
        self.picture = Picture::start(number);
    }

    /// The frame the effect draws, among the frames of the picture sheets: `None` while its
    /// frames are hidden or no picture animation runs.
    #[must_use]
    pub fn frame(&self) -> Option<u16> {
        self.frames.of(self.picture)
    }

    /// How many faces the effect's model has, which a chrome animation takes its share of.
    #[must_use]
    pub fn faces(&self, models: &ModelTable) -> usize {
        let model = TypeNumber::new(self.model).and_then(|number| models.model(number));
        model.map_or(0, |model| model.faces().len())
    }

    /// The effect's position.
    #[must_use]
    pub fn position(&self) -> [i32; 3] {
        self.matrix.translation()
    }

    /// Puts the effect at `position`.
    pub fn place(&mut self, position: [i32; 3]) {
        self.matrix = self.matrix.with_translation(position);
    }

    /// The drag and gravity of a step and the move by the velocity.
    pub fn fly(&mut self) {
        if !self.flags.contains(EffectFlags::NO_DRAG) {
            self.velocity = self.velocity.map(|part| rounded(f64::from(part) * DRAG));
        }
        if !self.flags.contains(EffectFlags::NO_GRAVITY) {
            self.velocity[1] = self.velocity[1].wrapping_sub(GRAVITY);
        }
        let mut position = self.position();
        for (place, speed) in position.iter_mut().zip(self.velocity) {
            *place = place.wrapping_add(speed);
        }
        self.place(position);
    }

    /// Puts a [`EffectFlags::GROUND_TEST`] effect that is below `height` on the ground, and
    /// says whether it landed. The caller then runs the landing routine and calls
    /// [`Effect::bounce`] unless the effect [`EffectFlags::ENDS_ON_LANDING`].
    pub fn land(&mut self, height: i32) -> bool {
        let [x, y, z] = self.position();
        let lands = self.flags.contains(EffectFlags::GROUND_TEST) && y < height;
        if lands {
            self.place([x, height, z]);
        }
        lands
    }

    /// Turns the y velocity round, a bounce that keeps all its speed.
    pub fn bounce(&mut self) {
        self.velocity[1] = self.velocity[1].wrapping_neg();
    }

    /// Adds `change` to the ambient level when the map view's level plus the sum stays
    /// within 0 to 31, and says whether it did.
    pub fn fade_by(&mut self, change: i8) -> bool {
        let level = i16::from(self.ambient) + i16::from(change);
        let fits = (0..=BRIGHTEST).contains(&(level + VIEW_AMBIENT));
        if fits {
            self.ambient = i8::try_from(level).unwrap_or(self.ambient);
        }
        fits
    }
}

/// The number of one of the 912 effect records. It saves and hashes as the bare number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct EffectNumber(u16);

impl EffectNumber {
    /// The record numbered `number`.
    #[must_use]
    pub const fn new(number: u16) -> Self {
        Self(number)
    }

    /// The number as the original's records carry it.
    #[must_use]
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// The number as an index.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// The 912 records with their two lists and the queue of records to free.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Effects {
    slots: Vec<Option<Effect>>,
    /// The free list, with its head last.
    free: Vec<EffectNumber>,
    /// The list in use, with its head, the newest record, last.
    in_use: Vec<EffectNumber>,
    /// The queue, with the record queued last at its end.
    queue: Vec<EffectNumber>,
}

impl Default for Effects {
    fn default() -> Self {
        Self::new()
    }
}

impl Effects {
    /// Every record free, the lowest numbered to be taken first.
    #[must_use]
    pub fn new() -> Self {
        let numbers = 0..u16::try_from(RECORDS).unwrap_or(u16::MAX);
        Self {
            slots: vec![None; RECORDS],
            free: numbers.rev().map(EffectNumber).collect(),
            in_use: Vec::new(),
            queue: Vec::new(),
        }
    }

    /// Takes a free record for `effect` and gives its number: the one freed last, or else the
    /// lowest never used. `None` when every record is in use.
    pub fn take(&mut self, effect: Effect) -> Option<EffectNumber> {
        let number = self.free.pop()?;
        self.slots[number.index()] = Some(effect);
        self.in_use.push(number);
        Some(number)
    }

    /// The record numbered `number`, when it is in use.
    #[must_use]
    pub fn get(&self, number: EffectNumber) -> Option<&Effect> {
        self.slots.get(number.index())?.as_ref()
    }

    /// The same, to change.
    pub fn get_mut(&mut self, number: EffectNumber) -> Option<&mut Effect> {
        self.slots.get_mut(number.index())?.as_mut()
    }

    /// The numbers of the records in use, from the newest to the oldest, as a step walks
    /// them.
    #[must_use]
    pub fn newest_first(&self) -> Vec<EffectNumber> {
        self.in_use.iter().rev().copied().collect()
    }

    /// The records in use with their numbers, from the newest to the oldest.
    pub fn iter(&self) -> impl Iterator<Item = (EffectNumber, &Effect)> {
        let numbered = |number: &EffectNumber| self.get(*number).map(|effect| (*number, effect));
        self.in_use.iter().rev().filter_map(numbered)
    }

    /// How many records are in use.
    #[must_use]
    pub fn len(&self) -> usize {
        self.in_use.len()
    }

    /// Whether no record is in use.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.in_use.is_empty()
    }

    /// Queues the record numbered `number` to be freed, once.
    pub fn queue(&mut self, number: EffectNumber) {
        if let Some(effect) = self.get_mut(number)
            && !effect.flags.contains(EffectFlags::QUEUED)
        {
            effect.flags.insert(EffectFlags::QUEUED);
            self.queue.push(number);
        }
    }

    /// Takes the record queued last off the queue.
    pub fn pop_queued(&mut self) -> Option<EffectNumber> {
        self.queue.pop()
    }

    /// Frees the record numbered `number` at once, making it the next record taken.
    pub fn free(&mut self, number: EffectNumber) {
        let Some(slot) = self.slots.get_mut(number.index()) else {
            return;
        };
        if slot.take().is_some() {
            self.in_use.retain(|used| *used != number);
            self.free.push(number);
        }
    }
}
