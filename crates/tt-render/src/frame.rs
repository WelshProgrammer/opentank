//! One frame of a level: the ground, then its liquids, the models of its objects and the flat
//! pictures of its scenery, each over its shadow.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::frames::FrameTable;
use tt_formats::level::Position;
use tt_formats::liquid::Liquid;
use tt_formats::markers::MarkerTable;
use tt_formats::model::{FaceFlags, Model, ModelTable};
use tt_formats::objects::TypeNumber;
use tt_formats::pictures::PictureTable;
use tt_formats::shade::{LIGHT_TABLES, LightTable};
use tt_formats::tiles::EraTiles;
use tt_formats::trig::TrigTable;
use tt_map::{HEIGHT_UNIT, ScreenPoint};
use tt_models::{
    Chrome, Clip, Depths, Error, Light, ListNumber, Matrix, Painter, Placement, Polygon, PolygonList, Scene,
    ShadeArray, Surface, Unsupported, Vertex, view,
};
use tt_world::chrome::Chromed;
use tt_world::effect::{Effect, Sort};
use tt_world::local::view::{self, MapView};
use tt_world::{Instance, Object, Observed, Sprite, World};

use crate::bolt;
use crate::eye::eye;
use crate::flat;
use crate::ground::draw_ground;
use crate::liquid::{self, LiquidPage};
use crate::marker;
use crate::pages::TexturePages;
use crate::picture::Layout;
use crate::shadow::{self, Caster};
use crate::team::PlayerColours;

/// The ambient level a level's models are drawn with, added to each instance's own: the
/// original works it out as 23 − 7.
pub(crate) const AMBIENT: u8 = 16;

/// The clipping rectangle of a map view that fills the picture: columns 48
/// to 687 and, counted from the bottom, rows 36 to 515.
pub(crate) const PICTURE: Clip = Clip {
    x0: 48,
    y0: 36,
    x1: 687,
    y1: 515,
};

/// The team colour of an instance nothing has given one: what a slot of the zeroed instance
/// pool holds. In the original a slot used before keeps the colour of the instance that had
/// it, which is not kept here.
const FRESH_COLOUR: u8 = 0;

/// The part-o-matic's ring of each era ([`ObjectClass::Ring`]), whose new instances go on
/// [`ListNumber::Under`] with [`SWITCHES`]. Every other model goes on [`ListNumber::Sorted`].
///
/// [`ObjectClass::Ring`]: tt_formats::objects::ObjectClass::Ring
const MACHINE_RINGS: [u16; 4] = [62, 215, 339, 477];

/// The switches of each era ([`ObjectClass::Switch`]), and 895 for kind 4.
///
/// [`ObjectClass::Switch`]: tt_formats::objects::ObjectClass::Switch
const SWITCHES: [u16; 5] = [70, 223, 347, 485, 895];

/// The crystal's model (576), which no level places: the one model whose new instances take a
/// first shade row other than 0, and are drawn as a thin wash.
const CRYSTAL: u16 = 576;

/// The first shade row of [`CRYSTAL`].
const CRYSTAL_ROW: u8 = 147;

/// The models whose faces that take no light have their colour bytes as their shade rows:
/// 677 is what a [`PickupType::Freeze`] makes over the part-o-matic, and 676 and 678 have no
/// known maker.
///
/// [`PickupType::Freeze`]: tt_formats::pickup::PickupType::Freeze
const COLOUR_SHADED: std::ops::RangeInclusive<u16> = 676..=678;

/// What a shade row is multiplied by for an instance's first shade row.
const SHADE_ROW_STEP: u8 = 32;

/// The drawing parameters a new instance of a model starts with: its list and its first
/// shade row. The flags and the ambient level start at 0.
fn parameters(model: TypeNumber) -> (ListNumber, u8) {
    let number = model.get();
    let list = if MACHINE_RINGS.contains(&number) || SWITCHES.contains(&number) {
        ListNumber::Under
    } else {
        ListNumber::Sorted
    };
    let row = if number == CRYSTAL { CRYSTAL_ROW } else { 0 };
    (list, row)
}

/// The height a model is cut at before it is drawn: for an object in a liquid other than acid,
/// the level of that liquid at the object's map point.
fn cut_height(world: &World, object: &Object) -> Option<Fixed> {
    if !object.soak().in_liquid {
        return None;
    }
    let [x, _, z] = object.matrix().translation();
    let point = |value: i32| u8::try_from(value / Fixed::ONE.0).ok();
    let wet = world.liquids().at(point(x)?, point(z)?)?;
    (wet.liquid != Liquid::Acid).then(|| Fixed(i32::from(wet.level) * HEIGHT_UNIT.0))
}

/// The tables polygons are shaded and blended through.
#[derive(Debug, Clone, Copy)]
pub struct Shading<'a> {
    /// The shade array.
    pub shades: ShadeArray<'a>,
    /// The light tables.
    pub lights: [LightTable<'a>; LIGHT_TABLES],
}

/// The shapes a frame draws.
#[derive(Debug, Clone, Copy)]
pub struct Shapes<'a> {
    /// The models, with the faces of the chromed ones in the order the level's set-up
    /// leaves them.
    pub models: &'a ModelTable,
    /// The flat pictures.
    pub pictures: &'a PictureTable,
    /// The frames of the picture animations.
    pub frames: &'a FrameTable,
    /// The pictures of the markers.
    pub markers: &'a MarkerTable,
    /// The chromed models of the level and their normals.
    pub chrome: &'a Chromed,
}

/// What a frame is drawn from.
#[derive(Debug, Clone, Copy)]
pub struct Art<'a> {
    pub(crate) tiles: &'a EraTiles<'a>,
    pub(crate) models: &'a ModelTable,
    pub(crate) pictures: &'a PictureTable,
    pub(crate) frames: &'a FrameTable,
    pub(crate) markers: &'a MarkerTable,
    pub(crate) chrome: &'a Chromed,
    pub(crate) pages: &'a TexturePages<'a>,
    pub(crate) liquids: &'a LiquidPage,
    pub(crate) trig: &'a TrigTable,
    pub(crate) players: PlayerColours,
    pub(crate) painter: Painter<'a>,
}

impl<'a> Art<'a> {
    /// What the art's polygons are painted with.
    pub(crate) fn painter(&self) -> Painter<'a> {
        self.painter
    }

    /// The tile sets of the level's era, the models and flat pictures, the level's texture
    /// pages with `liquids` among them ([`TexturePages::with_liquids`]), the trig tables,
    /// and what all of it is painted with.
    #[must_use]
    pub fn new(
        tiles: &'a EraTiles<'a>,
        shapes: Shapes<'a>,
        pages: &'a TexturePages<'a>,
        liquids: &'a LiquidPage,
        trig: &'a TrigTable,
        shading: Shading<'a>,
    ) -> Self {
        Self {
            tiles,
            models: shapes.models,
            pictures: shapes.pictures,
            frames: shapes.frames,
            markers: shapes.markers,
            chrome: shapes.chrome,
            pages,
            liquids,
            trig,
            players: PlayerColours::of(tiles.palette()),
            painter: Painter::new(shading.shades, shading.lights, pages.pages()).within(PICTURE),
        }
    }
}

/// What the drawing parameters of an instance add to its flat picture: flags, a first shade
/// row in place of the one its model number has, and the ambient level.
#[derive(Clone, Copy)]
struct Added {
    flags: FaceFlags,
    shade_row: Option<u8>,
    ambient: u8,
}

/// What the instances of a frame and their shadows are placed and tested with, and the
/// count they add to: the view of the picture the lists are filled for, and the place and
/// the clipping rectangle of that picture about the original's on the game's surface.
struct Seeing<'a> {
    art: &'a Art<'a>,
    scene: &'a Scene,
    world: &'a World,
    view: MapView,
    at: ScreenPoint,
    /// How far the picture is moved about the original's, across and down.
    grown: (i16, i16),
    clip: Clip,
    /// What the frame has drawn and left out so far.
    drawn: &'a mut Drawn,
}

impl Seeing<'_> {
    /// Whether an instance of model `number` at `position` is in view.
    fn sees(&self, position: [i32; 3], number: TypeNumber) -> bool {
        let radius = view::radius(self.art.models, self.art.pictures, number);
        self.view.sees(self.world.map().height(), position, radius)
    }

    /// A position with the place of its picture's middle on the surface.
    fn place(&self, position: Position) -> (Position, Vertex) {
        (position, flat::middle(position, self.world.map(), self.at))
    }
}

/// What one frame drew and what it left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Drawn {
    /// Squares of ground drawn.
    pub squares: usize,
    /// Pieces of liquid that went onto [`ListNumber::Under`].
    pub liquids: usize,
    /// Triangles of the strips of bolts that went onto [`ListNumber::Sorted`].
    pub bolts: usize,
    /// Shadows that went onto [`ListNumber::Shadows`] or [`ListNumber::Sorted`].
    pub shadows: usize,
    /// Objects and effects whose models went onto a list.
    pub models: usize,
    /// Flat pictures that went onto a list: those of the terrain sprites and of the objects
    /// and effects whose model is drawn as one, less those that lie wholly outside the
    /// picture.
    pub pictures: usize,
    /// Marker pictures that went onto [`ListNumber::Markers`].
    pub markers: usize,
    /// Instances left out because the view test finds them out of view, and flat pictures in
    /// view that are dropped because they lie wholly outside the picture.
    pub out_of_view: usize,
    /// Objects left out because a list refused their model or their picture. No model of the
    /// disc is refused.
    pub left_out: usize,
    /// Polygons drawn, the pieces of liquid among them, counting those the clipping rectangle
    /// left nothing of and leaving out the flat pictures.
    pub polygons: usize,
    /// Whether a list filled up. The faces a full list has no room for are dropped, as the
    /// original drops them.
    pub filled: bool,
    /// Polygons and flat pictures the painter refused.
    pub refused: usize,
    /// Why the first of them was refused.
    pub refusal: Option<Error>,
}

/// The order a frame draws its polygons in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// The original's: the lists in their order, [`ListNumber::Sorted`] sorted by one key a
    /// polygon, each polygon over whatever is drawn before it. A large face whose key is lower
    /// than a small face's is drawn first, so it hides nothing of it, even where it lies in
    /// front.
    Original,
    /// The same lists in the same order, with [`ListNumber::Sorted`] drawn against a depth
    /// surface the original does not have. Its solid model faces go first, in sorted order,
    /// each pixel drawn only where no face nearer the viewer is, and leave their depth. The
    /// rest of that list follows in sorted order with the same test and leaves no depth:
    /// see-through faces, shadows on wet ground, pictures and triangles made outside a model,
    /// each tested at its key where it has no plane of its own. The other lists are drawn as
    /// the original draws them.
    #[default]
    Depth,
}

impl Order {
    /// Every order, in the order of their names.
    pub const ALL: [Self; 2] = [Self::Depth, Self::Original];

    /// The name the settings file gives this order.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Depth => "depth",
        }
    }

    /// The order named `name`, or `None` for a name that is neither.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|order| order.name() == name)
    }
}

/// The four polygon lists of a frame, kept from one frame to the next for their storage.
#[derive(Debug, Clone)]
pub struct Frame {
    lists: [PolygonList; ListNumber::ALL.len()],
    on_screen: Vec<(u64, bool)>,
    noted: liquid::Noted,
    panel: bool,
    order: Order,
    depths: Depths,
}

impl Default for Frame {
    fn default() -> Self {
        Self::new(Order::default())
    }
}

impl Frame {
    /// A frame with its lists empty that draws in `order`.
    #[must_use]
    pub fn new(order: Order) -> Self {
        Self {
            lists: ListNumber::ALL.map(PolygonList::new),
            on_screen: Vec::new(),
            noted: liquid::Noted::default(),
            panel: false,
            order,
            depths: Depths::new(0, 0),
        }
    }

    /// Draws the frames that follow in `order`.
    pub fn set_order(&mut self, order: Order) {
        self.order = order;
    }

    /// Draws the frames that follow with the panel shown or hidden, which narrows the view
    /// tests of instances, shadows and liquids by the panel's 160 columns
    /// ([`MapView`]).
    pub fn show_panel(&mut self, shown: bool) {
        self.panel = shown;
    }

    /// The objects the last frame drawn or observed put on a list, each by when it was made
    /// among the level's instances ([`Object::made`]), with whether its model or picture
    /// reached the picture: false when the box round what it added lies outside the picture's
    /// rectangle. An object out of view is not listed, and keeps whatever it had before.
    #[must_use]
    pub fn on_screen(&self) -> &[(u64, bool)] {
        &self.on_screen
    }

    /// The liquid systems of the pools of quicksand in view with their stage above 0, as the
    /// last frame drawn or observed found them, the last system first, for
    /// `World::note_stirred`.
    #[must_use]
    pub fn stirred(&self) -> &[u8] {
        &self.noted.stirred
    }

    /// Acid's list of boxes from the last frame, each right, bottom, left and top in surface
    /// pixels with rows from the top. The original puts the ground under each back before the
    /// next frame; here every frame draws the whole ground, so nothing reads the list.
    #[must_use]
    pub fn acid_boxes(&self) -> &[[i32; 4]] {
        &self.noted.acid
    }

    fn list(&mut self, number: ListNumber) -> &mut PolygonList {
        &mut self.lists[usize::from(number.raw()) - 1]
    }

    /// Puts the shadow of `caster` onto its list, before the caster's own polygons, while the
    /// frame has made fewer than 96.
    fn add_shadow(&mut self, seeing: &mut Seeing<'_>, caster: Option<Caster>, made: &mut usize) {
        let Some(caster) = caster.filter(|_| *made < shadow::MOST) else {
            return;
        };
        let Some(shadow) = shadow::build(
            seeing.world,
            seeing.art.trig,
            &caster,
            (seeing.at, self.panel, seeing.grown),
            seeing.art.pages.shadow_page(),
        ) else {
            return;
        };
        *made += 1;
        if self
            .list(shadow.list)
            .add_square(seeing.scene, &shadow.placement, &shadow.square)
        {
            seeing.drawn.shadows += 1;
        }
    }

    /// Puts the flat picture of a thing at `position` onto the list of its model number and
    /// counts it: on a list, out of view, or left out because the list refused it. With a
    /// `frame` of a picture animation the picture shows that frame, and
    /// otherwise its own rectangle. Its flags are the face's with those `added`. Gives the
    /// picture's top row, counted from the top of the surface, when its record was made.
    fn add_picture(
        &mut self,
        seeing: &mut Seeing<'_>,
        (number, frame): (TypeNumber, Option<u16>),
        (position, at): (Position, Vertex),
        added: Added,
    ) -> Option<i16> {
        let Seeing { art, scene, clip, .. } = *seeing;
        let picture = art.pictures.of_type(number)?;
        let frame = frame.and_then(|frame| art.frames.get(frame)).copied();
        let (list, first_shade_row) = parameters(number);
        let placement = Placement {
            flags: added.flags,
            first_shade_row: added.shade_row.unwrap_or(first_shade_row),
            ambient: added.ambient,
            first_page: art.pages.first(picture.set()),
            ..Placement::new(Matrix::IDENTITY.with_translation(position.map(|value| value.0)))
        };
        let list = self.list(list);
        let added = match frame {
            Some(frame) => Ok(list.add_frame(scene, &placement, (picture, frame), at, clip)),
            None => list.add_picture(scene, &placement, picture, at, clip),
        };
        match added {
            Ok(true) => seeing.drawn.pictures += 1,
            Ok(false) => seeing.drawn.out_of_view += 1,
            Err(_) => seeing.drawn.left_out += 1,
        }
        let rectangle = frame.map_or(picture.rectangle(), |frame| frame.rectangle);
        (added == Ok(true)).then(|| marker::top_of_picture(rectangle, at))
    }

    /// Puts the model or the flat picture of `object` onto its list when it is in view, and
    /// then the picture of its marker onto [`ListNumber::Markers`].
    fn add_instance(&mut self, seeing: &mut Seeing<'_>, object: &Object) {
        let Some(number) = object.model() else {
            return;
        };
        let position = object.matrix().translation();
        if !seeing.sees(position, number) {
            seeing.drawn.out_of_view += 1;
            return;
        }
        let (_, at) = seeing.place(position.map(Fixed));
        let (list, _) = parameters(number);
        let top = if seeing.art.pictures.of_type(number).is_some() {
            let added = Added {
                flags: object.added_flags(),
                shade_row: object.shade_row().map(|row| row.saturating_mul(SHADE_ROW_STEP)),
                ambient: object.glow().light,
            };
            let place = (position.map(Fixed), at);
            let top = self.add_picture(seeing, (number, object.frame()), place, added);
            self.on_screen.push((object.made(), top.is_some()));
            top
        } else {
            let before = self.list(list).polygons().len();
            self.add_object(seeing, object, number);
            let full = self.list(list).is_full();
            let added = &self.list(list).polygons()[before..];
            let reached = full || reaches(added, seeing.clip);
            let top = marker::top_of_model(added, seeing.clip);
            self.on_screen.push((object.made(), reached));
            top
        };
        if let (Some(shown), Some(top)) = (object.marker().picture(), top) {
            self.add_marker(seeing.art, shown, list, (at.x, top), seeing.drawn);
        }
    }

    /// Puts marker `shown` onto [`ListNumber::Markers`] above an instance at screen column
    /// `column` whose own records, the last on `list`, have their top at row `top`. Nothing is
    /// added when the instance's records filled their list, where the original stops before
    /// the marker, or when the markers' list is full, where the original writes the record
    /// past the list's end.
    fn add_marker(
        &mut self,
        art: &Art<'_>,
        shown: u8,
        list: ListNumber,
        (column, top): (i16, i16),
        drawn: &mut Drawn,
    ) {
        let own = self.list(list);
        let Some(key) = own.polygons().last().map(Polygon::key).filter(|_| !own.is_full()) else {
            return;
        };
        let page = art.pages.marker_page();
        let record = art
            .markers
            .get(shown)
            .and_then(|picture| marker::record(*picture, page, key, column, top));
        if record.is_some_and(|record| self.list(ListNumber::Markers).push(record)) {
            drawn.markers += 1;
        }
    }

    /// Puts the flat picture of `sprite` onto its list when it is in view, with the flags a
    /// hit gives it for 8 steps and the `frame` its effect record's picture animation shows.
    fn add_sprite(&mut self, seeing: &mut Seeing<'_>, (sprite, frame): (&Sprite, Option<u16>)) {
        if seeing.sees(sprite.position().map(|part| part.0), sprite.model()) {
            let at = seeing.place(sprite.position());
            let added = Added {
                flags: sprite.added_flags(),
                shade_row: None,
                ambient: 0,
            };
            self.add_picture(seeing, (sprite.model(), frame), at, added);
        } else {
            seeing.drawn.out_of_view += 1;
        }
    }

    /// Puts the model of `object`, model `number`, onto its list: cut at the level of the
    /// liquid it stands in, with its team colour, with the flags its instance adds, and
    /// with as many faces re-textured as its chrome covers. A re-textured object whose
    /// model is not chromed is left out: the original reads its normals from no table.
    fn add_object(&mut self, seeing: &mut Seeing<'_>, object: &Object, number: TypeNumber) {
        let Seeing { art, world, .. } = *seeing;
        let (Some(model), Some(set)) = (art.models.model(number), number.model_set()) else {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "model",
                number.get(),
                key = (),
                stage = "drawing an object",
                kind = ?object.kind(),
                type_number = ?object.type_number()
            );
            return;
        };
        let (_, first_shade_row) = parameters(number);
        let given = object.shade_row().map(|row| row.saturating_mul(SHADE_ROW_STEP));
        let placement = Placement {
            flags: object.added_flags(),
            first_shade_row: given.unwrap_or(first_shade_row),
            ambient: object.glow().light,
            first_page: art.pages.first(set),
            cut: cut_height(world, object),
            team_colour: object
                .colour()
                .map_or(Some(FRESH_COLOUR), |colour| art.players.resolve(world, colour)),
            ..Placement::new(*object.matrix())
        };
        let covered = object.retexture().covered();
        self.add_model(seeing, (number, model), &placement, covered);
    }

    /// Puts `model`, model `number`, onto its list as `placement` places it, with the
    /// last `covered` faces of its list re-textured, and counts it.
    fn add_model(
        &mut self,
        seeing: &mut Seeing<'_>,
        (number, model): (TypeNumber, &Model),
        placement: &Placement,
        covered: Option<u16>,
    ) {
        let Seeing { art, scene, .. } = *seeing;
        let (list, _) = parameters(number);
        let placement = &Placement {
            colour_shades: COLOUR_SHADED.contains(&number.get()),
            ..*placement
        };
        let added = match covered {
            None => self.list(list).add(scene, placement, model),
            Some(faces) => {
                let chrome = art.chrome.normals(number).map(|normals| Chrome {
                    normals,
                    faces,
                    page: art.pages.chrome_page(),
                    trig: art.trig,
                });
                chrome
                    .ok_or(Unsupported::Retextured)
                    .and_then(|chrome| self.list(list).add_chromed(scene, placement, model, chrome))
            }
        };
        if added.is_ok() {
            seeing.drawn.models += 1;
        } else {
            seeing.drawn.left_out += 1;
        }
    }

    /// Puts the instance of `effect` onto its list as an object's goes on, with the
    /// effect's matrix, added flags, ambient level, shade row and re-texturing. The record
    /// behind a terrain sprite is passed over, the sprite being drawn as itself.
    ///
    /// The original cuts an effect's model at a height it reads from past the end of the
    /// effect's record, in the records after it. Here an effect's model is never cut.
    fn add_effect(&mut self, seeing: &mut Seeing<'_>, effect: &Effect) {
        let art = seeing.art;
        let Some(number) = TypeNumber::new(effect.model).filter(|_| !matches!(effect.sort, Sort::Sprite))
        else {
            return;
        };
        if !seeing.sees(effect.position(), number) {
            seeing.drawn.out_of_view += 1;
            return;
        }
        if art.pictures.of_type(number).is_some() {
            let at = seeing.place(effect.position().map(Fixed));
            let added = Added {
                flags: FaceFlags::from_bits_retain(effect.drawing),
                shade_row: Some(effect.shade_row.saturating_mul(SHADE_ROW_STEP)),
                ambient: effect.ambient.cast_unsigned(),
            };
            self.add_picture(seeing, (number, effect.frame()), at, added);
            return;
        }
        let (Some(model), Some(set)) = (art.models.model(number), number.model_set()) else {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "model",
                number.get(),
                key = (),
                stage = "drawing an effect",
                sort = ?effect.sort
            );
            return;
        };
        let placement = Placement {
            flags: FaceFlags::from_bits_retain(effect.drawing),
            first_shade_row: effect.shade_row.saturating_mul(SHADE_ROW_STEP),
            ambient: effect.ambient.cast_unsigned(),
            first_page: art.pages.first(set),
            team_colour: effect.colour.map_or(Some(FRESH_COLOUR), |colour| {
                art.players.resolve(seeing.world, colour)
            }),
            ..Placement::new(effect.matrix)
        };
        self.add_model(seeing, (number, model), &placement, effect.retexture.covered());
    }

    /// Draws `world` as the view at `view` shows it, in the original's order:
    ///
    /// 1. the ground, every square that reaches the surface;
    /// 2. the liquids in view onto [`ListNumber::Under`] and the strips of the bolts the last
    ///    step made onto [`ListNumber::Sorted`] (the original does this in the step itself).
    ///    Then every instance in view, newest first, goes onto its list: the model of an
    ///    object or effect, or the flat picture of one whose type has one or of a terrain
    ///    sprite. Before each, the shadow of a model that casts one goes onto
    ///    [`ListNumber::Shadows`], or onto the sorted list over a liquid, for the first 96
    ///    shadows in view;
    /// 3. the lists in order, cut to the picture, with only the sorted list sorted. Then the
    ///    lists are emptied.
    ///
    /// The surface is drawn over as it stands, so the caller clears it first.
    ///
    /// A surface larger than the game's holds a larger picture ([`Layout::of`]), centred on
    /// the original's, with every test and clipping rectangle reaching as far out.
    /// [`Frame::on_screen`] and [`Frame::stirred`] still hold what the original's picture
    /// alone finds, as [`Frame::observe`] gives it at any size.
    ///
    /// For the instances:
    ///
    /// - one is out of view when its place, and the square reaching its model's radius round
    ///   it, both lie outside the map view;
    /// - a flat picture is one record keyed by the depth of its position, so it sorts as a
    ///   point. The pictures of the nine models of [`ListNumber::Under`] go before all of the
    ///   sorted list. A picture wholly outside the picture's 640 columns and 480 rows is
    ///   dropped;
    /// - a picture is drawn from its set's pages. The original adds the first page of that set
    ///   as the level loaded it, which is the next set's first page when the level did not load
    ///   the picture's own;
    /// - the model of an object in a liquid other than acid is cut at the liquid's level;
    /// - a model's leading faces of colour 102 take the object's team colour where it has one,
    ///   a player's colour being the palette entry nearest to it;
    /// - the faces a chrome animation covers are re-textured from page 2 of the shared set by
    ///   the way their vertices' normals face. [`World::drawing_pass`] steps the animations;
    /// - an object a marker animation runs on shows the marker's picture on
    ///   [`ListNumber::Markers`], from the last page of the shared set, centred on the object's
    ///   column with its bottom on the top of the box round the object's own model. A model
    ///   with nothing in the picture shows no marker.
    ///
    /// A polygon or picture the painter refuses is left out; [`Drawn`] counts them.
    pub fn draw(
        &mut self,
        surface: &mut Surface,
        art: &Art<'_>,
        world: &World,
        view_at: ScreenPoint,
    ) -> Drawn {
        let layout = Layout::of(surface);
        let mut drawn = Drawn {
            squares: draw_ground(surface, art.tiles, world.map(), layout.drawn_at(view_at)),
            ..Drawn::default()
        };
        if layout == Layout::ORIGINAL {
            self.fill(art, world, (view_at, layout), &mut drawn);
        } else {
            self.fill(art, world, (view_at, Layout::ORIGINAL), &mut Drawn::default());
            let on_screen = std::mem::take(&mut self.on_screen);
            let stirred = std::mem::take(&mut self.noted.stirred);
            self.fill(art, world, (view_at, layout), &mut drawn);
            self.on_screen = on_screen;
            self.noted.stirred = stirred;
        }
        let painter = art.painter.within(layout.clip());
        let (across, up) = layout.shift();
        match self.order {
            Order::Original => {
                for polygon in self.lists.iter().flat_map(PolygonList::polygons) {
                    drawn.count(polygon, painter.draw(surface, &polygon.moved(across, up)));
                }
            }
            Order::Depth => self.draw_in_depth(surface, painter, (across, up), &mut drawn),
        }
        drawn
    }

    /// What a frame of the original's picture with the view at `view_at` sees of `world`,
    /// with nothing drawn: the lists are filled as [`Frame::draw`] fills them for that
    /// picture, which sets [`Frame::on_screen`] and [`Frame::stirred`]. The world takes it
    /// once a step ([`World::note_frame`]), whatever size the picture is drawn at.
    pub fn observe(&mut self, art: &Art<'_>, world: &World, view_at: ScreenPoint) -> Observed<'_> {
        self.fill(art, world, (view_at, Layout::ORIGINAL), &mut Drawn::default());
        Observed {
            drawn: &self.on_screen,
            stirred: &self.noted.stirred,
        }
    }

    /// Steps 2 and the sort of step 3 of [`Frame::draw`]: the lists emptied and filled with
    /// the view at `view_at` for the picture of `layout`, about the original's on the game's
    /// surface, and [`ListNumber::Sorted`] sorted.
    fn fill(
        &mut self,
        art: &Art<'_>,
        world: &World,
        (view_at, layout): (ScreenPoint, Layout),
        drawn: &mut Drawn,
    ) {
        let scene = Scene {
            view: view(eye(view_at, world.map())),
            light: Light::GAME,
            ambient: AMBIENT,
        };
        for list in &mut self.lists {
            list.clear();
        }
        self.on_screen.clear();
        self.noted.stirred.clear();
        self.noted.acid.clear();
        let grown = layout.shift();
        let placing = liquid::Placing {
            scene: &scene,
            page: art.liquids,
            page_number: art.pages.liquid_page(),
            side: world.map().height(),
            view: view_at,
            panel: self.panel,
            grown,
        };
        let mut noted = std::mem::take(&mut self.noted);
        drawn.liquids = liquid::add(
            self.list(ListNumber::Under),
            &placing,
            world.liquids(),
            &mut noted,
        );
        self.noted = noted;
        let clip = layout.about_original();
        let strips = bolt::Placing {
            scene: &scene,
            map: world.map(),
            view: view_at,
            clip,
        };
        drawn.bolts = bolt::add(self.list(ListNumber::Sorted), &strips, world.bolts());
        let mut seeing = Seeing {
            art,
            scene: &scene,
            world,
            view: layout.map_view(view_at, self.panel),
            at: view_at,
            grown,
            clip,
            drawn,
        };
        let mut shadows = 0;
        for instance in world.instances() {
            let caster = match instance {
                Instance::Object(object) if object.is_hidden() => continue,
                Instance::Sprite(sprite, _) if !sprite.in_use() => continue,
                Instance::Effect(effect) if effect.hidden => continue,
                Instance::Object(object) => Caster::of_object(world, object),
                Instance::Sprite(sprite, _) => Caster::of_sprite(sprite),
                Instance::Effect(effect) => Caster::of_effect(effect),
            };
            self.add_shadow(&mut seeing, caster, &mut shadows);
            match instance {
                Instance::Object(object) => self.add_instance(&mut seeing, object),
                Instance::Sprite(sprite, record) => self.add_sprite(&mut seeing, (sprite, record.frame())),
                Instance::Effect(effect) => self.add_effect(&mut seeing, effect),
            }
        }
        drawn.filled = self.lists.iter().any(PolygonList::is_full);
        self.list(ListNumber::Sorted).sort();
    }

    /// Draws the lists in [`Order::Depth`], each polygon moved `across` columns and `up`
    /// rows onto the surface.
    fn draw_in_depth(
        &mut self,
        surface: &mut Surface,
        painter: Painter<'_>,
        (across, up): (i16, i16),
        drawn: &mut Drawn,
    ) {
        self.depths.reset(surface.width(), surface.height());
        let [one, two, three, four] = &self.lists;
        for polygon in one.polygons().iter().chain(two.polygons()) {
            drawn.count(polygon, painter.draw(surface, &polygon.moved(across, up)));
        }
        for solid in [true, false] {
            for polygon in three
                .polygons()
                .iter()
                .filter(|polygon| polygon.writes_depth() == solid)
            {
                let moved = polygon.moved(across, up);
                drawn.count(polygon, painter.draw_tested(surface, &mut self.depths, &moved));
            }
        }
        for polygon in four.polygons() {
            drawn.count(polygon, painter.draw(surface, &polygon.moved(across, up)));
        }
    }
}

impl Drawn {
    /// Counts what the painter made of `polygon`.
    fn count(&mut self, polygon: &Polygon, result: Result<(), Error>) {
        match result {
            Ok(()) if polygon.flags().contains(FaceFlags::PICTURE) => {}
            Ok(()) => self.polygons += 1,
            Err(error) => {
                self.refused += 1;
                self.refusal.get_or_insert(error);
            }
        }
    }
}

/// Whether the box round the screen corners of `polygons` reaches `view`:
/// the box held to the rectangle is cleared when its left is at or past the right, its
/// right before the left, its top at or below the bottom or its bottom above the top. No
/// polygons make no box, which reaches nothing. An object whose list fills counts as drawn,
/// as the original stops before the test.
fn reaches(polygons: &[Polygon], view: Clip) -> bool {
    let corners = polygons.iter().flat_map(Polygon::vertices);
    let Some((x0, y0, x1, y1)) = corners.fold(None, |box_, corner| {
        let (x0, y0, x1, y1) = box_.unwrap_or((corner.x, corner.y, corner.x, corner.y));
        Some((
            x0.min(corner.x),
            y0.min(corner.y),
            x1.max(corner.x),
            y1.max(corner.y),
        ))
    }) else {
        return false;
    };
    x0 <= view.x1 && x1 >= view.x0 && y0 <= view.y1 && y1 >= view.y0
}
