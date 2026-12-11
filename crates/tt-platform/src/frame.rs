//! A frame of palette indices as the bytes of a texture.

/// How many colours a palette has.
pub const COLOURS: usize = 256;

/// The colour of each index a frame can hold: red, green and blue.
pub type Palette = [[u8; 3]; COLOURS];

/// Bytes a pixel of the texture takes: red, green, blue and one that is not shown.
pub(crate) const PIXEL_BYTES: usize = 4;

/// What the byte that is not shown is set to.
const SPARE: u8 = u8::MAX;

/// Writes the colour of each index of `indices` to `pixels`, one pixel of [`PIXEL_BYTES`] for
/// each index. Whichever of the two is longer keeps its extra as it was.
pub(crate) fn convert(indices: &[u8], palette: &Palette, pixels: &mut [u8]) {
    let (pixels, _) = pixels.as_chunks_mut::<PIXEL_BYTES>();
    for (pixel, index) in pixels.iter_mut().zip(indices) {
        let [red, green, blue] = palette[usize::from(*index)];
        *pixel = [red, green, blue, SPARE];
    }
}

/// Writes each pixel of `rgb`, three bytes of red, green and blue, to `pixels`, one pixel of
/// [`PIXEL_BYTES`] for each. Whichever of the two is longer keeps its extra as it was.
pub(crate) fn copy_rgb(rgb: &[u8], pixels: &mut [u8]) {
    let (pixels, _) = pixels.as_chunks_mut::<PIXEL_BYTES>();
    let (colours, _) = rgb.as_chunks::<3>();
    for (pixel, [red, green, blue]) in pixels.iter_mut().zip(colours) {
        *pixel = [*red, *green, *blue, SPARE];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A palette whose index `i` is red `i`, green 255 − `i` and blue `i` halved.
    fn palette() -> Palette {
        std::array::from_fn(|index| {
            let index = u8::try_from(index).unwrap();
            [index, u8::MAX - index, index / 2]
        })
    }

    #[test]
    fn each_index_becomes_its_colour_and_a_spare_byte() {
        let mut pixels = [0; 12];
        convert(&[0, 200, 255], &palette(), &mut pixels);
        assert_eq!(pixels, [0, 255, 0, 255, 200, 55, 100, 255, 255, 0, 127, 255]);
    }

    #[test]
    fn each_colour_becomes_a_pixel_and_a_spare_byte() {
        let mut pixels = [7; 12];
        copy_rgb(&[1, 2, 3, 4, 5, 6], &mut pixels);
        assert_eq!(pixels, [1, 2, 3, 255, 4, 5, 6, 255, 7, 7, 7, 7]);
    }

    #[test]
    fn the_shorter_of_the_frame_and_the_pixels_sets_how_much_is_written() {
        let mut pixels = [7; 10];
        convert(&[1, 2, 3], &palette(), &mut pixels);
        assert_eq!(pixels, [1, 254, 0, 255, 2, 253, 1, 255, 7, 7]);
        let mut pixels = [7; 8];
        convert(&[1], &palette(), &mut pixels);
        assert_eq!(pixels, [1, 254, 0, 255, 7, 7, 7, 7]);
    }
}
