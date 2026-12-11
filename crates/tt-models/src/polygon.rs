//! A polygon as the original leaves it on a list.

use tt_formats::model::{Face, FaceFlags, Sides};
use tt_formats::pictures::Rectangle;

use crate::depth::Depth;

/// A corner of a polygon on the surface. `y` counts up from the surface's bottom row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Vertex {
    /// The column.
    pub x: i16,
    /// The row, counted up from the bottom of the surface.
    pub y: i16,
}

/// A place on a texture page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Texel {
    /// The column of the page.
    pub u: u8,
    /// The row of the page.
    pub v: u8,
}

/// What a polygon is filled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paint {
    /// One palette index for the whole polygon.
    Colour(u8),
    /// A texture page, with the place on it of each corner in the order of the vertices.
    Texture {
        /// The page.
        page: u16,
        /// The place of each corner. A triangle leaves the fourth at zero.
        texels: [Texel; Face::MAX_CORNERS],
    },
}

/// The corners of a polygon made outside a model, each with its place on a texture page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Corners {
    /// A triangle.
    Three([(Vertex, Texel); 3]),
    /// A four-sided polygon.
    Four([(Vertex, Texel); 4]),
}

/// One polygon of a list.
///
/// The original's 33-byte record keeps whatever it held before in the fields a polygon does
/// not use. This one holds a colour or a page with texture coordinates, never both.
///
/// A record with [`FaceFlags::PICTURE`] is a flat picture and uses the fields another way, as
/// the original does: its first vertex is the middle of the picture, and its first two
/// texture coordinates are the first column and row and the last column and row of a
/// rectangle of its page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Polygon {
    pub(crate) key: i32,
    pub(crate) shade_row: u8,
    pub(crate) flags: FaceFlags,
    pub(crate) sides: Sides,
    pub(crate) vertices: [Vertex; Face::MAX_CORNERS],
    pub(crate) paint: Paint,
    pub(crate) depth: Depth,
}

impl Polygon {
    /// A textured polygon of three or four corners that is no model's face, with `flags` as
    /// they stand: `corners` gives each corner's place on the surface and on page `page`.
    #[must_use]
    pub fn textured(key: i32, shade_row: u8, flags: FaceFlags, page: u16, corners: &Corners) -> Self {
        let mut vertices = [Vertex::default(); Face::MAX_CORNERS];
        let mut texels = [Texel::default(); Face::MAX_CORNERS];
        let (sides, corners): (Sides, &[(Vertex, Texel)]) = match corners {
            Corners::Three(corners) => (Sides::Three, corners),
            Corners::Four(corners) => (Sides::Four, corners),
        };
        for ((vertex, texel), corner) in vertices.iter_mut().zip(&mut texels).zip(corners) {
            (*vertex, *texel) = *corner;
        }
        Self {
            key,
            shade_row,
            flags,
            sides,
            vertices,
            paint: Paint::Texture { page, texels },
            depth: Depth::Key,
        }
    }

    /// A triangle of one colour that is no model's face, with `flags` as they stand, as the
    /// original puts one on [`ListNumber::Sorted`](crate::ListNumber::Sorted).
    #[must_use]
    pub fn coloured(key: i32, shade_row: u8, flags: FaceFlags, colour: u8, corners: [Vertex; 3]) -> Self {
        let [a, b, c] = corners;
        Self {
            key,
            shade_row,
            flags,
            sides: Sides::Three,
            vertices: [a, b, c, Vertex::default()],
            paint: Paint::Colour(colour),
            depth: Depth::Key,
        }
    }

    /// A flat picture that is no picture model's, with `flags` as they stand, as the original
    /// makes one for a marker: its middle at `middle` on the surface, showing
    /// `rectangle` of page `page`. `flags` are to hold [`FaceFlags::PICTURE`]. The shade row is
    /// 0, where the original's record keeps the row it held before.
    #[must_use]
    pub fn picture(key: i32, flags: FaceFlags, page: u16, middle: Vertex, rectangle: Rectangle) -> Self {
        let mut vertices = [Vertex::default(); Face::MAX_CORNERS];
        vertices[0] = middle;
        let mut texels = [Texel::default(); Face::MAX_CORNERS];
        texels[0] = Texel {
            u: rectangle.u0,
            v: rectangle.v0,
        };
        texels[1] = Texel {
            u: rectangle.u1,
            v: rectangle.v1,
        };
        Self {
            key,
            shade_row: 0,
            flags,
            sides: Sides::Four,
            vertices,
            paint: Paint::Texture { page, texels },
            depth: Depth::Key,
        }
    }

    /// The depth key the list is sorted by. A higher key is nearer the viewer.
    #[must_use]
    pub fn key(&self) -> i32 {
        self.key
    }

    /// The row of the shade array the polygon is drawn through.
    #[must_use]
    pub fn shade_row(&self) -> u8 {
        self.shade_row
    }

    /// The flags: the face's, masked by the model and joined with the placement's.
    #[must_use]
    pub fn flags(&self) -> FaceFlags {
        self.flags
    }

    /// The corners on the surface, three or four of them.
    #[must_use]
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices[..self.sides.count()]
    }

    /// What the polygon is filled with.
    #[must_use]
    pub fn paint(&self) -> Paint {
        self.paint
    }

    /// Whether the depth order writes the polygon's depth where it draws: a model face whose
    /// fill does not read what is under its pixels. See-through faces, shadows, pictures and
    /// polygons made outside a model are tested and write nothing.
    #[must_use]
    pub fn writes_depth(&self) -> bool {
        matches!(self.depth, Depth::Face(_)) && crate::paint::is_solid(self.flags)
    }

    /// How the polygon meets the depth surface of the depth order.
    #[must_use]
    pub fn depth(&self) -> Depth {
        self.depth
    }

    /// The same polygon `across` columns right and `up` rows up the surface, with its plane
    /// moved with it, as on a surface whose picture lies that far right and up. A flat
    /// picture's middle moves.
    #[must_use]
    pub fn moved(&self, across: i16, up: i16) -> Self {
        let mut moved = *self;
        for vertex in &mut moved.vertices {
            vertex.x = vertex.x.wrapping_add(across);
            vertex.y = vertex.y.wrapping_add(up);
        }
        moved.depth = match self.depth {
            Depth::Key => Depth::Key,
            Depth::Plane(plane) => Depth::Plane(plane.moved(across, up)),
            Depth::Face(plane) => Depth::Face(plane.moved(across, up)),
        };
        moved
    }
}
