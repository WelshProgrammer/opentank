//! The 3D models of Tanktics as `tanktics.exe` draws them: a model placed in the world becomes
//! polygons on a list, the list is sorted by depth, and each polygon is filled on an 8-bit
//! surface through the shade tables.
//!
//! [`Turn::matrix`] builds the product of the three turns of an object and [`view`] the matrix
//! of the view. [`PolygonList::add`] makes polygons of a model, [`PolygonList::sort`] sorts them
//! by depth and [`Painter::draw`] fills them with its plain, textured and see-through fills.
//! [`PolygonList::add_picture`] puts a flat picture on a list and the painter copies it to the
//! surface.
//! [`PolygonList::add_square`] takes a model of one face made outside a model file, as a
//! shadow's is, and [`PolygonList::push`] a polygon made whole, as a liquid's pieces are.
//! [`Painter::draw_tested`] fills a polygon against a [`Depths`] surface, which the original
//! does not have.
//! The parts of the original that have not been worked out are refused with an
//! [`Unsupported`] value and draw nothing.

#![forbid(unsafe_code)]

mod build;
mod chrome;
mod clip;
mod depth;
mod error;
mod fill;
mod flat;
mod ink;
mod light;
mod list;
mod paint;
mod polygon;
mod shade;
mod surface;
#[cfg(test)]
mod testutil;
mod view;

pub use build::{Placement, Scene, Square};
pub use chrome::{Chrome, chrome_texel};
pub use clip::Clip;
pub use depth::{Depth, Depths, Plane};
pub use error::{Error, Unsupported};
pub use light::Light;
pub use list::{ListNumber, PolygonList};
pub use paint::Painter;
pub use polygon::{Corners, Paint, Polygon, Texel, Vertex};
pub use shade::ShadeArray;
pub use surface::Surface;
pub use tt_maths::cosine_heading;
pub use tt_maths::{Matrix, float_term, turn_about_y};
pub use tt_maths::{Turn, TurnOrder};
pub use view::{Eye, view};
