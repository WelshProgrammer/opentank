//! A map view zoomed out: a frame drawn into a larger picture ([`Layout::zoomed`]) and shrunk
//! into the picture shown, before the panel and the text go over it at the picture's own
//! scale.

use tt_models::Surface;

use crate::picture::{self, Layout};

/// For each of `to` pixels along a side, the pixel of a side of `from` pixels nearest the
/// middle of its place.
fn nearest(from: u16, to: u16) -> Vec<usize> {
    let (from, to) = (usize::from(from), usize::from(to.max(1)));
    (0..to).map(|at| (2 * at + 1) * from / (2 * to)).collect()
}

/// The index of the pixel of `surface` at column `x` and row `y` of its picture.
fn index(surface: &Surface, x: usize, y: usize) -> usize {
    (y + usize::from(picture::TOP)) * usize::from(surface.width()) + x + usize::from(picture::LEFT)
}

/// Shrinks the picture `zoomed` holds into the picture `surface` holds, each pixel of the
/// smaller taking the pixel of the larger nearest the middle of its place. The pictures are
/// as large as [`Layout::of`] gives the two surfaces.
pub fn shrink_nearest(zoomed: &Surface, surface: &mut Surface) {
    let (from, to) = (Layout::of(zoomed), Layout::of(surface));
    let columns = nearest(from.width(), to.width());
    let rows = nearest(from.height(), to.height());
    for (y, row) in rows.iter().enumerate() {
        for (x, column) in columns.iter().enumerate() {
            let pixel = zoomed.pixels()[index(zoomed, *column, *row)];
            let at = index(surface, x, y);
            surface.pixels_mut()[at] = pixel;
        }
    }
}

/// For each of `to` pixels along a side, the pixels of a side of `from` pixels its place
/// covers, from the first, each with how much of it is covered: in `to`ths of a pixel, so
/// the parts of one place add up to `from`.
fn covers(from: u16, to: u16) -> Vec<(usize, Vec<u32>)> {
    let (from, to) = (u32::from(from), u32::from(to.max(1)));
    (0..to)
        .map(|at| {
            let (start, end) = (at * from, (at + 1) * from);
            let first = start / to;
            let last = (end - 1) / to;
            let parts = (first..=last)
                .map(|pixel| end.min((pixel + 1) * to) - start.max(pixel * to))
                .collect();
            (usize::try_from(first).unwrap_or(0), parts)
        })
        .collect()
}

/// The picture `zoomed` holds shrunk to the size of `layout` in red, green and blue, three
/// bytes a pixel in rows from the top, each pixel the mean of the colours in `palette` of
/// the pixels of the larger its place covers, each weighted by how much of it is covered.
pub fn shrink_smooth(zoomed: &Surface, palette: &[[u8; 3]; 256], layout: Layout, rgb: &mut Vec<u8>) {
    let from = Layout::of(zoomed);
    let stride = usize::from(zoomed.width());
    let (left, top) = (usize::from(picture::LEFT), usize::from(picture::TOP));
    let covered = covers(from.width(), layout.width());
    let columns: Vec<(usize, usize, usize)> = covered
        .iter()
        .scan(0, |start, (first, parts)| {
            let span = (*first, *start, parts.len());
            *start += parts.len();
            Some(span)
        })
        .collect();
    let column_parts: Vec<u32> = covered.into_iter().flat_map(|(_, parts)| parts).collect();
    let rows = covers(from.height(), layout.height());
    let (across, down) = (u32::from(from.width()), u32::from(from.height()));
    let width = usize::from(layout.width());
    let pixels = zoomed.pixels();
    let reduce = |row: usize, out: &mut [u32]| {
        let line = &pixels[(top + row) * stride + left..];
        for (out, &(first, start, count)) in out.as_chunks_mut::<3>().0.iter_mut().zip(&columns) {
            let mut sum = [0_u32; 3];
            for (pixel, part) in line[first..first + count]
                .iter()
                .zip(&column_parts[start..start + count])
            {
                let [red, green, blue] = palette[usize::from(*pixel)];
                sum[0] += u32::from(red) * part;
                sum[1] += u32::from(green) * part;
                sum[2] += u32::from(blue) * part;
            }
            for (out, total) in out.iter_mut().zip(sum) {
                *out = total * 256 / across;
            }
        }
    };
    let mut sums = vec![0_u32; width * 3];
    let mut reduced = vec![0_u32; width * 3];
    let mut reduced_row = None;
    rgb.clear();
    rgb.reserve(width * usize::from(layout.height()) * 3);
    for (first_row, row_parts) in &rows {
        sums.fill(0);
        for (row, row_part) in (*first_row..).zip(row_parts) {
            if reduced_row != Some(row) {
                reduce(row, &mut reduced);
                reduced_row = Some(row);
            }
            for (sum, colour) in sums.iter_mut().zip(&reduced) {
                *sum += colour * row_part;
            }
        }
        let whole = down * 256;
        rgb.extend(
            sums.iter()
                .map(|sum| u8::try_from((sum + whole / 2) / whole).unwrap_or(u8::MAX)),
        );
    }
}

/// A copy of `surface` with every pixel of its picture changed, so that whatever is drawn
/// on both afterwards is where the two agree ([`compose`]).
#[must_use]
pub fn marked(surface: &Surface) -> Surface {
    let mut copy = surface.clone();
    for pixel in copy.pixels_mut() {
        *pixel ^= 1;
    }
    copy
}

/// Puts over `rgb`, the colours of a picture, the pixels drawn on both `drawn` and its
/// [`marked`] copy since it was made, in their colours of `palette`: the pixels where the
/// two pictures agree.
pub fn compose(drawn: &Surface, marked: &Surface, palette: &[[u8; 3]; 256], rgb: &mut [u8]) {
    let layout = Layout::of(drawn);
    let width = usize::from(layout.width());
    for y in 0..usize::from(layout.height()) {
        for x in 0..width {
            let (at, pixel) = (index(drawn, x, y), drawn.pixels()[index(drawn, x, y)]);
            if marked.pixels().get(at) == Some(&pixel)
                && let Some(out) = rgb.get_mut((y * width + x) * 3..(y * width + x) * 3 + 3)
            {
                out.copy_from_slice(&palette[usize::from(pixel)]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A surface for `layout` whose picture pixel at column `x` of row `y` is `pixel(x, y)`.
    fn painted(layout: Layout, pixel: impl Fn(usize, usize) -> u8) -> Surface {
        let mut surface = layout.surface();
        for y in 0..usize::from(layout.height()) {
            for x in 0..usize::from(layout.width()) {
                let at = index(&surface, x, y);
                surface.pixels_mut()[at] = pixel(x, y);
            }
        }
        surface
    }

    fn grey() -> [[u8; 3]; 256] {
        std::array::from_fn(|value| [u8::try_from(value).unwrap(); 3])
    }

    #[test]
    fn a_picture_twice_as_large_shrinks_to_every_other_pixel_or_their_mean() {
        let small = Layout::new(640, 480);
        let large = Layout::new(1_280, 960);
        let zoomed = painted(large, |x, y| {
            u8::try_from((x / 2 + y / 2) % 2 * 100 + x % 2 * 10).unwrap()
        });
        let mut surface = small.surface();
        shrink_nearest(&zoomed, &mut surface);
        assert_eq!(surface.pixels()[index(&surface, 0, 0)], 10);
        assert_eq!(surface.pixels()[index(&surface, 1, 0)], 110);
        let mut rgb = Vec::new();
        shrink_smooth(&zoomed, &grey(), small, &mut rgb);
        assert_eq!(rgb.len(), 640 * 480 * 3);
        assert_eq!(&rgb[..6], [5, 5, 5, 105, 105, 105]);
    }

    #[test]
    fn a_smooth_shrink_by_a_part_takes_each_pixel_by_how_much_it_covers() {
        let small = Layout::new(640, 480);
        let zoomed = painted(Layout::new(1_920, 1_440), |x, y| {
            u8::try_from(x % 3 * 30 + y % 3 * 3).unwrap()
        });
        let mut rgb = Vec::new();
        shrink_smooth(&zoomed, &grey(), small, &mut rgb);
        assert_eq!(rgb[0], 33, "the mean of nine");
        assert_eq!(rgb[3], 33);
        let zoomed = painted(Layout::new(800, 600), |x, _| if x % 5 < 2 { 0 } else { 250 });
        shrink_smooth(&zoomed, &grey(), small, &mut rgb);
        let reds: Vec<u8> = rgb.iter().step_by(3).take(5).copied().collect();
        assert_eq!(reds, [0, 100, 250, 250, 0], "a zoom of 1.25");
    }

    #[test]
    fn the_same_size_is_copied_as_it_is() {
        let layout = Layout::ORIGINAL;
        let zoomed = painted(layout, |x, y| u8::try_from((x * 7 + y * 3) % 251).unwrap());
        let mut surface = layout.surface();
        shrink_nearest(&zoomed, &mut surface);
        assert_eq!(surface.pixels(), zoomed.pixels());
        let mut rgb = Vec::new();
        shrink_smooth(&zoomed, &grey(), layout, &mut rgb);
        assert_eq!(rgb[3 * (5 * 640 + 9)], u8::try_from(9 * 7 + 5 * 3).unwrap());
    }

    #[test]
    fn only_what_is_drawn_on_both_goes_over_the_colours() {
        let layout = Layout::ORIGINAL;
        let mut drawn = painted(layout, |_, _| 4);
        let mut copy = marked(&drawn);
        for surface in [&mut drawn, &mut copy] {
            let at = index(surface, 3, 2);
            surface.pixels_mut()[at] = 200;
        }
        let mut rgb = vec![9; 640 * 480 * 3];
        compose(&drawn, &copy, &grey(), &mut rgb);
        assert_eq!(rgb[3 * (2 * 640 + 3)], 200);
        assert_eq!(rgb[3 * (2 * 640 + 4)], 9);
    }
}
