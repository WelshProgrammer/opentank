//! The local seat: one player's machine, kept apart from the simulation. The key queue and the
//! input record, the crane's steering, the chosen tanks, the speech queue, the calls to the
//! panel and the view test belong to the player at this machine; a step takes what they make
//! as values.

pub mod input;
pub mod keys;
pub mod panel;
pub mod selection;
pub mod speech;
pub mod steer;
pub mod view;
