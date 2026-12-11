//! The zoom of a level's map view: how much of the map it shows, from the original's framing
//! out to a limit, in quarters, turned by the mouse's wheel and put back by Z.

/// Quarters in the original's framing, a zoom of 1.
const ONE: u8 = 4;

/// How far out the wheel may zoom, in quarters: from 4, a zoom of 1, to 12, a zoom of 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomLimit(u8);

impl Default for ZoomLimit {
    fn default() -> Self {
        Self(2 * ONE)
    }
}

impl ZoomLimit {
    /// The fewest and the most quarters a limit takes.
    const LEAST: u8 = ONE;
    const MOST: u8 = 3 * ONE;

    /// Every limit, from the least.
    pub fn all() -> impl Iterator<Item = Self> {
        (Self::LEAST..=Self::MOST).map(Self)
    }

    /// The limit a settings file holds: a number from 1 to 3 in steps of 0.25, whole or not.
    #[must_use]
    pub fn of_setting(item: &toml_edit::Item) -> Option<Self> {
        let value = item.as_float().or_else(|| {
            item.as_integer()
                .and_then(|value| i32::try_from(value).ok())
                .map(f64::from)
        })?;
        let quarters = value * f64::from(ONE);
        Self::all().find(|limit| (f64::from(limit.0) - quarters).abs() < 1e-9)
    }

    /// The value the settings file is given: a whole number for a whole limit.
    #[must_use]
    pub fn value(self) -> toml_edit::Value {
        if self.0.is_multiple_of(ONE) {
            toml_edit::Value::from(i64::from(self.0 / ONE))
        } else {
            toml_edit::Value::from(f64::from(self.0) / f64::from(ONE))
        }
    }

    /// The limit as the options screen shows it: "1", "1.25" and on to "3".
    #[must_use]
    pub fn name(self) -> String {
        match self.0 % ONE {
            0 => format!("{}", self.0 / ONE),
            2 => format!("{}.5", self.0 / ONE),
            part => format!("{}.{}", self.0 / ONE, u32::from(part) * 25),
        }
    }

    /// The limit in quarters.
    #[must_use]
    pub fn quarters(self) -> u8 {
        self.0
    }
}

/// The zoom of a level's map view, which starts at 1 with each level and is never saved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Zoom {
    /// Quarters out past the original's framing.
    out: u8,
    /// The part of a notch the wheel has turned that no step of the zoom has taken.
    turned: f32,
}

impl Zoom {
    /// The zoom in quarters: 4 at the original's framing.
    #[must_use]
    pub fn quarters(self) -> u8 {
        ONE + self.out
    }

    /// The wheel turned `notches`: a quarter in for each whole notch away from the user and
    /// a quarter out for each toward, held between 1 and `limit`. A part of a notch waits for
    /// the next turn.
    pub fn turn(&mut self, notches: f32, limit: ZoomLimit) {
        self.turned += notches;
        let whole = self.turned.trunc();
        self.turned -= whole;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the notches are held within the quarters a zoom takes first"
        )]
        let steps = whole.clamp(-16.0, 16.0) as i8;
        let out = i16::from(self.out) - i16::from(steps);
        self.out = u8::try_from(out.clamp(0, i16::from(limit.quarters() - ONE))).unwrap_or(0);
    }

    /// Z: back to the original's framing.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The zoom held to `limit`, as when the limit is lowered.
    pub fn hold(&mut self, limit: ZoomLimit) {
        self.out = self.out.min(limit.quarters() - ONE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(text: &str) -> toml_edit::Item {
        text.parse::<toml_edit::DocumentMut>().unwrap()["k"].clone()
    }

    #[test]
    fn a_limit_is_1_to_3_in_quarters_whole_or_not() {
        assert_eq!(ZoomLimit::of_setting(&item("k = 2")), Some(ZoomLimit(8)));
        assert_eq!(ZoomLimit::of_setting(&item("k = 1.25")), Some(ZoomLimit(5)));
        assert_eq!(ZoomLimit::of_setting(&item("k = 3.0")), Some(ZoomLimit(12)));
        for bad in ["k = 0.75", "k = 3.25", "k = 1.1", "k = \"2\"", "k = 4"] {
            assert_eq!(ZoomLimit::of_setting(&item(bad)), None, "{bad}");
        }
        let names: Vec<String> = ZoomLimit::all().map(ZoomLimit::name).collect();
        assert_eq!(
            names,
            ["1", "1.25", "1.5", "1.75", "2", "2.25", "2.5", "2.75", "3"]
        );
        assert_eq!(ZoomLimit(8).value().as_integer(), Some(2));
        assert_eq!(ZoomLimit(7).value().as_float(), Some(1.75));
    }

    #[test]
    fn the_wheel_zooms_by_quarters_within_the_limit() {
        let limit = ZoomLimit(6);
        let mut zoom = Zoom::default();
        zoom.turn(-1.0, limit);
        assert_eq!(zoom.quarters(), 5);
        zoom.turn(-0.5, limit);
        assert_eq!(zoom.quarters(), 5, "half a notch waits");
        zoom.turn(-0.5, limit);
        assert_eq!(zoom.quarters(), 6);
        zoom.turn(-3.0, limit);
        assert_eq!(zoom.quarters(), 6, "held to the limit");
        zoom.turn(1.0, limit);
        assert_eq!(zoom.quarters(), 5);
        zoom.turn(5.0, limit);
        assert_eq!(zoom.quarters(), 4, "never in past 1");
        zoom.turn(-2.0, limit);
        zoom.hold(ZoomLimit(5));
        assert_eq!(zoom.quarters(), 5);
        zoom.reset();
        assert_eq!(zoom.quarters(), 4);
    }
}
