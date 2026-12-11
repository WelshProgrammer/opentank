//! The arithmetic of `tanktics.exe` that the simulation and the drawing share: its float
//! roundings, vectors and angles in 16.16, matrices, an object's turn and the headings read
//! from the inverse trig tables.
//!
//! The floats here keep to the IEEE basic operations (add, subtract, multiply, divide and
//! the conversions), which give the same bits on every machine that rounds them as the
//! standard says.

#![forbid(unsafe_code)]

mod angle;
mod float;
mod heading;
mod matrix;
mod turn;
mod vector;

pub use angle::{NO_ANGLE, TurnUnits, angle_between, angle_of, angle_of_cosine, whole_degrees};
pub use float::{
    float_ratio, float_term, float_term_by_single, float_term_of_singles, rounded, single, truncated,
};
pub use heading::{BeforeTables, NO_HEADING, arccosine, arcsine_heading, cosine_heading, heading};
pub use matrix::{Matrix, factor, turn_about_y};
pub use tt_formats::level::TurnOrder;
pub use turn::Turn;
pub use vector::{cross, dot, length, length_2d, over, root, unit};
