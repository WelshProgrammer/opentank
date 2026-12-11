//! Where a flat picture goes on the surface: the place of its middle, from a position on the
//! map.

use tt_formats::level::Position;
pub use tt_map::map_pixel;
use tt_map::{Map, ScreenPoint};
use tt_models::{Surface, Vertex};

use crate::picture;

/// Where the original puts the middle of a flat picture at `position`, with the view at
/// `view`: the position's map pixel less the view position, plus the picture's first column
/// and row, with the row then counted up from one past the bottom of the game's surface.
#[must_use]
pub fn middle(position: Position, map: &Map, view: ScreenPoint) -> Vertex {
    let pixel = map_pixel(position, map.height());
    let column = pixel.x.wrapping_sub(view.x).wrapping_add_unsigned(picture::LEFT);
    let row = pixel.y.wrapping_sub(view.y).wrapping_add_unsigned(picture::TOP);
    Vertex {
        x: column,
        y: Surface::GAME_HEIGHT.cast_signed().wrapping_sub(row),
    }
}

#[cfg(test)]
mod tests {
    use tt_formats::Fixed;
    use tt_formats::level::Terrain;

    use super::*;

    const ONE: i32 = Fixed::ONE.0;

    #[test]
    fn the_middle_is_the_map_pixel_from_the_pictures_corner_with_rows_from_the_bottom() {
        let points = vec![0; 81];
        let map = Map::plain(&Terrain::new(9, 9, &points, [0, 2, 4, 8, 14]).unwrap()).unwrap();
        let view = ScreenPoint {
            x: 192 - 320,
            y: 282 - 240,
        };
        let at = middle([4 * ONE, 0, 4 * ONE].map(Fixed), &map, view);
        assert_eq!(at, Vertex { x: 368, y: 552 - 276 });
        let moved = ScreenPoint {
            x: view.x + 5,
            y: view.y - 7,
        };
        let at = middle([4 * ONE, 0, 4 * ONE].map(Fixed), &map, moved);
        assert_eq!(at, Vertex { x: 363, y: 552 - 283 });
    }
}
