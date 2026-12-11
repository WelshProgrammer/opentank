//! The 8-bit surface polygons are drawn on.

use crate::polygon::Vertex;

/// A picture of one palette index a pixel. The fills count rows upwards from the bottom, as
/// the original's row table does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Surface {
    width: u16,
    height: u16,
    pixels: Vec<u8>,
}

impl Surface {
    /// The width of the surface the game draws its models on.
    pub const GAME_WIDTH: u16 = 736;

    /// The height of the surface the game draws its models on.
    pub const GAME_HEIGHT: u16 = 552;

    /// A surface of `width` by `height` pixels, all of them 0.
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; usize::from(width) * usize::from(height)],
        }
    }

    /// A surface the size of the game's.
    #[must_use]
    pub fn game() -> Self {
        Self::new(Self::GAME_WIDTH, Self::GAME_HEIGHT)
    }

    /// The width in pixels.
    #[must_use]
    pub fn width(&self) -> u16 {
        self.width
    }

    /// The height in pixels.
    #[must_use]
    pub fn height(&self) -> u16 {
        self.height
    }

    /// The pixels in rows from the top.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Sets every pixel to `colour`.
    pub fn clear(&mut self, colour: u8) {
        self.pixels.fill(colour);
    }

    /// The pixels in rows from the top, to write to.
    #[must_use]
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    /// Whether `vertex` is a pixel of the surface.
    pub(crate) fn holds(&self, vertex: Vertex) -> bool {
        u16::try_from(vertex.x).is_ok_and(|x| x < self.width)
            && u16::try_from(vertex.y).is_ok_and(|y| y < self.height)
    }

    /// The row `y` rows above the bottom one, or an empty row when the surface has none there.
    pub(crate) fn row_mut(&mut self, y: i32) -> &mut [u8] {
        let width = usize::from(self.width);
        usize::try_from(y)
            .ok()
            .and_then(|y| usize::from(self.height).checked_sub(y + 1))
            .and_then(|row| self.pixels.get_mut(row * width..(row + 1) * width))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_count_up_from_the_bottom() {
        let mut surface = Surface::new(3, 2);
        surface.row_mut(0)[1] = 7;
        surface.row_mut(1)[2] = 9;
        assert_eq!(surface.pixels(), [0, 0, 9, 0, 7, 0]);
        assert_eq!(surface.row_mut(2), []);
        assert_eq!(surface.row_mut(-1), []);
        surface.clear(4);
        assert_eq!(surface.pixels(), [4; 6]);
        surface.pixels_mut()[3..].copy_from_slice(&[10, 11, 12]);
        assert_eq!(surface.pixels(), [4, 4, 4, 10, 11, 12]);
    }

    #[test]
    fn the_surface_holds_its_own_pixels_only() {
        let surface = Surface::game();
        assert_eq!((surface.width(), surface.height()), (736, 552));
        assert_eq!(surface.pixels().len(), 406_272);
        assert!(surface.holds(Vertex { x: 0, y: 0 }));
        assert!(surface.holds(Vertex { x: 735, y: 551 }));
        assert!(!surface.holds(Vertex { x: 736, y: 0 }));
        assert!(!surface.holds(Vertex { x: 0, y: 552 }));
        assert!(!surface.holds(Vertex { x: -1, y: 5 }));
        assert!(!surface.holds(Vertex { x: 5, y: -1 }));
    }
}
