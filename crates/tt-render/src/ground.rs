//! The ground of the map: every square that reaches the picture, copied from the tile sets.

#[cfg(test)]
mod tests;

use tt_formats::tiles::{EraTiles, Piece, Span, Square};
use tt_map::{Map, PointRecord, ScreenPoint};
use tt_models::Surface;

use crate::picture::{self, Layout};

/// Where a square's top left corner goes on the surface, as the original works it out: the
/// square's fixed position less the view position, from the picture's first column and row.
fn corner(record: &PointRecord, view: ScreenPoint) -> (i32, i32) {
    let screen = record.screen();
    (
        i32::from(picture::LEFT) + i32::from(screen.x) - i32::from(view.x),
        i32::from(picture::TOP) + i32::from(screen.y) - i32::from(view.y),
    )
}

/// Whether the original's map loop draws a square whose corner is at `column` and `row` of
/// the surface when it is given the whole picture of `layout`: the column is from the
/// surface's first to the picture's last, and the row from the surface's second to the one
/// after the picture's last.
fn in_view(layout: Layout, column: i32, row: i32) -> bool {
    let end_column = i32::from(picture::LEFT) + i32::from(layout.width());
    let last_row = i32::from(picture::TOP) + i32::from(layout.height());
    (0..end_column).contains(&column) && (1..=last_row).contains(&row)
}

/// Copies one row of a piece of the square whose corner is at `column` and `row`, leaving out
/// what falls off the surface.
fn copy(surface: &mut Surface, column: i32, row: i32, span: &Span<'_>) {
    let width = usize::from(surface.width());
    let (Ok(x), Ok(y)) = (i32::try_from(span.x), i32::try_from(span.y)) else {
        return;
    };
    let Some(row) = usize::try_from(row + y)
        .ok()
        .filter(|row| *row < usize::from(surface.height()))
    else {
        return;
    };
    let start = column + x;
    let before = usize::try_from(-start).unwrap_or(0);
    let start = usize::try_from(start).unwrap_or(0);
    let Some(pixels) = span.pixels.get(before..) else {
        return;
    };
    let length = pixels.len().min(width.saturating_sub(start));
    let at = row * width + start;
    surface.pixels_mut()[at..at + length].copy_from_slice(&pixels[..length]);
}

/// Draws the square of `record` with the view at `view`, as the original does,
/// and says whether it drew.
///
/// The square's top left corner goes to column 48 + x − vx and row 36 + y − vy of the surface,
/// with x and y the fixed position of the square's point and vx and vy the view position. Each
/// of the four pieces is copied from the variant its ground byte and `other` number pick, in
/// the shape the square's shape gives it. When any of the four has no tile the square is left
/// out and the surface keeps what it held.
///
/// A row or a part of one that falls off the surface is left out. On a surface the size of
/// the game's, or of a larger [`Layout`], no square [`draw_ground`] draws has one.
pub fn draw_square(
    surface: &mut Surface,
    tiles: &EraTiles<'_>,
    record: &PointRecord,
    view: ScreenPoint,
) -> bool {
    let grounds = Piece::ALL.map(|piece| tiles.variant(record.ground(piece), record.other(piece)));
    let [
        Some(upper_left),
        Some(upper_right),
        Some(lower_right),
        Some(lower_left),
    ] = grounds
    else {
        return false;
    };
    let (column, row) = corner(record, view);
    let square = Square::cut([upper_left, upper_right, lower_right, lower_left], record.shape());
    for span in square.spans() {
        copy(surface, column, row, span);
    }
    true
}

/// Draws the ground of `map` with the view at `view`, as the original's map loop does for
/// the whole picture, in a frame or on a surface just cleared, and gives the number of
/// squares drawn.
///
/// The view position is the place on the map's plane that the picture's top left pixel shows,
/// and the picture is as large as [`Layout::of`] gives the surface. A square is drawn when
/// its corner is from 48 columns before the picture's first column to the picture's last
/// column, and from 35 rows above the picture's first row to the row after its last. Every
/// square that reaches the picture is among those, and each fits the surface whole. No two
/// squares share a pixel, so the order they are drawn in makes no difference; the original
/// goes through them by their place on the screen and this goes through the map.
pub fn draw_ground(surface: &mut Surface, tiles: &EraTiles<'_>, map: &Map, view: ScreenPoint) -> usize {
    let layout = Layout::of(surface);
    let mut drawn = 0;
    for x in map.square_columns() {
        for z in map.square_rows() {
            let record = map.record(x, z);
            let (column, row) = corner(&record, view);
            if in_view(layout, column, row) && draw_square(surface, tiles, &record, view) {
                drawn += 1;
            }
        }
    }
    drawn
}
