//! From a model placed in the world to polygons, as the original makes them.

mod cut;
#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::model::{Corner, Face, FaceFlags, Model, Point, Sides};
use tt_maths::{Matrix, factor, float_term};

use crate::chrome::{self, Cache, Chrome};
use crate::depth::{Depth, Plane};
use crate::error::Unsupported;
use crate::light::{Light, ModelLight};
use crate::polygon::{Paint, Polygon, Texel, Vertex};
use cut::Cut;

/// What the depths of a four-sided polygon's vertices add up to for one step of its key. The
/// division rounds down.
const FOUR_SIDED_KEY_UNIT: i32 = 4 * Fixed::ONE.0;

/// What the depths of a triangle's vertices add up to for one step of its key. The division
/// rounds towards 0, unlike a four-sided polygon's.
const TRIANGLE_KEY_UNIT: i32 = 3 * Fixed::ONE.0;

/// What every model drawn into one picture shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Scene {
    /// The view matrix, from world space to the surface and a depth.
    pub view: Matrix,
    /// The light.
    pub light: Light,
    /// The level added to every placement's ambient level.
    pub ambient: u8,
}

impl Scene {
    /// The row of the view that gives the depth.
    const DEPTH: usize = 2;

    /// The depth key the original gives a flat picture or a piece of a liquid at `point`: the
    /// view's depth row applied to the point, in whole units rounded down. Each product is a
    /// [`float_term`], and the sum wraps at 32 bits.
    #[must_use]
    pub fn point_key(&self, point: [i32; 3]) -> i32 {
        let [turn @ .., translation] = self.view.rows()[Self::DEPTH];
        turn.into_iter()
            .zip(point)
            .fold(0_i32, |sum, (entry, value)| {
                sum.wrapping_add(float_term(entry, value))
            })
            .wrapping_add(translation)
            .div_euclid(Fixed::ONE.0)
    }
}

/// One model's place in the world and how it is shaded: what the original reads
/// from an instance and its drawing parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placement {
    /// The instance matrix, from the model's space to world space. A model's coordinates count
    /// 256 to the world unit.
    pub matrix: Matrix,
    /// Flags joined to every polygon's flags.
    pub flags: FaceFlags,
    /// The shade row of a face at level 0. Each of the seven shade tables takes 32 rows.
    pub first_shade_row: u8,
    /// The level of a face the light does not reach.
    pub ambient: u8,
    /// What is added to each face's texture page: the place of the first page of the model's
    /// set among the pages the painter is given. The original's loader numbers the pages of
    /// every set in one run and adds a set's first page to the faces of its models.
    pub first_page: u16,
    /// The world height to cut the model at, for an object standing in a liquid.
    pub cut: Option<Fixed>,
    /// The colour written over the model's team faces before it is drawn: the faces at the
    /// start of the list that had colour 102 and no texture when the model was loaded
    /// ([`Model::team_faces`]). `None` leaves them as the model has them.
    pub team_colour: Option<u8>,
    /// Whether a face that takes no light has its colour byte as its shade row, as the faces
    /// of models 676 to 678 do. Otherwise its row is the placement's first plus 24.
    pub colour_shades: bool,
}

impl Placement {
    /// A model placed by `matrix` with no extra flags, shade row 0, no ambient level and the
    /// pages of its own set.
    #[must_use]
    pub const fn new(matrix: Matrix) -> Self {
        Self {
            matrix,
            flags: FaceFlags::empty(),
            first_shade_row: 0,
            ambient: 0,
            first_page: 0,
            cut: None,
            team_colour: None,
            colour_shades: false,
        }
    }
}

/// A model of four vertices and one textured face made outside a model file, as the original's
/// shadow code makes one for each shadow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Square {
    /// The vertices, in the order the face takes them.
    pub points: [Point; Face::MAX_CORNERS],
    /// The face's flags.
    pub flags: FaceFlags,
    /// The face's texture page, counted from the placement's first page.
    pub page: u16,
    /// The texture coordinates of each vertex.
    pub texels: [Texel; Face::MAX_CORNERS],
}

/// The polygon of `square` placed by `placement`, or `None` when its face is turned away.
/// Its shade row is the placement's first.
pub(crate) fn square(scene: &Scene, placement: &Placement, square: &Square) -> Option<Polygon> {
    let transform = Transform::new(&scene.view, &placement.matrix);
    let corners = square.points.map(|point| transform.place(point));
    let [a, b, c, _] = corners.map(|corner| corner.vertex);
    if !faces_viewer(a, b, c) {
        return None;
    }
    let flags = square.flags | placement.flags;
    Some(Polygon {
        key: key(Sides::Four, &corners),
        shade_row: placement.first_shade_row,
        flags,
        sides: Sides::Four,
        vertices: corners.map(|corner| corner.vertex),
        paint: Paint::Texture {
            page: square.page.wrapping_add(placement.first_page),
            texels: square.texels,
        },
        depth: Depth::Plane(plane(&corners)),
    })
}

/// A vertex of a model on the surface, with its column and row in 16.16 and its depth.
#[derive(Debug, Clone, Copy, Default)]
struct Placed {
    vertex: Vertex,
    x: i32,
    y: i32,
    depth: i32,
}

/// The plane through the corners of a polygon.
fn plane(placed: &[Placed]) -> Plane {
    let corners: Vec<[i32; 3]> = placed
        .iter()
        .map(|placed| [placed.x, placed.y, placed.depth])
        .collect();
    Plane::through(&corners)
}

/// The view and the instance as one transform, with the turning entries divided by 256 so that
/// a model coordinate counts 256 to the world unit.
struct Transform {
    turn: [[i32; 3]; 3],
    translation: [i32; 3],
}

impl Transform {
    fn new(view: &Matrix, instance: &Matrix) -> Self {
        let rows = *view.product(instance).rows();
        Self {
            turn: rows.map(|[x, y, z, _]| [factor(x), factor(y), factor(z)]),
            translation: rows.map(|row| row[Matrix::TRANSLATION]),
        }
    }

    /// Where a point of the model lands: the whole parts of the first two rows give the screen
    /// position, and the third row as it stands the depth. The sums wrap at 32 bits.
    fn place(&self, point: Point) -> Placed {
        let [x, y, depth] = std::array::from_fn(|row| {
            let [a, b, c] = self.turn[row];
            a.wrapping_mul(i32::from(point.x))
                .wrapping_add(b.wrapping_mul(i32::from(point.y)))
                .wrapping_add(c.wrapping_mul(i32::from(point.z)))
                .wrapping_add(self.translation[row])
        });
        Placed {
            vertex: Vertex {
                x: whole(x),
                y: whole(y),
            },
            x,
            y,
            depth,
        }
    }
}

/// The top 16 bits of a 16.16 value as a signed number.
fn whole(value: i32) -> i16 {
    let [high, low, _, _] = value.to_be_bytes();
    i16::from_be_bytes([high, low])
}

/// Whether a face with these first three corners is turned towards the viewer. The products
/// are 32-bit and cannot overflow: each factor is the difference of two 16-bit positions.
fn faces_viewer(a: Vertex, b: Vertex, c: Vertex) -> bool {
    let [ax, ay, bx, by, cx, cy] = [a.x, a.y, b.x, b.y, c.x, c.y].map(i32::from);
    (cy - by).wrapping_mul(bx - ax) < (by - ay).wrapping_mul(cx - bx)
}

/// The depth key of a polygon with these vertices.
fn key(sides: Sides, placed: &[Placed]) -> i32 {
    let sum = placed
        .iter()
        .fold(0_i32, |sum, placed| sum.wrapping_add(placed.depth));
    match sides {
        Sides::Three => sum / TRIANGLE_KEY_UNIT,
        Sides::Four => sum.div_euclid(FOUR_SIDED_KEY_UNIT),
    }
}

/// What a polygon with these flags takes from its face: the colour when the face has no
/// texture or the flags say the polygon carries a colour, and the page with its texture
/// coordinates otherwise.
fn paint(flags: FaceFlags, face: &Face, first_page: u16) -> Paint {
    if !flags.contains(FaceFlags::TEXTURED) || flags.contains(FaceFlags::COLOURED) {
        return Paint::Colour(face.colour);
    }
    let mut texels = [Texel::default(); Face::MAX_CORNERS];
    for (texel, Corner { u, v, .. }) in texels.iter_mut().zip(face.corners()) {
        *texel = Texel { u: *u, v: *v };
    }
    Paint::Texture {
        page: face.page.wrapping_add(first_page),
        texels,
    }
}

/// The polygons of `model` placed by `placement`, in the order the original adds them to a
/// list: from the model's last face to its first, leaving out the faces turned away. With
/// a cut, each face that is left gives the triangles of its part at or above the height.
///
/// With `chrome`, the first faces met, as many as it covers, are re-textured: each takes the
/// chrome's page with coordinates from its vertices' normals, [`FaceFlags::COLOURED`] and
/// [`FaceFlags::NO_LIGHT`], and the shade row 24 past the placement's first. A face turned
/// away still counts as one met.
///
/// # Errors
///
/// [`Unsupported`] when the model is a flat picture, or the chrome's table has fewer
/// normals than the model has vertices.
pub(crate) fn polygons<'a>(
    scene: &Scene,
    placement: &'a Placement,
    model: &'a Model,
    chrome: Option<Chrome<'a>>,
) -> Result<impl Iterator<Item = Polygon> + use<'a>, Unsupported> {
    if chrome.is_some_and(|chrome| chrome.normals.len() < model.vertices().len()) {
        return Err(Unsupported::Retextured);
    }
    if model
        .faces()
        .first()
        .is_some_and(|face| face.flags.contains(FaceFlags::PICTURE))
    {
        return Err(Unsupported::Picture);
    }
    let transform = Transform::new(&scene.view, &placement.matrix);
    let placed: Vec<Placed> = model
        .vertices()
        .iter()
        .map(|point| transform.place(*point))
        .collect();
    let light = scene.light.in_model_space(&placement.matrix);
    let ambient = placement.ambient.wrapping_add(scene.ambient);
    let team = placement.team_colour.map_or(0, |_| model.team_faces());
    let cut = placement
        .cut
        .map(|height| Cut::new(&scene.view, &placement.matrix, height));
    let mut chrome = chrome.map(|chrome| Cache::new(chrome, placement.matrix));
    Ok(model
        .faces()
        .iter()
        .enumerate()
        .rev()
        .flat_map(move |(index, face)| {
            let covered = chrome.as_mut().is_some_and(Cache::covers_next);
            let colour = placement
                .team_colour
                .filter(|_| index < team)
                .unwrap_or(face.colour);
            let lit = Lit {
                light,
                ambient,
                colour,
            };
            let whole = polygon(face, model.flag_mask(), placement, &placed, lit).map(|mut polygon| {
                if let Paint::Colour(painted) = &mut polygon.paint
                    && index < team
                {
                    *painted = colour;
                }
                if let Some(chrome) = chrome.as_mut().filter(|_| covered) {
                    let (page, texels) = chrome.paint(face);
                    polygon.paint = Paint::Texture { page, texels };
                    polygon.flags |= FaceFlags::COLOURED | FaceFlags::NO_LIGHT;
                    polygon.shade_row = placement.first_shade_row.wrapping_add(chrome::SHADE_ROWS_ON);
                }
                polygon
            });
            let pieces = match (whole, &cut) {
                (None, _) => [None; cut::MOST_PIECES],
                (Some(whole), None) => [Some(whole), None, None],
                (Some(whole), Some(cut)) => cut.pieces(whole, face, model.vertices(), &placed),
            };
            pieces.into_iter().flatten()
        }))
}

/// What the light makes of a face: the light in the model's space, the ambient level and the
/// face's colour byte as it stands once the team colour is written.
#[derive(Clone, Copy)]
struct Lit {
    light: ModelLight,
    ambient: u8,
    colour: u8,
}

/// The polygon of one face, or `None` when the face is turned away. A polygon whose flags
/// have [`FaceFlags::NO_LIGHT`] takes no light ([`Placement::colour_shades`]).
fn polygon(
    face: &Face,
    mask: FaceFlags,
    placement: &Placement,
    placed: &[Placed],
    lit: Lit,
) -> Option<Polygon> {
    let mut corners = [Placed::default(); Face::MAX_CORNERS];
    for (corner, Corner { vertex, .. }) in corners.iter_mut().zip(face.corners()) {
        *corner = placed[usize::from(*vertex)];
    }
    let [a, b, c, _] = corners.map(|corner| corner.vertex);
    if !faces_viewer(a, b, c) {
        return None;
    }
    let flags = (face.flags & mask) | placement.flags;
    let shade_row = if !flags.contains(FaceFlags::NO_LIGHT) {
        let [.., level] = lit.light.level(face.normal, lit.ambient).to_be_bytes();
        placement.first_shade_row.wrapping_add(level)
    } else if placement.colour_shades {
        lit.colour
    } else {
        placement.first_shade_row.wrapping_add(chrome::SHADE_ROWS_ON)
    };
    Some(Polygon {
        key: key(face.sides(), &corners[..face.sides().count()]),
        shade_row,
        flags,
        sides: face.sides(),
        vertices: corners.map(|corner| corner.vertex),
        paint: paint(flags, face, placement.first_page),
        depth: Depth::Face(plane(&corners[..face.sides().count()])),
    })
}
