//! The arithmetic of the panel's gauges and slider, and the records copied into the panel's
//! picture.

/// The float, about 1 / 26,214,400, that the original scales the slider by.
const SLIDER_SCALE: f32 = 3.814_697_2e-8;

/// 2 to the power of −16.
const SIXTEENTH: f32 = 1.0 / 65_536.0;

/// A float rounded to the nearest whole number, a half to the even one.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the rounded value is held to the 32-bit range as the routine's result is"
)]
pub(super) fn nearest(value: f32) -> i64 {
    value.round_ties_even() as i64
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the routines take their values to single-precision floats"
)]
pub(super) fn float(value: i64) -> f32 {
    value as f32
}

/// The whole part of `value` over 65,536, toward 0.
pub(super) fn whole(value: i64) -> i64 {
    if value < 0 { -((-value) >> 16) } else { value >> 16 }
}

/// The scale the hopper's and the carrier's gauges share, with v the `value` and m the
/// `most`: the rows from the top of a gauge of `height` rows to the top of its fill, about
/// `height` × (1 − v / m). `height` when v is below 1, and
/// negative for a v above m.
#[must_use]
pub(super) fn offset(height: i32, value: i32, most: i32) -> i32 {
    if value < 1 || most == 0 {
        return height;
    }
    let share = nearest(float(i64::from(value) * 65_536) / float(i64::from(most) * 65_536) * 65_536.0);
    let t = nearest(float(i64::from(height) * 65_536) * float(share) * SIXTEENTH);
    let fill = i32::try_from(whole(t)).unwrap_or(0);
    height - fill
}

/// The slider's place for a progress of `value` on a bar `width` pixels wide:
/// about `width` × `value` / 400.
#[must_use]
pub(super) fn slider(width: i32, value: i32) -> i32 {
    let a = nearest(float(i64::from(width) * 65_536) * SLIDER_SCALE * 65_536.0);
    let t = nearest(float(a) * float(i64::from(value) * 65_536) * SIXTEENTH);
    i32::try_from(whole(t)).unwrap_or(0)
}

/// The rows of the stock gauge filled for `stock` on a gauge of `height` rows:
/// stock × height / 20, the stock as an unsigned 16-bit value, held to `height`.
#[must_use]
pub(super) fn stock_fill(height: i32, stock: u16) -> i32 {
    (i32::from(stock) * height / 20).min(height)
}

/// A gauge's record for copying into the panel's picture: a place in the panel's picture
/// and the first pixel to show, an offset into frame 0 of item `item`, read in rows of the
/// place's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(super) struct Record {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) w: i32,
    pub(super) h: i32,
    /// The item whose frame 0 is shown and the first pixel's place in it, or `None` for
    /// a record with no pixels.
    pub(super) source: Option<(u8, i32)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_the_height_less_the_share_of_it_the_value_fills() {
        assert_eq!(offset(175, 0, 6_144), 175, "below 1 the whole height");
        assert_eq!(offset(175, 6_144, 6_144), 0);
        assert_eq!(offset(175, 3_072, 6_144), 88, "87.5 filled, toward 0");
        assert_eq!(offset(175, 1_024, 1_024), 0);
        assert!(offset(175, 2_048, 1_024) < 0, "a value past the most");
    }

    #[test]
    fn the_slider_moves_about_its_width_over_400_for_each_unit() {
        assert_eq!(slider(128, 0), 0);
        assert_eq!(slider(128, 200), 64);
        assert_eq!(slider(128, 400), 128);
        assert_eq!(slider(128, 3), 0, "0.96, cut toward 0");
    }

    #[test]
    fn the_stock_fills_a_twentieth_of_the_gauge_a_unit_up_to_the_whole() {
        assert_eq!(stock_fill(200, 0), 0);
        assert_eq!(stock_fill(200, 3), 30);
        assert_eq!(stock_fill(200, 25), 200);
    }
}
