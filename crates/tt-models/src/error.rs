//! What stops a model or a polygon from being drawn.

use tt_formats::model::FaceFlags;

/// A part of the original's drawing that this crate does not reproduce yet. Nothing is drawn
/// for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unsupported {
    /// The placement asks for a flat picture to be cut at a height. The original cuts the
    /// faces of a model for an object standing in a liquid; what it does to a picture then
    /// is not known.
    #[error("cutting a flat picture at a height")]
    CutAtHeight,
    /// The model is to be re-textured from a table with fewer normals than it has vertices.
    /// The original reads a normal for each vertex of a re-textured face, and for a model that
    /// is not chromed it reads them from no table at all.
    #[error("re-texturing a model with no normal for each of its vertices")]
    Retextured,
    /// The model's first face marks it as a flat picture. No model of the disc is one: a
    /// picture goes onto a list with [`PolygonList::add_picture`](crate::PolygonList::add_picture).
    #[error("a model drawn as a flat picture")]
    Picture,
    /// The polygon's flags pick a fill that reads what the polygon does not hold: the colour of
    /// a polygon with a texture, or the texture of a polygon with a colour. The original fills
    /// it from whatever an earlier polygon left in the record.
    #[error("the fill that polygon flags {} pick", .0.bits())]
    Fill(FaceFlags),
    /// Part of the polygon lies off the surface and no clipping rectangle is set.
    #[error("a polygon partly off the surface, drawn with no clipping rectangle")]
    Clipped,
}

/// Why a polygon was not drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The polygon needs a part of the original that is not reproduced yet.
    #[error("not supported: {0}")]
    Unsupported(#[from] Unsupported),
    /// Every vertex of the polygon has the same y. The original never finishes
    /// looking for a vertex with another.
    #[error("every vertex of the polygon is on row {0}")]
    Level(i16),
    /// A row of the polygon runs past the right-hand edge of the surface. The original's fills
    /// write such a row into whatever follows it in memory.
    #[error("row {row} of the polygon runs to column {end}, past the surface's {width} columns")]
    OffSurface {
        /// The row, counted up from the bottom of the surface.
        row: i16,
        /// One past the last column the row covers.
        end: u16,
        /// The width of the surface.
        width: u16,
    },
    /// A fill reads a row past the last row of the shade array, where the original reads
    /// whatever follows the array in memory. The row is the polygon's shade row when the array
    /// is table A, and the colour being drawn when it is table B.
    #[error("row {0} is past the shade array's 224 rows")]
    ShadeRow(u8),
    /// The polygon's flags name a table past the last. The original has five addresses and
    /// takes whatever follows them in memory as a sixth.
    #[error("table {number} of {count}")]
    Table {
        /// The number the flags name, counted from 0.
        number: u16,
        /// How many tables there are.
        count: usize,
    },
    /// The polygon names a texture page the painter was not given.
    #[error("texture page {page} of {count}")]
    Page {
        /// The page the polygon names.
        page: u16,
        /// How many pages the painter has.
        count: usize,
    },
}
