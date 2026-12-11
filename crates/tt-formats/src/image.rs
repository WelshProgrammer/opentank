//! Bitmaps of 8-bit pixels with no header.

/// The pixel data is not `width × height` bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a {width} × {height} image needs {} bytes of pixels and has {actual}", width * height)]
pub struct WrongSize {
    /// The image's width.
    pub width: usize,
    /// The image's height.
    pub height: usize,
    /// How many bytes of pixels there are.
    pub actual: usize,
}

/// An image of one byte per pixel, in rows from the top, each pixel an index into a palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IndexedImage<'a> {
    width: usize,
    height: usize,
    pixels: &'a [u8],
}

impl<'a> IndexedImage<'a> {
    /// The width of a front end screen.
    pub const SCREEN_WIDTH: usize = 640;

    /// The height of a front end screen.
    pub const SCREEN_HEIGHT: usize = 480;

    /// The width of the front end's bar step.
    pub const BAR_STEP_WIDTH: usize = 6;

    /// The height of the front end's bar step.
    pub const BAR_STEP_HEIGHT: usize = 18;

    /// The width and the height of one frame of the front end's cursor.
    pub const CURSOR_SIZE: usize = 36;

    /// Frames in the front end's cursor sheet.
    pub const CURSOR_FRAMES: usize = 10;

    /// An image of `width` by `height` pixels over `pixels`.
    ///
    /// # Errors
    ///
    /// [`WrongSize`] unless `pixels` is `width × height` bytes long.
    pub fn new(width: usize, height: usize, pixels: &'a [u8]) -> Result<Self, WrongSize> {
        if width.checked_mul(height) != Some(pixels.len()) {
            return Err(WrongSize {
                width,
                height,
                actual: pixels.len(),
            });
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// One of the front end's full-screen bitmaps: 640 × 480 pixels that index the front end's
    /// palette.
    ///
    /// # Errors
    ///
    /// [`WrongSize`] unless `item` is 307,200 bytes long.
    pub fn screen(item: &'a [u8]) -> Result<Self, WrongSize> {
        Self::new(Self::SCREEN_WIDTH, Self::SCREEN_HEIGHT, item)
    }

    /// The picture the front end draws a bar from, 6 pixels at a time: 6 × 18 pixels.
    ///
    /// # Errors
    ///
    /// [`WrongSize`] unless `item` is 108 bytes long.
    pub fn bar_step(item: &'a [u8]) -> Result<Self, WrongSize> {
        Self::new(Self::BAR_STEP_WIDTH, Self::BAR_STEP_HEIGHT, item)
    }

    /// The front end's cursor sheet: ten frames of 36 × 36 pixels side by side, 360 × 36 in all.
    /// Frame `n` starts at x = 36 × `n`, for each of the ten frames.
    ///
    /// # Errors
    ///
    /// [`WrongSize`] unless `item` is 12,960 bytes long.
    pub fn cursor_sheet(item: &'a [u8]) -> Result<Self, WrongSize> {
        Self::new(Self::CURSOR_SIZE * Self::CURSOR_FRAMES, Self::CURSOR_SIZE, item)
    }

    /// The rows of the rectangle `width` wide and `height` high whose top left corner is at
    /// (`x`, `y`), or `None` when it does not lie within the image.
    #[must_use]
    pub fn region(
        &self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    ) -> Option<impl ExactSizeIterator<Item = &'a [u8]> + use<'a>> {
        let fits = x.checked_add(width)? <= self.width && y.checked_add(height)? <= self.height;
        fits.then(|| {
            self.rows()
                .skip(y)
                .take(height)
                .map(move |row| &row[x..x + width])
        })
    }

    /// The width in pixels.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// The height in pixels.
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// Every pixel, row after row.
    #[must_use]
    pub fn pixels(&self) -> &'a [u8] {
        self.pixels
    }

    /// The rows from the top down. An image with no width has no rows.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = &'a [u8]> + use<'a> {
        self.pixels.chunks_exact(self.width.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_come_back_in_rows() {
        let image = IndexedImage::new(3, 2, &[1, 2, 3, 4, 5, 6]).unwrap();
        assert_eq!((image.width(), image.height()), (3, 2));
        let rows: Vec<&[u8]> = image.rows().collect();
        assert_eq!(rows, [&[1, 2, 3][..], &[4, 5, 6]]);
        assert_eq!(IndexedImage::new(0, 5, &[]).unwrap().rows().len(), 0);
    }

    #[test]
    fn a_region_is_cut_from_the_rows() {
        let pixels: Vec<u8> = (0..12).collect();
        let image = IndexedImage::new(4, 3, &pixels).unwrap();
        let region: Vec<&[u8]> = image.region(1, 1, 2, 2).unwrap().collect();
        assert_eq!(region, [&[5, 6][..], &[9, 10]]);
        assert_eq!(image.region(0, 0, 4, 3).unwrap().len(), 3);
        assert_eq!(image.region(4, 3, 0, 0).unwrap().len(), 0);
        assert!(image.region(3, 0, 2, 1).is_none());
        assert!(image.region(0, 2, 1, 2).is_none());
        assert!(image.region(usize::MAX, 0, 2, 1).is_none());
    }

    #[test]
    fn the_front_end_bitmaps_have_fixed_sizes() {
        assert_eq!(IndexedImage::bar_step(&[0; 108]).unwrap().height(), 18);
        assert!(IndexedImage::bar_step(&[0; 107]).is_err());
        let sheet = vec![0; 12_960];
        let sheet = IndexedImage::cursor_sheet(&sheet).unwrap();
        assert_eq!((sheet.width(), sheet.height()), (360, 36));
        let last = sheet.region(
            IndexedImage::CURSOR_SIZE * (IndexedImage::CURSOR_FRAMES - 1),
            0,
            IndexedImage::CURSOR_SIZE,
            IndexedImage::CURSOR_SIZE,
        );
        assert_eq!(last.unwrap().len(), 36);
        assert!(IndexedImage::cursor_sheet(&[0; 100]).is_err());
    }

    #[test]
    fn a_size_that_does_not_fit_the_pixels_is_an_error() {
        assert!(IndexedImage::new(3, 2, &[0; 5]).is_err());
        assert!(IndexedImage::new(usize::MAX, 2, &[0; 6]).is_err());
        assert!(IndexedImage::screen(&vec![0; 307_200]).is_ok());
        assert_eq!(
            IndexedImage::screen(&[0; 100]),
            Err(WrongSize {
                width: 640,
                height: 480,
                actual: 100
            })
        );
    }
}
