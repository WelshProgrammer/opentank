//! Drawing on the front end's picture and on the drawing surface.

use tt_formats::font::Font;
use tt_formats::panel::Place;

use crate::{HEIGHT, WIDTH};

/// The drawing surface, 736 by 552, and where the screen's top left corner lies on it.
pub(crate) const SURFACE: (usize, usize) = (736, 552);
pub(crate) const ORIGIN: (i32, i32) = (48, 36);

type Rows = (std::ops::Range<usize>, std::ops::Range<usize>);

/// The rows of a `w` by `h` source with its top left corner at (`x`, `y`) that lie on a
/// target of `size`: each as the target's range and the source's.
fn rows(size: (usize, usize), (x, y): (i32, i32), (w, h): (usize, usize)) -> impl Iterator<Item = Rows> {
    let width = i32::try_from(size.0).unwrap_or(i32::MAX);
    let height = i32::try_from(size.1).unwrap_or(i32::MAX);
    let w_i = i32::try_from(w).unwrap_or(i32::MAX);
    let left = x.max(0);
    let right = x.saturating_add(w_i).min(width);
    (0..h).filter_map(move |row| {
        let target_y = y.saturating_add(i32::try_from(row).ok()?);
        if !(0..height).contains(&target_y) || left >= right {
            return None;
        }
        let start = usize::try_from(target_y).ok()? * size.0;
        let from = usize::try_from(left - x).ok()?;
        let to = usize::try_from(right - x).ok()?;
        Some((
            start + usize::try_from(left).ok()?..start + usize::try_from(right).ok()?,
            row * w + from..row * w + to,
        ))
    })
}

/// Copies `pixels`, `w` wide, with its top left corner at (`x`, `y`) of the picture:
/// whole, or with bytes of 0 left out when `over`. What falls
/// off the picture is left out.
pub(crate) fn copy(picture: &mut [u8], at: (i32, i32), size: (usize, usize), pixels: &[u8], over: bool) {
    copy_onto(picture, (WIDTH, HEIGHT), at, size, pixels, over);
}

/// Copies `pixels` onto `target`, of `target_size`, as [`copy`] does onto the picture.
pub(crate) fn copy_onto(
    target: &mut [u8],
    target_size: (usize, usize),
    at: (i32, i32),
    size: (usize, usize),
    pixels: &[u8],
    over: bool,
) {
    copy_cut_onto(target, target_size, at, size, pixels, (over, None));
}

/// Copies `pixels` onto `target` as [`copy_onto`] does, leaving out as well each pixel whose
/// place in `cut`, when there is one, is set.
pub(crate) fn copy_cut_onto(
    target: &mut [u8],
    target_size: (usize, usize),
    at: (i32, i32),
    (w, h): (usize, usize),
    pixels: &[u8],
    (over, cut): (bool, Option<&[bool]>),
) {
    if pixels.len() < w * h
        || target.len() < target_size.0 * target_size.1
        || cut.is_some_and(|cut| cut.len() < w * h)
    {
        return;
    }
    let picture = target;
    for (target, source) in rows(target_size, at, (w, h)) {
        let left_out = cut.map(|cut| &cut[source.clone()]);
        let (target, source) = (&mut picture[target], &pixels[source]);
        match left_out {
            Some(left_out) => {
                for ((to, from), out) in target.iter_mut().zip(source).zip(left_out) {
                    if !out && (!over || *from != 0) {
                        *to = *from;
                    }
                }
            }
            None if over => {
                for (to, from) in target.iter_mut().zip(source) {
                    if *from != 0 {
                        *to = *from;
                    }
                }
            }
            None => target.copy_from_slice(source),
        }
    }
}

/// Copies a picture of an item to the item's place, with the pixels set in `cut` left out.
pub(crate) fn put(picture: &mut [u8], place: Place, pixels: &[u8], (over, cut): (bool, Option<&[bool]>)) {
    copy_cut_onto(
        picture,
        (WIDTH, HEIGHT),
        (i32::from(place.x), i32::from(place.y)),
        (usize::from(place.w), usize::from(place.h)),
        pixels,
        (over, cut),
    );
}

/// The pixels of a `w` by `h` picture that lie outside its rim: those a fill from the
/// picture's edge reaches, up, down, left and right, through pixels that are `dark`. A rim of
/// colours that are not dark closes off what it holds, dark or not.
pub(crate) fn outside(pixels: &[u8], (w, h): (usize, usize), dark: impl Fn(u8) -> bool) -> Vec<bool> {
    let mut out = vec![false; w * h];
    if pixels.len() < w * h {
        return out;
    }
    let edge = (0..w)
        .flat_map(|x| [x, (h.saturating_sub(1)) * w + x])
        .chain((0..h).flat_map(|y| [y * w, y * w + w.saturating_sub(1)]));
    let mut waiting: Vec<usize> = edge.filter(|at| dark(pixels[*at])).collect();
    while let Some(at) = waiting.pop() {
        if out[at] || !dark(pixels[at]) {
            continue;
        }
        out[at] = true;
        let (x, y) = (at % w, at / w);
        if x > 0 {
            waiting.push(at - 1);
        }
        if x + 1 < w {
            waiting.push(at + 1);
        }
        if y > 0 {
            waiting.push(at - w);
        }
        if y + 1 < h {
            waiting.push(at + w);
        }
    }
    out
}

/// The `w` by `h` pixels of `area`, of `area_size`, from (`x`, `y`), 0 for any off it.
pub(crate) fn save_from(
    area: &[u8],
    area_size: (usize, usize),
    at: (i32, i32),
    (w, h): (usize, usize),
) -> Vec<u8> {
    let mut saved = vec![0; w * h];
    for (from, to) in rows(area_size, at, (w, h)) {
        saved[to].copy_from_slice(&area[from]);
    }
    saved
}

/// Draws `text` in `font` on `area`, of `size`, with the top left of its first glyph at
/// (`x`, `y`), as the original draws a text that fits its line: each glyph in turn, its bytes of
/// 0 left out.
pub(crate) fn text(
    area: &mut [u8],
    size: (usize, usize),
    font: &Font<'_>,
    (mut x, y): (i32, i32),
    text: &[u16],
) {
    for glyph in text.iter().filter_map(|character| font.character(*character)) {
        let glyph_size = (usize::from(glyph.width), usize::from(glyph.height));
        copy_onto(area, size, (x, y), glyph_size, glyph.pixels, true);
        x += i32::from(glyph.width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_over_leaves_out_bytes_of_0_and_what_falls_off_the_picture() {
        let mut picture = vec![9; WIDTH * HEIGHT];
        copy(&mut picture, (638, 0), (3, 2), &[1, 0, 2, 3, 4, 5], true);
        assert_eq!(picture[638..640], [1, 9]);
        assert_eq!(picture[WIDTH + 638..WIDTH + 640], [3, 4]);
        copy(&mut picture, (-1, -1), (2, 2), &[1, 2, 0, 7], false);
        assert_eq!(picture[0], 7);
        assert_eq!(save_from(&picture, (WIDTH, HEIGHT), (639, 479), (2, 1)), [9, 0]);
    }

    #[test]
    fn the_outside_is_the_dark_reached_from_the_edge_and_a_rim_closes_off_its_inside() {
        let pixels = [
            1, 1, 5, 5, 1, //
            1, 5, 1, 1, 5, //
            5, 1, 0, 1, 5, //
            1, 5, 5, 5, 1, //
        ];
        let out = outside(&pixels, (5, 4), |colour| colour < 5);
        let expected = [
            true, true, false, false, true, //
            true, false, false, false, false, //
            false, false, false, false, false, //
            true, false, false, false, true, //
        ];
        assert_eq!(out, expected);
        let mut picture = vec![9; WIDTH * HEIGHT];
        copy_cut_onto(
            &mut picture,
            (WIDTH, HEIGHT),
            (0, 0),
            (5, 4),
            &pixels,
            (false, Some(&out)),
        );
        assert_eq!(picture[..5], [9, 9, 5, 5, 9]);
        assert_eq!(
            picture[2 * WIDTH..2 * WIDTH + 5],
            [5, 1, 0, 1, 5],
            "the inside stays whole"
        );
    }
}
