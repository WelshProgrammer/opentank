//! The numbers of the panel's items.
#![allow(
    dead_code,
    reason = "the items nothing draws or reads are named here all the same"
)]

use std::ops::RangeInclusive;

/// The group buttons, one for each group of the panel (items 0 to 5).
pub(super) const GROUP_BUTTONS: RangeInclusive<u8> = 0..=5;
/// The carrier's background while it holds nothing (item 6).
pub(super) const CARRIER_EMPTY: u8 = 6;
/// The `WINS` banner, 320 by 52, flagged so it is never drawn (item 10).
pub(super) const WIN_BANNER: u8 = 10;
/// The `LOSE` banner, 320 by 52, flagged so it is never drawn (item 11).
pub(super) const LOSE_BANNER: u8 = 11;
/// The picture window's button (item 12).
pub(super) const WINDOW_BUTTON: u8 = 12;
/// The picture window (item 13).
pub(super) const WINDOW: u8 = 13;
/// The carrier's background while it holds something (item 15).
pub(super) const CARRIER_HELD: u8 = 15;
/// The carrier's fill while it holds something (item 17).
pub(super) const CARRIER_FILL: u8 = 17;
/// The carrier's marker (item 18).
pub(super) const CARRIER_MARK: u8 = 18;
/// The carrier's fill while it holds nothing (item 19).
pub(super) const CARRIER_EMPTY_FILL: u8 = 19;
/// The strength bars (item 23).
pub(super) const BARS: u8 = 23;
/// The larger `BUTA` items, item 24 + k showing frame 1 while allied with colour k. Nothing
/// reaches them (items 24 to 27).
pub(super) const ALLY_LIGHTS: RangeInclusive<u8> = 24..=27;
/// The hopper's background (item 45).
pub(super) const HOPPER_BACK: u8 = 45;
/// The hopper's fill (item 46).
pub(super) const HOPPER_FILL: u8 = 46;
/// The hopper's marker (item 47).
pub(super) const HOPPER_MARK: u8 = 47;
/// The part-o-matic slider's background (item 49).
pub(super) const SLIDER_BACK: u8 = 49;
/// The part-o-matic slider's fill (item 50).
pub(super) const SLIDER_FILL: u8 = 50;
/// The part-o-matic slider's marker (item 51).
pub(super) const SLIDER_MARK: u8 = 51;
/// The `BUTA` buttons, item 52 + n flipping the alliance with player colour n and showing
/// frame 2 while allied. The routine that runs them has no caller, so they never change,
/// but the group buttons' reset still treats them as buttons (items 52 to 55).
pub(super) const ALLY_BUTTONS: RangeInclusive<u8> = 52..=55;
/// The stock gauge's fill (item 56).
pub(super) const STOCK_FILL: u8 = 56;
/// The stock gauge's background (item 57).
pub(super) const STOCK_BACK: u8 = 57;
