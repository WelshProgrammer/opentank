//! Where a picture goes in a window's output, and which point of the picture a point of the
//! output shows.

#[cfg(test)]
mod tests;

/// How a picture is scaled to its window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scaling {
    /// By the largest whole factor that fits, each pixel a sharp square, with black bars round
    /// what is left. An output smaller than the picture shows it shrunk to fit.
    #[default]
    Integer,
    /// As large as fits with the picture's shape kept, filtered between pixels.
    Smooth,
}

impl Scaling {
    /// The scaling a settings file names: `integer` or `smooth`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "integer" => Some(Self::Integer),
            "smooth" => Some(Self::Smooth),
            _ => None,
        }
    }

    /// The name a settings file gives the scaling.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Integer => "integer",
            Self::Smooth => "smooth",
        }
    }
}

/// How a window shows its picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    /// How many window units a pixel of the picture takes across and down when the window
    /// opens, from 1 up.
    pub scale: u32,
    /// Whether the window fills the screen, without a border, at the desktop's resolution.
    pub full_screen: bool,
    /// How the picture is scaled to the window.
    pub scaling: Scaling,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            scale: 2,
            full_screen: false,
            scaling: Scaling::Integer,
        }
    }
}

/// The place of the picture in a window's output, in output pixels from its top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// The picture's left edge.
    pub x: f32,
    /// The picture's top edge.
    pub y: f32,
    /// The picture's width.
    pub width: f32,
    /// The picture's height.
    pub height: f32,
    /// The picture's own size, in its pixels.
    picture: (f32, f32),
}

impl Fit {
    /// Where a picture of `picture` pixels goes in an output of `output` pixels, scaled by
    /// `scaling` and centred, its edges on whole output pixels.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "window and picture sizes are far below 2 to the 24"
    )]
    pub fn of(output: (u32, u32), picture: (u32, u32), scaling: Scaling) -> Self {
        let (output_width, output_height) = (output.0 as f32, output.1 as f32);
        let (picture_width, picture_height) = (picture.0.max(1) as f32, picture.1.max(1) as f32);
        let fraction = (output_width / picture_width).min(output_height / picture_height);
        let factor = match scaling {
            Scaling::Integer if fraction >= 1.0 => fraction.floor(),
            Scaling::Integer | Scaling::Smooth => fraction,
        };
        let (width, height) = (picture_width * factor, picture_height * factor);
        Self {
            x: ((output_width - width) / 2.0).floor(),
            y: ((output_height - height) / 2.0).floor(),
            width,
            height,
            picture: (picture_width, picture_height),
        }
    }

    /// The point of the picture, in its own pixels, that output point (`x`, `y`) shows. A
    /// point on a bar is off the picture: below 0 or past its size.
    #[must_use]
    pub fn picture_point(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            (x - self.x) * self.picture.0 / self.width,
            (y - self.y) * self.picture.1 / self.height,
        )
    }

    /// The output point that shows point (`x`, `y`) of the picture, in its own pixels.
    #[must_use]
    pub fn output_point(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            self.x + x * self.width / self.picture.0,
            self.y + y * self.height / self.picture.1,
        )
    }
}

/// The largest scale from 1 up to `asked` at which a picture of `picture` pixels fits within
/// `room`, or 1 when even that does not fit.
#[must_use]
pub fn fitting_scale(asked: u32, picture: (u32, u32), room: (u32, u32)) -> u32 {
    let most = |room: u32, side: u32| room.checked_div(side).unwrap_or(u32::MAX);
    asked
        .min(most(room.0, picture.0))
        .min(most(room.1, picture.1))
        .max(1)
}
