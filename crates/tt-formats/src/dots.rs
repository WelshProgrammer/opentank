//! The pictures the radar map's dots are cut from: the items of
//! [`Chunk::Sprites`](crate::kali::Chunk::Sprites), which the game loads at a level's set-up.

#[cfg(test)]
mod tests;

/// Why the dots' pictures could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The chunk has another number of items.
    #[error("chunk 13 has {0} items; the radar map reads 5")]
    Count(usize),
    /// An item is not its picture's width times its height.
    #[error("item {item} of chunk 13 is {len} bytes long, not {width} by {height}")]
    Size {
        /// The item.
        item: usize,
        /// Its length.
        len: usize,
        /// The picture's width.
        width: usize,
        /// The picture's height.
        height: usize,
    },
}

/// The five pictures of [`Chunk::Sprites`](crate::kali::Chunk::Sprites), one for each size of
/// dot, as raw bytes a row at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DotPictures<'a> {
    pictures: [&'a [u8]; DotPictures::SIZES.len()],
}

impl<'a> DotPictures<'a> {
    /// The width and height of each picture, which the game allocates.
    pub const SIZES: [(usize, usize); 5] = [(188, 20), (300, 40), (287, 91), (299, 160), (300, 200)];

    /// The pictures of the chunk's five items, in order, as the game reads them.
    ///
    /// # Errors
    ///
    /// [`Error::Count`] for a chunk of other than five items, and [`Error::Size`] for an
    /// item that is not its picture's size.
    pub fn read(items: impl ExactSizeIterator<Item = &'a [u8]>) -> Result<Self, Error> {
        let items: Vec<&'a [u8]> = items.collect();
        let pictures: [&'a [u8]; 5] = items
            .as_slice()
            .try_into()
            .map_err(|_| Error::Count(items.len()))?;
        for (item, (picture, (width, height))) in pictures.iter().zip(Self::SIZES).enumerate() {
            if picture.len() != width * height {
                return Err(Error::Size {
                    item,
                    len: picture.len(),
                    width,
                    height,
                });
            }
        }
        Ok(Self { pictures })
    }

    /// The width of picture `size` and its pixels, or `None` past the last.
    #[must_use]
    pub fn picture(&self, size: usize) -> Option<(usize, &'a [u8])> {
        let (width, _) = Self::SIZES.get(size)?;
        Some((*width, self.pictures[size]))
    }
}
