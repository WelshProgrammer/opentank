//! The effects of the world: their makers, the step of each sort and the routines some
//! are given, and the picture animations every instance steps.

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::objects::TypeNumber;
use tt_formats::trig::TrigTable;
use tt_maths::{Matrix, Turn, TurnOrder, float_term, rounded};

use super::{Tables, World};
use crate::animation::AnimationNumber;
use crate::create::bounds_of;
use crate::drawing;
use crate::effect::{
    Effect, EffectFlags, EffectNumber, Explosion, Growth, Model, Picture, Routine, Smoke, Sort,
    liquid_number, model, model_of, picture,
};
use crate::object::{Bounds, Flags, ObjectNumber};
use crate::shade::ShadeTable;
use crate::sound::Sample;
use crate::sprite::{Sprite, SpriteBits};

/// The angle of a rise of `rise` over `run`, 4,096 to the turn, from the arctangent table
/// of slopes 0 to 1, negated for a negative slope. A run of 0 gives 0.
///
/// A slope steeper than 1 makes the original read on past that table into the arcsines
/// and then the arctangents of 1 to 10, and this does the same. Past those three tables,
/// and for a slope past about 258, where the original reads memory outside them, the last
/// entry is read.
pub(super) fn scorch_angle(trig: &TrigTable, rise: i32, run: i32) -> i16 {
    if run == 0 {
        return 0;
    }
    let slope = tt_map::slope(Fixed(rise), Fixed(run));
    let product = rounded(f64::from(slope.unsigned_abs()) * 127.0).cast_unsigned();
    let entry = usize::try_from(product >> Fixed::FRACTION_BITS).unwrap_or(usize::MAX);
    let tables = [trig.low_arctangents(), trig.arcsines(), trig.high_arctangents()];
    let entry = entry.min(tables.len() * TrigTable::INVERSE_ENTRIES - 1);
    let angle = tables[entry / TrigTable::INVERSE_ENTRIES][entry % TrigTable::INVERSE_ENTRIES].cast_signed();
    if slope < 0 { angle.wrapping_neg() } else { angle }
}

/// The y velocity of a heat haze, which rises by it each step, and how far along x and z a
/// fire stands from a burning terrain sprite.
pub(super) const HAZE_RISE: i32 = 6_553;

/// What is left of a smoke's y velocity each step.
const SMOKE_SLOWS: f64 = 0.899_993_896_484_375;

/// The y velocity a smoke is sent up with, and what its step adds back once its rise has
/// slowed to that or less.
pub(super) const SMOKE_RISE: i32 = 6_553;

/// What the y velocity of a piece gains before it burns or trails: most of what gravity
/// takes off it.
const BURNING_FLOAT: i32 = 6_554;
const TRAILING_FLOAT: i32 = 5_734;

/// The explosion a piece ends in, and the least and the spread of its scorch mark's life.
const LAST_EXPLOSION: Explosion = Explosion(1);
const SCORCH_LIFE: (u16, u16) = (60, 60);

/// What the life of the scorch mark under a landed piece of the Blast Cannon's shot is
/// drawn below, and the mark's size.
const FLAME_SCORCH: (u16, i32) = (20, 32_768);

/// The 15 bits of a random number that place a flame of the scorch mark of the turret's
/// main shot.
const FLAME_SPREAD: u16 = 32_767;

impl World {
    /// The effects of the world.
    #[must_use]
    pub fn effects(&self) -> &crate::effect::Effects {
        &self.sim.effects
    }

    /// Takes a record of `sort` with the model the sort gives for `a`, the `flags` and
    /// picture animation `picture`, at no position. `None` when the sort has no model for
    /// `a` or no record is free. The original's limit of 1,424 instances never refuses
    /// first, since 512 objects and 912 records are all it can hold.
    pub(super) fn make_effect(
        &mut self,
        sort: Sort,
        a: u16,
        flags: EffectFlags,
        picture: Option<u8>,
    ) -> Option<EffectNumber> {
        let model = model_of(sort.number(), a)?;
        let mut effect = Effect {
            flags,
            ..Effect::new(sort, model)
        };
        if let Some(picture) = picture {
            effect.show_picture(picture);
        }
        self.take_effect(effect)
    }

    /// Puts the effect numbered `number` at `position` with `velocity`.
    pub(super) fn send_effect(&mut self, number: EffectNumber, position: [i32; 3], velocity: [i32; 3]) {
        if let Some(effect) = self.sim.effects.get_mut(number) {
            effect.place(position);
            effect.velocity = velocity;
        }
    }

    /// Changes the effect numbered `number`.
    pub(super) fn change_effect(&mut self, number: EffectNumber, change: impl FnOnce(&mut Effect)) {
        if let Some(effect) = self.sim.effects.get_mut(number) {
            change(effect);
        }
    }

    /// Takes the record behind each terrain sprite, in the order of the sprites: it holds
    /// the sprite's picture where the sprite stands, and is neither moved nor freed for
    /// leaving the view.
    pub(super) fn take_sprite_records(&mut self) {
        let flags = EffectFlags::NO_GRAVITY | EffectFlags::NOT_MOVED | EffectFlags::KEPT_OUT_OF_VIEW;
        let mut records = Vec::with_capacity(self.sim.sprites.len());
        for index in 0..self.sim.sprites.len() {
            let sprite = self.sim.sprites[index];
            let mut effect = Effect {
                flags,
                ..Effect::new(Sort::Sprite, sprite.model().get())
            };
            effect.place(sprite.position().map(|part| part.0));
            records.push(self.take_effect(effect));
        }
        for (sprite, record) in self.sim.sprites.iter_mut().zip(records) {
            sprite.set_record(record);
        }
    }

    /// Where an effect at the muzzle of the weapon at `w` goes and what it moves by: the
    /// front of the weapon's box along the way it points, and that way as a unit vector.
    pub(super) fn muzzle_of(&self, w: usize) -> ([i32; 3], [i32; 3]) {
        let weapon = &self.sim.objects[w];
        let front = weapon.model_bounds.highest[2].0;
        let rows = weapon.world.rows();
        let forward = rows.map(|row| row[2]);
        let at = rows.map(|row| row[3].wrapping_add(float_term(row[2], front)));
        (at, forward)
    }

    /// [`Smoke::Slow`] at the muzzle of the weapon at `w`, moving the way the weapon points.
    pub(super) fn muzzle_smoke(&mut self, w: usize) {
        if let Some(smoke) = self.make_smoke(Smoke::Slow) {
            let (at, forward) = self.muzzle_of(w);
            self.send_effect(smoke, at, forward);
        }
    }

    /// What a destroyed terrain sprite leaves: a copy of the picture of
    /// sprite `sprite` where it stood, which fades over 5 steps.
    pub(super) fn leave_sprite(&mut self, sprite: usize) {
        let Some(record) = self
            .sim
            .sprites
            .get(sprite)
            .and_then(Sprite::record)
            .and_then(|number| self.sim.effects.get(number))
        else {
            return;
        };
        let (model, matrix) = (record.model, record.matrix);
        if let Some(left) = self.make_model(model, 5, None) {
            self.change_effect(left, |effect| {
                effect.matrix = matrix;
                effect.drawing = drawing::BRIGHT_LIT;
                if let Sort::Model(model) = &mut effect.sort {
                    model.fade = 1;
                }
            });
        }
    }

    /// The heat haze over a fire.
    pub(super) fn make_haze(&mut self) -> Option<EffectNumber> {
        self.make_effect(Sort::Haze, 0, EffectFlags::NO_GRAVITY, Some(picture::HEAT_HAZE))
    }

    /// A fire on the object numbered `object` or on terrain sprite `sprite`.
    pub(super) fn make_fire(&mut self, object: u16, sprite: u16) -> Option<EffectNumber> {
        let flags = EffectFlags::NO_GRAVITY | EffectFlags::KEPT_OUT_OF_VIEW;
        self.make_effect(Sort::Fire { object, sprite }, 0, flags, Some(picture::FIRE))
    }

    /// Explosion `explosion`.
    pub(super) fn make_explosion(&mut self, explosion: Explosion) -> Option<EffectNumber> {
        let Explosion(n) = explosion;
        let picture = picture::explosion(n);
        self.make_effect(Sort::Explosion(n), u16::from(n), EffectFlags::NO_GRAVITY, picture)
    }

    /// A model that fades by `change` a step for `life` steps.
    pub(super) fn make_fading(&mut self, change: i8, life: u8) -> Option<EffectNumber> {
        let flags = EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG;
        let made = self.make_effect(Sort::Fading { change, life }, 0, flags, None)?;
        self.change_effect(made, |effect| effect.drawing = drawing::GLOW_LIT);
        Some(made)
    }

    /// Smoke `smoke`.
    pub(super) fn make_smoke(&mut self, smoke: Smoke) -> Option<EffectNumber> {
        let n = smoke.number();
        self.make_effect(
            Sort::Smoke(n),
            u16::from(n),
            EffectFlags::NO_GRAVITY,
            Some(smoke.picture()),
        )
    }

    /// The splash of `liquid`, or of no liquid.
    pub(super) fn make_splash(&mut self, liquid: Option<Liquid>) -> Option<EffectNumber> {
        self.make_splash_numbered(liquid_number(liquid))
    }

    /// The splash of liquid number `liquid`, which a drop keeps ([`liquid_number`]).
    fn make_splash_numbered(&mut self, liquid: u8) -> Option<EffectNumber> {
        let picture = picture::splash(liquid);
        self.make_effect(
            Sort::Splash(liquid),
            u16::from(liquid),
            EffectFlags::NO_GRAVITY,
            picture,
        )
    }

    /// A drop of `liquid`, or of no liquid, which falls and ends in a splash.
    pub(super) fn make_drop_effect(&mut self, liquid: Option<Liquid>) -> Option<EffectNumber> {
        let liquid = liquid_number(liquid);
        let flags = EffectFlags::GROUND_TEST | EffectFlags::ENDS_ON_LANDING;
        let picture = picture::drop(liquid);
        let made = self.make_effect(Sort::Drop(liquid), u16::from(liquid), flags, picture)?;
        self.change_effect(made, |effect| effect.on_landing = Some(Routine::DropLands));
        Some(made)
    }

    /// Model `model` for `life` steps, following the object `follows` when there is one.
    pub(super) fn make_model(
        &mut self,
        model: u16,
        life: u16,
        follows: Option<ObjectNumber>,
    ) -> Option<EffectNumber> {
        TypeNumber::new(model)?;
        let sort = Sort::Model(Model {
            life,
            follows,
            fade: 0,
            growth: None,
            size: [Model::BOX_SIZE; 2],
        });
        let effect = Effect {
            flags: EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG,
            ..Effect::new(sort, model)
        };
        self.take_effect(effect)
    }

    /// Model `model` at `size`, growing by `rate` a step, for `life` steps and then
    /// fading by `fade` a step.
    pub(super) fn make_growing(
        &mut self,
        model: u16,
        size: i32,
        rate: i32,
        life: u16,
        fade: i8,
    ) -> Option<EffectNumber> {
        let made = self.make_model(model, life, None)?;
        let scaled = |by: i32| Matrix::new([[by, 0, 0, 0], [0, by, 0, 0], [0, 0, by, 0]]);
        self.change_effect(made, |effect| {
            effect.matrix = scaled(size).product(&Matrix::IDENTITY);
            if let Sort::Model(model) = &mut effect.sort {
                model.fade = fade;
                model.size = [size; 2];
                if rate != Fixed::ONE.0 {
                    model.growth = Some(Growth {
                        matrix: scaled(rate).product(&Matrix::IDENTITY),
                        rate,
                    });
                }
            }
        });
        Some(made)
    }

    /// A scorch mark of `size` at `position` for `life` steps: one of two models picked at
    /// random, drawn darkened, fading once its life is over. A size of 0 takes half the
    /// width plus the depth of `bounds`.
    ///
    /// The mark is laid on the ground once, as it is made, and never follows the ground
    /// after. It lies at the highest of the ground under its middle and the means of the
    /// ground at its two ends along x and along z, tilted to the slope between those ends.
    pub(super) fn make_scorch(
        &mut self,
        position: [i32; 3],
        bounds: Bounds,
        (life, size): (u16, i32),
        trig: &TrigTable,
    ) -> Option<EffectNumber> {
        let model = model::SCORCH + (1 - (self.sim.random.draw() & 1));
        let size = if size == 0 {
            let span = |axis: usize| bounds.highest[axis].0.wrapping_sub(bounds.lowest[axis].0);
            span(0).wrapping_add(span(2)) >> 1
        } else {
            size
        };
        let made = self.make_model(model, life, None)?;
        let [x, _, z] = position;
        let ground = |x: i32, z: i32| self.sim.map.ground_at(Fixed(x), Fixed(z)).height.0;
        let middle = ground(x, z);
        let across = [ground(x.wrapping_sub(size), z), ground(x.wrapping_add(size), z)];
        let along = [ground(x, z.wrapping_sub(size)), ground(x, z.wrapping_add(size))];
        let mean = |[low, high]: [i32; 2]| low.wrapping_add(high) >> 1;
        let height = middle.max(mean(across)).max(mean(along));
        let run = size.wrapping_mul(2);
        let turn = Turn {
            order: TurnOrder::Zxy,
            x: scorch_angle(trig, along[1].wrapping_sub(along[0]), run),
            y: 0,
            z: scorch_angle(trig, across[1].wrapping_sub(across[0]), run),
        };
        let scale = Matrix::new([[size, 0, 0, 0], [0, Fixed::ONE.0, 0, 0], [0, 0, size, 0]]);
        let laid = scale.product(&turn.matrix(trig)).with_translation([x, height, z]);
        self.change_effect(made, |effect| {
            effect.matrix = laid;
            effect.drawing = drawing::DARKEN_LIT;
            if let Sort::Model(model) = &mut effect.sort {
                model.fade = -1;
            }
        });
        Some(made)
    }

    /// The scorch mark an object leaves.
    pub(super) fn scorch_under(
        &mut self,
        index: usize,
        (life, size): (u16, i32),
        trig: &TrigTable,
    ) -> Option<EffectNumber> {
        let object = &self.sim.objects[index];
        let (position, bounds) = (object.pose.position.map(|part| part.0), object.model_bounds);
        self.make_scorch(position, bounds, (life, size), trig)
    }

    /// The scorch mark an effect leaves. An effect whose model has no box
    /// leaves one of no size.
    fn scorch_under_effect(&mut self, effect: &Effect, life: u16, size: i32, tables: &Tables<'_>) {
        let bounds = TypeNumber::new(effect.model).and_then(|model| bounds_of(tables, model));
        let none = Bounds {
            lowest: [Fixed::ZERO; 3],
            highest: [Fixed::ZERO; 3],
        };
        self.make_scorch(
            effect.position(),
            bounds.unwrap_or(none),
            (life, size),
            tables.trig,
        );
    }

    /// Explosion `explosion` at `position` with `sample`.
    pub(super) fn explode_at(&mut self, position: [i32; 3], explosion: Explosion, sample: Sample) {
        if let Some(made) = self.make_explosion(explosion) {
            self.send_effect(made, position, [0; 3]);
        }
        self.sound_at(sample, (Fixed(position[0]), Fixed(position[2])), None);
    }

    /// Starts model animation `number` on the object at `index`, which
    /// takes the model of its first frame. A number that names no animation starts none and
    /// is warned of.
    pub(super) fn animate(&mut self, index: usize, number: AnimationNumber) {
        let object = &mut self.sim.objects[index];
        if let Some(model) = object.animation.start(number) {
            object.model = TypeNumber::new(model);
        } else {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "model animation",
                number.get(),
                key = object.type_number,
                object = index,
                kind = ?object.kind,
                type_number = ?object.type_number,
                model = ?object.model
            );
        }
    }

    /// Steps the picture animation and then the model animation of every object and of
    /// every effect, as the animation step of every instance does.
    pub(super) fn step_pictures(&mut self) {
        for object in self.sim.objects.iter_mut().filter(|object| !object.gone) {
            object.picture = object.picture.and_then(Picture::step);
            if let Some(model) = object.animation.step() {
                object.model = TypeNumber::new(model);
            }
        }
        for number in self.sim.effects.newest_first() {
            self.change_effect(number, |effect| {
                effect.picture = effect.picture.and_then(Picture::step);
                if let Some(model) = effect.animation.step() {
                    effect.model = model;
                }
            });
        }
    }

    /// The step of the effects.
    ///
    /// Every effect, newest first, runs its sort's step and the routine it was given, and
    /// then moves and lands unless it is [`EffectFlags::NOT_MOVED`]. The effects queued to be
    /// freed are then freed, the last queued first, each after its routine for that. An
    /// effect is not freed for leaving the view.
    pub(super) fn step_effects(&mut self, tables: &Tables<'_>) {
        for number in self.sim.effects.newest_first() {
            self.step_sort(number, tables);
            if let Some(routine) = self.sim.effects.get(number).and_then(|effect| effect.each_step) {
                self.run_routine(number, routine, tables);
            }
            self.move_effect(number, tables);
        }
        while let Some(number) = self.sim.effects.pop_queued() {
            if let Some(routine) = self.sim.effects.get(number).and_then(|effect| effect.when_freed) {
                self.run_routine(number, routine, tables);
            }
            self.sim.effects.free(number);
        }
    }

    fn move_effect(&mut self, number: EffectNumber, tables: &Tables<'_>) {
        let Some(effect) = self.sim.effects.get_mut(number) else {
            return;
        };
        if effect.flags.contains(EffectFlags::NOT_MOVED) {
            return;
        }
        effect.fly();
        let [x, _, z] = effect.position();
        let height = self.sim.map.ground_at(Fixed(x), Fixed(z)).height.0;
        if !effect.land(height) {
            return;
        }
        let (routine, ends) = (
            effect.on_landing,
            effect.flags.contains(EffectFlags::ENDS_ON_LANDING),
        );
        if let Some(routine) = routine {
            self.run_routine(number, routine, tables);
        }
        if ends {
            self.sim.effects.queue(number);
        } else {
            self.change_effect(number, Effect::bounce);
        }
    }

    /// The step of the effect numbered `number` by its sort.
    fn step_sort(&mut self, number: EffectNumber, tables: &Tables<'_>) {
        let Some(effect) = self.sim.effects.get(number).copied() else {
            return;
        };
        match effect.sort {
            Sort::Haze | Sort::Explosion(_) | Sort::Splash(_) | Sort::Drop(_) | Sort::Spark(_) => {
                if effect.picture.is_none() {
                    self.sim.effects.queue(number);
                }
            }
            Sort::Fire { object, sprite } => self.step_fire(number, object, sprite),
            Sort::Smoke(_) if effect.picture.is_none() => self.sim.effects.queue(number),
            Sort::Smoke(_) => self.change_effect(number, |effect| {
                let [x, y, z] = effect.velocity;
                let rise = rounded(f64::from(y) * SMOKE_SLOWS);
                let rise = if rise <= SMOKE_RISE {
                    rise + SMOKE_RISE
                } else {
                    rise
                };
                effect.velocity = [x >> 1, rise, z >> 1];
            }),
            Sort::Model(model) => self.step_model(number, model),
            Sort::Fading { change, life } => {
                if life == 0 {
                    self.sim.effects.queue(number);
                }
                self.change_effect(number, |effect| {
                    effect.sort = Sort::Fading {
                        change,
                        life: life.wrapping_sub(1),
                    };
                    if change != 0 {
                        effect.fade_by(change);
                    }
                });
            }
            Sort::Marker { kind, angles } => self.step_marker(number, (kind, angles), tables.trig),
            Sort::Sprite => {}
        }
    }

    /// A fire's step: it stands on the far corner of the box of its object
    /// while that burns, or beside its terrain sprite while that burns, and is queued to
    /// be freed with neither. Either way two steps in ten give off a heat haze.
    fn step_fire(&mut self, number: EffectNumber, object: u16, sprite: u16) {
        let burning = self.sim.objects.get(usize::from(object)).filter(|object| {
            !object.gone && object.flags.contains(Flags::BURNING) && !object.flags.contains(Flags::DESTROYED)
        });
        let on_sprite = || {
            let lit = SpriteBits::IN_USE | SpriteBits::BURNING;
            let sprite = self.sim.sprites.get(usize::from(sprite))?;
            let [x, y, z] = sprite.position().map(|part| part.0);
            sprite
                .bits()
                .contains(lit)
                .then_some([x + HAZE_RISE, y, z + HAZE_RISE])
        };
        let stands = match burning {
            Some(object) => {
                let (at, corner) = (object.world.translation(), object.model_bounds.highest);
                Some([0, 1, 2].map(|axis| at[axis].wrapping_add(corner[axis].0)))
            }
            None => on_sprite(),
        };
        match stands {
            Some(position) => self.change_effect(number, |effect| effect.place(position)),
            None => self.sim.effects.queue(number),
        }
        if self.sim.random.draw() % 10 > 7
            && let Some(position) = self.sim.effects.get(number).map(Effect::position)
            && let Some(haze) = self.make_haze()
        {
            self.send_effect(haze, position, [0, HAZE_RISE, 0]);
        }
    }

    /// A model's step: it takes the matrix of the object it follows, grows,
    /// and lives out its life; then it fades until its ambient level leaves the range and
    /// is queued to be freed.
    fn step_model(&mut self, number: EffectNumber, mut model: Model) {
        if let Some(followed) = model.follows {
            let object = self
                .sim
                .objects
                .get(followed.index())
                .filter(|object| !object.gone);
            match object.map(|object| object.world) {
                Some(matrix) => self.change_effect(number, |effect| effect.matrix = matrix),
                None => self.sim.effects.queue(number),
            }
        }
        let Some(effect) = self.sim.effects.get_mut(number) else {
            return;
        };
        if let Some(growth) = model.growth {
            effect.matrix = effect.matrix.product(&growth.matrix);
            model.size = model.size.map(|value| float_term(value, growth.rate));
        }
        let mut ends = false;
        if model.life != Model::LASTS {
            if model.life > 0 {
                model.life -= 1;
            } else {
                if model.fade != 0 && !effect.fade_by(model.fade) {
                    model.fade = 0;
                }
                ends = model.fade == 0;
            }
        }
        effect.sort = Sort::Model(model);
        if ends {
            self.sim.effects.queue(number);
        }
    }

    /// Runs `routine` for the effect numbered `number`.
    fn run_routine(&mut self, number: EffectNumber, routine: Routine, tables: &Tables<'_>) {
        let Some(effect) = self.sim.effects.get(number).copied() else {
            return;
        };
        match routine {
            Routine::DropLands => {
                let Sort::Drop(liquid) = effect.sort else {
                    return;
                };
                if let Some(splash) = self.make_splash_numbered(liquid) {
                    self.send_effect(splash, effect.position(), [0; 3]);
                }
                self.change_effect(number, |effect| effect.drawing = drawing::GLOW_LIT);
                self.sim.effects.queue(number);
            }
            Routine::Trail => {
                self.explosion_near(effect.position(), Explosion(6));
            }
            Routine::Burn => {
                if let Some(made) = self.explosion_near(effect.position(), Explosion(2)) {
                    self.change_effect(made, |effect| effect.drawing = drawing::DARKEN_LIT);
                }
            }
            Routine::BurnAndFloat => {
                self.change_effect(number, |effect| effect.velocity[1] += BURNING_FLOAT);
                self.run_routine(number, Routine::Burn, tables);
            }
            Routine::TrailAndFloat => {
                self.change_effect(number, |effect| effect.velocity[1] += TRAILING_FLOAT);
                self.run_routine(number, Routine::Trail, tables);
            }
            Routine::BlowUp(sample) => {
                self.explode_at(effect.position(), LAST_EXPLOSION, Sample::shared(sample));
                let life = self.sim.random.draw() % SCORCH_LIFE.1 + SCORCH_LIFE.0;
                self.scorch_under_effect(&effect, life, 0, tables);
            }
            Routine::Burst => self.explode_at(effect.position(), LAST_EXPLOSION, Sample::EXPLODE_LOUD_1),
            Routine::FlameLands => {
                if let Some(made) = self.make_explosion(LAST_EXPLOSION) {
                    self.change_effect(made, |explosion| explosion.matrix = effect.matrix);
                    let life = self.sim.random.draw() % FLAME_SCORCH.0;
                    if let Some(explosion) = self.sim.effects.get(made).copied() {
                        self.scorch_under_effect(&explosion, life, FLAME_SCORCH.1, tables);
                    }
                }
            }
            Routine::Flames => self.rising_flame(effect.position()),
            Routine::GoesIn | Routine::Thrown => {
                let [x, _, z] = effect.position();
                self.sound_at(Sample::GOES_IN, (Fixed(x), Fixed(z)), None);
            }
        }
    }

    /// A blue spark of 5 to 10 steps with no shadow, up to a map point from `from` in x and
    /// z, rising at up to half a map point a step. Its life is drawn from the random numbers
    /// first, and its place and rise only once it has been made.
    fn rising_flame(&mut self, from: [i32; 3]) {
        let life = u8::try_from(self.sim.random.draw() % 6 + 5).unwrap_or(u8::MAX);
        let Some(spark) = self.make_fading(-1, life) else {
            return;
        };
        let mut off = || i32::from(self.sim.random.draw() & FLAME_SPREAD) * 4 - Fixed::ONE.0;
        let [x, y, z] = [from[0].wrapping_add(off()), from[1], from[2].wrapping_add(off())];
        let rise = i32::from(self.sim.random.draw() & FLAME_SPREAD);
        self.send_effect(spark, [x, y, z], [0, rise, 0]);
        self.change_effect(spark, |spark| {
            spark.show_picture(picture::SPARK);
            spark.shade_row = ShadeTable::Blue.number();
            spark.no_shadow = true;
        });
    }

    /// Explosion `explosion` at `position`, moved up to half a map point either way on each
    /// axis at random, x first. The random numbers are drawn only when the explosion is
    /// made.
    fn explosion_near(&mut self, position: [i32; 3], explosion: Explosion) -> Option<EffectNumber> {
        let made = self.make_explosion(explosion)?;
        let position = position.map(|part| part.wrapping_add(i32::from(self.sim.random.draw()) - 32_768));
        self.send_effect(made, position, [0; 3]);
        Some(made)
    }
}
