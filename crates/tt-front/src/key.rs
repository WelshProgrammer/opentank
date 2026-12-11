//! The key codes the front end reads off the key ring: the keyboard's scan codes.

/// Escape (code 1): leaves the options screen and a name being typed, and quits from the
/// main menu.
pub(crate) const ESCAPE: u16 = 1;
pub(crate) const BACKSPACE: u16 = 14;
pub(crate) const ENTER: u16 = 28;
/// N (code 49), the no key.
pub(crate) const NO: u16 = 49;
pub(crate) const SPACE: u16 = 57;
pub(crate) const UP: u16 = 72;
pub(crate) const LEFT: u16 = 75;
pub(crate) const RIGHT: u16 = 77;
pub(crate) const DOWN: u16 = 80;
