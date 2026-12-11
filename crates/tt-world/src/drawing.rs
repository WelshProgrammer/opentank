//! The [`FaceFlags`](tt_formats::model::FaceFlags) some routines add to every polygon an
//! instance draws. All but [`CUT_OUT`] pick a light table of chunk 17 for the see-through fill,
//! and the ones named `_LIT` are also [`SHADED`](tt_formats::model::FaceFlags::SHADED).

/// [`KEYED`](tt_formats::model::FaceFlags::KEYED) alone: a flat face draws with the plain fill
/// and a textured face with a see-through fill whose texel 0 lets the background show.
pub const CUT_OUT: u16 = 4;

/// Light table 1, a thin wash of about 0.23 of the source over 0.77 of what is behind,
/// shaded.
pub const WASH_LIT: u16 = 8_201;
/// Light table 2, which adds the source: about what is behind plus 1.46 times the source.
pub const BRIGHT: u16 = 16_392;
/// [`BRIGHT`], shaded.
pub const BRIGHT_LIT: u16 = 16_393;
/// Light table 3, which adds about half the source.
pub const GLOW: u16 = 24_584;
/// [`GLOW`], shaded.
pub const GLOW_LIT: u16 = 24_585;
/// Light table 4, which takes light away, shaded.
pub const DARKEN_LIT: u16 = 32_777;
