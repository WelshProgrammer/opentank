//! The models of the panel's picture window and the part-o-matic's view,
//! drawn in boxes down a column at the top-left corner of a drawing surface
//! that the window then copies.

#[cfg(test)]
mod tests;

use tt_formats::model::FaceFlags;
use tt_formats::objects::TypeNumber;
use tt_models::{Clip, Eye, Light, ListNumber, Matrix, Placement, PolygonList, Scene, Surface, Vertex, view};
use tt_world::TeamColour;
use tt_world::World;
use tt_world::local::panel::WindowModel;

use super::Place;
use super::gauge::{float, nearest};
use crate::eye;
use crate::frame::{AMBIENT, Art, PICTURE};

/// The colour the column is filled with, which the window's copy turns to 0.
const CLEAR: u8 = 255;

/// The column's height, which `item::WINDOW`'s data gives in every era.
pub(super) const COLUMN: i32 = 200;

/// The tall boxes of kind 30, columns and rows.
const TALL: (i32, i32) = (50, 100);

/// The scale of the window's models at the game's high resolution, and the light's,
/// I(F(65,536) / F(scale) × 65,536).
const SCALE: i32 = 32_768;
const LIGHT_SCALE: i32 = 131_072;

/// The models' height in the box: the y of their matrix.
const MODEL_HEIGHT: i32 = -6_553;

/// What the eye is moved by from the view's arithmetic along x and z: 10 map points.
const EYE_BACK: i32 = 655_360;

/// The steps between the part-o-matic view's boxes, and the row above its first.
const QUEUE_STEP: i32 = 18;

/// The type of a bomb (projectile 51), which the part-o-matic's view always swaps for a flat
/// picture.
const FOLLOWED_SHOT: u16 = 686;

/// The flat picture that stands for a model in the part-o-matic's view: the mines a level
/// lays (projectiles 49 and 50), the bomb (projectile 51) and its two followers, and the
/// pickups (880 to 885 for types 0 to 5, 886 for types 6 and 7 and 887 to 890 for types 8 to
/// 11).
const FLAT_STAND_INS: [(u16, u16); 16] = [
    (655, 911),
    (657, 920),
    (685, 919),
    (686, 919),
    (891, 919),
    (880, 926),
    (881, 923),
    (882, 928),
    (883, 931),
    (884, 922),
    (885, 925),
    (886, 924),
    (887, 927),
    (888, 930),
    (889, 929),
    (890, 932),
];

impl Place {
    /// The box as the clipping rectangle, from (x, 552 − h − y) to (x + w − 1, 551 − y).
    fn clip(self) -> Clip {
        let height = i32::from(Surface::GAME_HEIGHT);
        let row = |value: i32| i16::try_from(value).unwrap_or(i16::MAX);
        Clip {
            x0: row(self.x),
            y0: row(height - self.h - self.y),
            x1: row(self.x + self.w - 1),
            y1: row(height - 1 - self.y),
        }
    }

    /// The eye that puts the world's origin near the box's middle, at the map view's height.
    /// With a = x + w / 2 − 368 and b = y + h / 2 − 276, x is T(b / 24 × −65,536) −
    /// T(a / 48 × 65,536) and z is T(b / 24 × −65,536) − T(a / 48 × −65,536), T cutting a
    /// double toward 0, each then moved 10 map points back. At the game's high resolution
    /// neither is doubled.
    fn eye(self) -> Eye {
        let a = f64::from(self.x + (self.w >> 1) - i32::from(Surface::GAME_WIDTH >> 1));
        let b = f64::from(self.y + (self.h >> 1) - i32::from(Surface::GAME_HEIGHT >> 1));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the routine cuts each product toward 0"
        )]
        let cut = |value: f64| value.trunc() as i32;
        let down = cut(b / 24.0 * -65_536.0);
        let x = down - cut(a / 48.0 * 65_536.0);
        let z = down - cut(a / 48.0 * -65_536.0);
        Eye {
            x: tt_formats::Fixed(x + EYE_BACK),
            y: eye::HEIGHT,
            z: tt_formats::Fixed(z + EYE_BACK),
        }
    }

    /// The middle of the box as a flat picture's place, its row counted up from the bottom.
    fn middle(self) -> Vertex {
        let at = |value: i32| i16::try_from(value).unwrap_or(i16::MAX);
        Vertex {
            x: at(self.x + (self.w >> 1)),
            y: at(i32::from(Surface::GAME_HEIGHT) - (self.y + (self.h >> 1))),
        }
    }
}

/// The window's light: the game's, each part I(F(part) × F(131,072) × 2⁻¹⁶).
fn light() -> Light {
    let scaled = Light::GAME.direction().map(|part| {
        let value = nearest(float(i64::from(part)) * float(i64::from(LIGHT_SCALE)) / 65_536.0);
        i32::try_from(value).unwrap_or(0)
    });
    Light::new(scaled)
}

/// The surface the window's models are drawn on and the stand-in instance they are drawn
/// with, made once from a new instance of model 564 as the window and the part-o-matic's view
/// are set up: `ListNumber::Sorted`, first shade row 0, no flags and no ambient level for every
/// model, and a team colour that a radar dish sets and nothing puts back.
#[derive(Debug, Clone)]
pub(super) struct Stand {
    surface: Surface,
    colour: Option<u8>,
    list: PolygonList,
}

impl Default for Stand {
    fn default() -> Self {
        Self {
            surface: Surface::game(),
            colour: None,
            list: PolygonList::new(ListNumber::Sorted),
        }
    }
}

impl Stand {
    /// The surface the window copies.
    pub(super) fn surface(&self) -> &Surface {
        &self.surface
    }

    /// The models of the pointer's object in `width`-square boxes, or the tall
    /// boxes of kind 30, after the column is filled with 255. Nothing is drawn, and the
    /// surface keeps what it held, when there is nothing to draw.
    pub(super) fn draw_object(&mut self, art: &Art<'_>, world: &World, width: i32) {
        let Some(boxes) = world.window_models() else {
            return;
        };
        let (w, h) = if boxes.tall { TALL } else { (width, width) };
        self.fill(w);
        for WindowModel { top, model, colour } in boxes.models {
            let place = Place {
                x: 0,
                y: i32::from(top),
                w,
                h,
            };
            if let Some(colour) = colour {
                self.colour = art.players.resolve(world, colour);
            }
            self.draw_model(art, place, model);
        }
    }

    /// The part-o-matic's next 10 coming entries in `width`-square boxes 18 rows apart, the
    /// first at row 164, after the column is filled. A [`FOLLOWED_SHOT`], or a model whose
    /// first face is a flat picture, is shown as its flat picture from [`FLAT_STAND_INS`] in
    /// the middle of its box, with the map view's rectangle for the picture's test widened to
    /// the surface's top and left. A radar dish takes colour 0. An entry with no type draws
    /// nothing.
    pub(super) fn draw_machine(&mut self, art: &Art<'_>, world: &World, width: i32) {
        let entries = world.machine_view();
        if entries.is_empty() {
            return;
        }
        self.fill(width);
        let mut top = COLUMN - QUEUE_STEP;
        for (model, radar) in entries {
            top -= QUEUE_STEP;
            let Some(model) = model else {
                continue;
            };
            let place = Place {
                x: 0,
                y: top,
                w: width,
                h: width,
            };
            let flat = model.get() == FOLLOWED_SHOT
                || art
                    .models
                    .model(model)
                    .and_then(|model| model.faces().first())
                    .is_some_and(|face| face.flags.contains(FaceFlags::PICTURE));
            if flat {
                self.draw_picture(art, place, model);
                continue;
            }
            if radar {
                self.colour = art.players.resolve(world, TeamColour::Entry(0));
            }
            self.draw_model(art, place, model);
        }
    }

    /// The column at the surface's top-left corner, `w` columns of 200 rows, filled with
    /// 255.
    pub(super) fn fill(&mut self, w: i32) {
        let width = usize::from(self.surface.width());
        let w = usize::try_from(w).unwrap_or(0).min(width);
        let rows = usize::try_from(COLUMN).unwrap_or(0);
        for row in self.surface.pixels_mut().chunks_mut(width).take(rows) {
            row[..w].fill(CLEAR);
        }
    }

    /// One model drawn in its box: the clipping rectangle, the eye, the light, the stand-in's
    /// model and matrix (the scale down the diagonal, the height as its y, in either view),
    /// and the sorted list sorted and drawn.
    fn draw_model(&mut self, art: &Art<'_>, place: Place, model: TypeNumber) {
        let (Some(shape), Some(set)) = (art.models.model(model), model.model_set()) else {
            return;
        };
        let scene = Scene {
            view: view(place.eye()),
            light: light(),
            ambient: AMBIENT,
        };
        let placement = Placement {
            first_page: art.pages.first(set),
            team_colour: self.colour,
            ..Placement::new(Matrix::new([
                [SCALE, 0, 0, 0],
                [0, SCALE, 0, MODEL_HEIGHT],
                [0, 0, SCALE, 0],
            ]))
        };
        self.list.clear();
        if self.list.add(&scene, &placement, shape).is_err() {
            return;
        }
        self.list.sort();
        self.draw_list(art, place);
    }

    /// The flat picture standing for `model` in the middle of its box.
    fn draw_picture(&mut self, art: &Art<'_>, place: Place, model: TypeNumber) {
        let Some((_, picture)) = FLAT_STAND_INS.iter().find(|(from, _)| *from == model.get()) else {
            return;
        };
        let Some(picture) = TypeNumber::try_from(*picture)
            .ok()
            .and_then(|number| art.pictures.of_type(number))
        else {
            return;
        };
        let scene = Scene {
            view: view(place.eye()),
            light: light(),
            ambient: AMBIENT,
        };
        let placement = Placement {
            first_page: art.pages.first(picture.set()),
            ..Placement::new(Matrix::IDENTITY)
        };
        let test = Clip {
            x0: 0,
            y1: i16::try_from(Surface::GAME_HEIGHT).unwrap_or(i16::MAX) - 1,
            ..PICTURE
        };
        self.list.clear();
        if self
            .list
            .add_picture(&scene, &placement, picture, place.middle(), test)
            == Ok(true)
        {
            self.draw_list(art, place);
        }
    }

    fn draw_list(&mut self, art: &Art<'_>, place: Place) {
        let painter = art.painter().within(place.clip());
        for polygon in self.list.polygons() {
            painter.draw(&mut self.surface, polygon).ok();
        }
        self.list.clear();
    }
}
