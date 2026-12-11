//! The shadows of a frame: the square of texture the original lays on the ground or a
//! liquid under an instance.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::model::{FaceFlags, Point};
use tt_formats::objects::TypeNumber;
use tt_formats::trig::TrigTable;
use tt_map::{HEIGHT_UNIT, ScreenPoint};
use tt_models::{ListNumber, Matrix, Placement, Square, Texel, float_term, turn_about_y};
use tt_world::effect::{self, Effect, Sort};
use tt_world::local::view::MapView;
use tt_world::{Object, Sprite, World};

use crate::flat::map_pixel;
use crate::picture;

/// How many shadows a frame has at most: the original keeps 96 shadow instances.
pub(crate) const MOST: usize = 96;

/// Model units to the world unit.
const MODEL_UNIT: i32 = 256;

/// The x and z of the square's first two vertices before it is scaled, in model units, as the
/// shadow set-up builds them into its template model. The other two are their negatives.
const PATTERN: [(i32, i32); 2] = [(-179, -179), (179, -179)];

/// The scale of the shadow of an effect: 1.
const EFFECT_SCALE: i32 = Fixed::ONE.0;

/// The magnets of the four eras, whose instances take a scale of 1, so their
/// shadows are 1.4 world units across whatever their boxes.
const MAGNETS: [u16; 4] = [71, 200, 348, 486];

/// The most a vertex's world x or z is held to when its height is looked up.
const FURTHEST: i32 = 8_388_607;

/// What is added to the x and z, and to the y, of every vertex from the first wet one on, in
/// model units, which moves the shadow toward the eye.
const WET_SHIFT: (i32, i32) = (360, 281);

/// The pixels of the map's plane a shadow's place may lie outside the picture. With the panel
/// shown the columns start at 136.
const LEFT: i32 = -24;
const LEFT_OF_PANEL: i32 = LEFT + MapView::PANEL as i32;
const RIGHT: i32 = picture::WIDTH as i32 + 16;
const TOP: i32 = -10;
const BOTTOM: i32 = picture::HEIGHT as i32 + 10;

/// The rows of the shadow page a shadow's piece lies between, the nearer first.
const ROWS: (u8, u8) = (31, 0);

/// The see-through textured fill, which a shadow is drawn with through light table 4, 3 or 2.
const FILL: FaceFlags = FaceFlags::TEXTURED
    .union(FaceFlags::BLENDED)
    .union(FaceFlags::NO_LIGHT);
const DARK: FaceFlags = FILL.with_table_b(4);
const MIDDLING: FaceFlags = FILL.with_table_b(3);
const LIGHT: FaceFlags = FILL.with_table_b(2);

/// The shadow a model casts: a piece of shadow page 14 and the light table it is drawn
/// through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ShadowType {
    /// Type 0: the square, darkening. Models 0 to 24, 691 and 693.
    Square,
    /// Type 1: the disc, darkening. Every model that casts a shadow and is not listed for
    /// another type.
    Disc,
    /// Type 2: the pterodactyl's outline, darkening. Model 73.
    Pterodactyl,
    /// Type 3: the dragon's outline, darkening. Model 201.
    Dragon,
    /// Type 4: the fifth shape of the page, darkening. Model 349, the helicopter; the shape
    /// itself is not described.
    Helicopter,
    /// Type 5: the disc through light table 3, which adds light. Model 487, the saucer.
    SaucerGlow,
    /// Type 6: the square through light table 2, which adds light. The face has it, and no
    /// model gets it.
    #[allow(
        dead_code,
        reason = "the original's face routine handles type 6, which no model is given"
    )]
    SquareGlow,
    /// Type 7: the disc through light table 2, which adds light. Models 470, 472, 570 and 572.
    DiscGlow,
}

impl ShadowType {
    /// The columns of the shadow page the type's piece lies between.
    fn columns(self) -> (u8, u8) {
        match self {
            Self::Square | Self::SquareGlow => (32, 64),
            Self::Pterodactyl => (64, 96),
            Self::Dragon => (96, 128),
            Self::Helicopter => (128, 159),
            Self::Disc | Self::SaucerGlow | Self::DiscGlow => (0, 32),
        }
    }

    /// The flags of the face, which pick its light table.
    fn flags(self) -> FaceFlags {
        match self {
            Self::Square | Self::Disc | Self::Pterodactyl | Self::Dragon | Self::Helicopter => DARK,
            Self::SaucerGlow => MIDDLING,
            Self::SquareGlow | Self::DiscGlow => LIGHT,
        }
    }
}

/// The stone age set's first 25 models (wheels 0 to 7, engines 8 to 10 and weapon models from
/// 11) and two of the crates and barrels (`ObjectClass::Crate`), as ranges.
const SQUARE_SHADOWED: [(u16, u16); 3] = [(0, 24), (691, 691), (693, 693)];

/// The crane's flyers of the four eras (`ObjectClass::Flyer`), pterodactyl, dragon,
/// helicopter and saucer, with the shadow each casts.
const FLYERS: [(u16, ShadowType); 4] = [
    (73, ShadowType::Pterodactyl),
    (201, ShadowType::Dragon),
    (349, ShadowType::Helicopter),
    (487, ShadowType::SaucerGlow),
];

/// The types of the shots of the Blast Cannon (projectile 37), the Plasma Cannon (projectile
/// 40), the Hunter Killer (projectile 56) and the Vortex Cannon (projectile 58).
const GLOWING_SHOTS: [u16; 4] = [470, 472, 570, 572];

/// Whether `number` lies in one of `ranges`.
fn within(ranges: &[(u16, u16)], number: u16) -> bool {
    ranges
        .iter()
        .any(|(first, last)| (*first..=*last).contains(&number))
}

/// The shadow type of a model number, or `None` for a model that casts none.
pub(crate) fn shadow_type(model: TypeNumber) -> Option<ShadowType> {
    const NONE: [(u16, u16); 21] = [
        (61, 71),
        (116, 126),
        (128, 132),
        (200, 200),
        (214, 223),
        (256, 266),
        (277, 281),
        (338, 348),
        (395, 405),
        (416, 420),
        (476, 486),
        (529, 539),
        (553, 557),
        (576, 576),
        (622, 652),
        (659, 684),
        (725, 725),
        (891, 891),
        (893, 897),
        (919, 974),
        (978, 981),
    ];
    let number = model.get();
    if within(&NONE, number) {
        return None;
    }
    let flyer = FLYERS.iter().find(|(flyer, _)| *flyer == number);
    Some(if within(&SQUARE_SHADOWED, number) {
        ShadowType::Square
    } else if let Some((_, shadow)) = flyer {
        *shadow
    } else if GLOWING_SHOTS.contains(&number) {
        ShadowType::DiscGlow
    } else {
        ShadowType::Disc
    })
}

/// What casts a shadow: an instance with a shadow type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Caster {
    shadow_type: ShadowType,
    /// The world x and z of the instance.
    at: (i32, i32),
    /// The scale along x and z, as 16.16.
    scale: (i32, i32),
    /// The y angle the square is turned by, which an effect's is not.
    angle: Option<i16>,
}

impl Caster {
    /// The caster `object` is, when the model its instance was made with has a shadow type
    /// and no routine has taken its shadow. The square is 1.4 times the box of
    /// that model each way, or 1.4 world units for a magnet, and turns with the object at the
    /// top of the parent links. A model animation changes neither the type nor the box, so a
    /// flyer casts the same square on every frame of its wingbeat.
    pub(crate) fn of_object(world: &World, object: &Object) -> Option<Self> {
        let made = object.made_model()?;
        let shadow_type = shadow_type(made).filter(|_| !object.has_no_shadow())?;
        let mut top = object;
        while let Some(parent) = top
            .parent()
            .and_then(|number| world.objects().get(number.index()))
        {
            top = parent;
        }
        let [x, _, z] = object.matrix().translation();
        let bounds = object.model_bounds();
        let size = |axis: usize| bounds.highest[axis].0.wrapping_sub(bounds.lowest[axis].0);
        let scale = if MAGNETS.contains(&made.get()) {
            (EFFECT_SCALE, EFFECT_SCALE)
        } else {
            (size(0), size(2))
        };
        Some(Self {
            shadow_type,
            at: (x, z),
            scale,
            angle: Some(top.turn().y),
        })
    }

    /// The caster `effect` is, when its model has a shadow type and no routine has taken
    /// its shadow: its square is not turned and lies under the effect's own x
    /// and z. It is 1.4 map points each way times the size of a growing model, which grows
    /// with it, and 1.4 map points for any other effect.
    pub(crate) fn of_effect(effect: &Effect) -> Option<Self> {
        let model = TypeNumber::new(effect.model).filter(|_| !effect.no_shadow)?;
        let [x, _, z] = effect.position();
        let scale = |size: i32| {
            if size == effect::Model::BOX_SIZE {
                EFFECT_SCALE
            } else {
                size
            }
        };
        let [sx, sz] = match &effect.sort {
            Sort::Model(model) => model.size.map(scale),
            _ => [EFFECT_SCALE; 2],
        };
        Some(Self {
            shadow_type: shadow_type(model)?,
            at: (x, z),
            scale: (sx, sz),
            angle: None,
        })
    }

    /// The caster `sprite` is, when its model has a shadow type: an effect, whose square is
    /// 1.4 map points each way and is not turned.
    pub(crate) fn of_sprite(sprite: &Sprite) -> Option<Self> {
        let [x, _, z] = sprite.position();
        Some(Self {
            shadow_type: shadow_type(sprite.model())?,
            at: (x.0, z.0),
            scale: (EFFECT_SCALE, EFFECT_SCALE),
            angle: None,
        })
    }
}

/// The height under the world place (`x`, `z`) and whether the place is wet: the
/// level of the liquid the map point belongs to, when that is not acid, then the height over
/// a part-o-matic standing on the point, which is dry, and the ground's height otherwise.
/// The place is first held to the map.
fn height(world: &World, x: i32, z: i32) -> (i32, bool) {
    let side = world.map().height();
    let limit = (i32::from(side) - 1).max(0) * Fixed::ONE.0;
    let (x, z) = (x.clamp(0, limit), z.clamp(0, limit));
    let point = |value: i32| u8::try_from(value / Fixed::ONE.0).unwrap_or(u8::MAX);
    match world.liquids().at(point(x), point(z)) {
        Some(wet) if wet.liquid != Liquid::Acid => (i32::from(wet.level) * HEIGHT_UNIT.0, true),
        _ => {
            let under = world.height_over_machine(x, z);
            let ground = || world.map().ground_under_shadow(Fixed(x), Fixed(z)).height.0;
            (under.unwrap_or_else(ground), false)
        }
    }
}

/// A value kept to 16 bits, as a model's vertex is.
fn wrapped(value: i32) -> i16 {
    let [low, high, ..] = value.to_le_bytes();
    i16::from_le_bytes([low, high])
}

/// A shadow ready to go on its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shadow {
    /// The list it goes on: [`ListNumber::Shadows`] on dry ground and [`ListNumber::Sorted`]
    /// when any of it is wet.
    pub(crate) list: ListNumber,
    /// Its matrix: the identity with the caster's x and z and a y of 0.
    pub(crate) placement: Placement,
    /// Its model.
    pub(crate) square: Square,
}

/// The shadow of `caster`, or `None` when its place is out of view: the map pixel of the
/// caster's x and z, at the height under them, has to lie from 24 columns left of the picture
/// to 16 right of it and within 10 rows above and below, and as much further out as a larger
/// picture is `grown` past the original's on each side.
///
/// The square's first two corners are the template's, scaled and turned about y by the
/// caster's angle, and the other two are their negatives. Each corner then takes the height
/// under it, and from the first corner over a liquid on, every corner moves by [`WET_SHIFT`].
/// The face's flags and texture come from the shadow type. `page` is the shadow page's number
/// among the level's pages.
pub(crate) fn build(
    world: &World,
    trig: &TrigTable,
    caster: &Caster,
    (view, panel, grown): (ScreenPoint, bool, (i16, i16)),
    page: u16,
) -> Option<Shadow> {
    let (x, z) = caster.at;
    let (under, on_liquid) = height(world, x, z);
    let pixel = map_pixel([x, under, z].map(Fixed), world.map().height());
    let (across, down) = (
        i32::from(pixel.x) - i32::from(view.x),
        i32::from(pixel.y) - i32::from(view.y),
    );
    let left = if panel { LEFT_OF_PANEL } else { LEFT };
    let (gx, gy) = (i32::from(grown.0), i32::from(grown.1));
    if !(left - gx..RIGHT + gx).contains(&across) || !(TOP - gy..BOTTOM + gy).contains(&down) {
        return None;
    }
    let scaled = |value: i32, scale: i32| float_term(value * MODEL_UNIT, scale) / MODEL_UNIT;
    let turned = |(x, z): (i32, i32)| match caster.angle {
        Some(angle) => {
            let entry = usize::from(angle.cast_unsigned());
            let (x, z) = turn_about_y(
                (x * MODEL_UNIT, z * MODEL_UNIT),
                angle,
                (trig.sin(entry).0, trig.cos(entry).0),
            );
            (x / MODEL_UNIT, z / MODEL_UNIT)
        }
        None => (x, z),
    };
    let [first, second] =
        PATTERN.map(|(x, z)| turned((scaled(x, caster.scale.0), scaled(z, caster.scale.1))));
    let corners = [first, second, (-first.0, -first.1), (-second.0, -second.1)];
    let mut wet = false;
    let points = corners.map(|(corner_x, corner_z)| {
        let held = |value: i32, corner: i32| value.wrapping_add(corner * MODEL_UNIT).clamp(0, FURTHEST);
        let (y, on_liquid) = height(world, held(x, corner_x), held(z, corner_z));
        wet |= on_liquid;
        let (along, up) = if wet { WET_SHIFT } else { (0, 0) };
        Point {
            x: wrapped(corner_x + along),
            y: wrapped(y / MODEL_UNIT + up),
            z: wrapped(corner_z + along),
        }
    });
    let ((u0, u1), flags) = (caster.shadow_type.columns(), caster.shadow_type.flags());
    let (near, far) = ROWS;
    let texel = |u, v| Texel { u, v };
    Some(Shadow {
        list: if wet || on_liquid {
            ListNumber::Sorted
        } else {
            ListNumber::Shadows
        },
        placement: Placement::new(Matrix::IDENTITY.with_translation([x, 0, z])),
        square: Square {
            points,
            flags,
            page,
            texels: [texel(u0, near), texel(u1, near), texel(u1, far), texel(u0, far)],
        },
    })
}
