//! The UI scale: how many pixels of the window's output a pixel of a level's picture takes,
//! which sets how large a picture the level draws.

use tt_render::Layout;

/// The pixels of the window's output a pixel of a level's picture takes across and down.
///
/// The level draws a picture the output's size divided by the scale, never smaller than
/// the original's 640 by 480 ([`Layout::new`]), and the window then scales that picture to
/// fit as it scales any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiScale {
    /// The largest whole scale that keeps the picture at least 640 by 480.
    #[default]
    Auto,
    /// This many output pixels, from 1 up.
    Whole(u32),
}

impl UiScale {
    /// The name the settings file gives the automatic scale.
    pub const AUTO: &str = "auto";

    /// The scale a settings file holds: `"auto"`, or a whole number from 1 up.
    #[must_use]
    pub fn of_setting(item: &toml_edit::Item) -> Option<Self> {
        if item.as_str() == Some(Self::AUTO) {
            return Some(Self::Auto);
        }
        item.as_integer()
            .and_then(|value| u32::try_from(value).ok())
            .filter(|value| *value >= 1)
            .map(Self::Whole)
    }

    /// The scale taken for an output of `output` pixels: the whole number asked for, or
    /// for [`UiScale::Auto`] the largest at which the output holds 640 by 480, and 1 for
    /// an output smaller than that.
    #[must_use]
    pub fn taken(self, output: (u32, u32)) -> u32 {
        match self {
            Self::Whole(scale) => scale.max(1),
            Self::Auto => largest(output),
        }
    }

    /// The picture a level draws in an output of `output` pixels.
    #[must_use]
    pub fn layout(self, output: (u32, u32)) -> Layout {
        let scale = self.taken(output);
        Layout::new(output.0 / scale, output.1 / scale)
    }
}

/// The largest whole scale at which an output of `output` pixels holds 640 by 480, and 1
/// for an output smaller than that.
#[must_use]
pub fn largest(output: (u32, u32)) -> u32 {
    let (width, height) = (
        u32::from(tt_render::picture::WIDTH),
        u32::from(tt_render::picture::HEIGHT),
    );
    (output.0 / width).min(output.1 / height).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(layout: Layout) -> (u16, u16) {
        (layout.width(), layout.height())
    }

    #[test]
    fn the_automatic_scale_is_the_largest_that_keeps_640_by_480() {
        assert_eq!(UiScale::Auto.taken((1_920, 1_080)), 2);
        assert_eq!(sides(UiScale::Auto.layout((1_920, 1_080))), (960, 540));
        assert_eq!(sides(UiScale::Auto.layout((1_280, 960))), (640, 480));
        assert_eq!(sides(UiScale::Auto.layout((3_840, 2_160))), (960, 540));
        assert_eq!(UiScale::Auto.taken((600, 400)), 1);
        assert_eq!(sides(UiScale::Auto.layout((600, 400))), (640, 480));
    }

    #[test]
    fn a_whole_scale_divides_the_output_down_to_640_by_480_at_the_least() {
        assert_eq!(sides(UiScale::Whole(1).layout((1_920, 1_080))), (1_920, 1_080));
        assert_eq!(sides(UiScale::Whole(3).layout((1_920, 1_080))), (640, 480));
        assert_eq!(sides(UiScale::Whole(2).layout((1_921, 1_081))), (960, 540));
    }

    #[test]
    fn the_setting_is_auto_or_a_whole_number_from_1() {
        let item = |text: &str| text.parse::<toml_edit::DocumentMut>().unwrap()["k"].clone();
        assert_eq!(UiScale::of_setting(&item("k = \"auto\"")), Some(UiScale::Auto));
        assert_eq!(UiScale::of_setting(&item("k = 3")), Some(UiScale::Whole(3)));
        assert_eq!(UiScale::of_setting(&item("k = 0")), None);
        assert_eq!(UiScale::of_setting(&item("k = \"big\"")), None);
        assert_eq!(UiScale::of_setting(&item("k = 1.5")), None);
    }
}
