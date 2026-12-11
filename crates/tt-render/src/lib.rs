//! Drawing a Tanktics level as `tanktics.exe` does: the ground of the map goes onto the drawing
//! surface a square at a time, and a part of the surface is the picture that reaches the
//! screen.
//!
//! [`draw_ground`] is the original's map loop and [`draw_square`] the routine it calls for
//! each square. The surface is the one the models are drawn on. [`Frame::draw`]
//! puts a whole frame together: the ground, then the liquids from the level's
//! [`LiquidPage`], the shadows and the models of a world's objects, seen from the [`eye`] of
//! the view, with the flat pictures of its terrain sprites, each about its [`middle`], and
//! the strips of the bolts its projectiles made.
//! [`TexturePages`] numbers the texture pages of the sets a level loads as the original
//! does.

#![forbid(unsafe_code)]

mod bolt;
mod eye;
mod flat;
mod frame;
mod ground;
mod liquid;
mod marker;
mod messages;
mod overlay;
mod pages;
mod panel;
pub mod picture;
mod shadow;
mod team;
mod text;
pub mod zoom;

pub use eye::{eye, listener};
pub use flat::{map_pixel, middle};
pub use frame::{Art, Drawn, Frame, Order, Shading, Shapes};
pub use ground::{draw_ground, draw_square};
pub use liquid::{Error as LiquidPageError, LiquidPage};
pub use messages::{Line, Messages};
pub use overlay::{Error as OverlayError, Overlay, Prompting};
pub use pages::{TexturePages, sets_in_use};
pub use panel::Panel;
pub use picture::Layout;
pub use team::PlayerColours;
