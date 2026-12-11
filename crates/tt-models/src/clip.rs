//! The clipping rectangle polygons are cut to.

/// A rectangle of the surface that polygons are cut to: columns `x0` to `x1` and rows `y0` to
/// `y1`, both ends included. Rows count up from the bottom of the surface, as a vertex's `y`
/// does. A rectangle whose first column or row is past its last holds no pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Clip {
    /// The first column.
    pub x0: i16,
    /// The first row.
    pub y0: i16,
    /// The last column.
    pub x1: i16,
    /// The last row.
    pub y1: i16,
}
