//! Texture pages and liquid textures.
//!
//! A texture page is 256 × 256 palette indexes with no header: an atlas of smaller pictures.
//! The pages of the five texture sets follow one another in one chunk. A liquid texture is a
//! strip of 256 × 64 palette indexes, one for each liquid in each era.

use crate::era::{Era, EraSet};
use crate::image::{self, IndexedImage};
use crate::liquid::Liquid;
use crate::parse::Parse;

/// A texture page: 256 × 256 pixels that index the game palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TexturePage<'a>(pub IndexedImage<'a>);

impl TexturePage<'_> {
    /// The width and the height of a texture page in pixels.
    pub const SIZE: usize = 256;

    /// The item of the texture chunk that holds page 0 of each set, in order of the sets'
    /// numbers. The game adds it to the page number it is asked for.
    const FIRST_ITEMS: [usize; EraSet::ALL.len()] = [21, 27, 34, 41, 0];

    /// How many pages each set has, in order of the sets' numbers.
    const PAGE_COUNTS: [usize; EraSet::ALL.len()] = [6, 7, 7, 6, 21];

    /// How many pages `set` has.
    #[must_use]
    pub fn count(set: EraSet) -> usize {
        Self::PAGE_COUNTS[set.index()]
    }

    /// The item of the texture chunk that holds page `page` of `set`, or `None` when the set
    /// has no such page.
    #[must_use]
    pub fn item(set: EraSet, page: usize) -> Option<usize> {
        (page < Self::count(set)).then(|| Self::FIRST_ITEMS[set.index()] + page)
    }
}

impl<'a> Parse<'a> for TexturePage<'a> {
    type Error = image::WrongSize;

    /// Reads a page from its pack item of 65,536 bytes.
    fn parse(item: &'a [u8]) -> Result<Self, image::WrongSize> {
        IndexedImage::new(Self::SIZE, Self::SIZE, item).map(Self)
    }
}

/// A liquid's texture for one era: a strip of 256 × 64 pixels that index the game palette. The
/// loader stacks the strips of the liquids a level uses into one texture page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LiquidTexture<'a>(pub IndexedImage<'a>);

impl LiquidTexture<'_> {
    /// The width of a strip in pixels.
    pub const WIDTH: usize = 256;

    /// The height of a strip in pixels.
    pub const HEIGHT: usize = 64;

    /// How many strips the pack holds: one for each liquid in each era.
    pub const COUNT: usize = Era::ALL.len() * Liquid::COUNT;

    /// The item of the liquid texture chunk that holds the strip of `liquid` in `era`, as the
    /// loader works it out: `era × 7 + liquid`.
    #[must_use]
    pub fn item(era: Era, liquid: Liquid) -> usize {
        era.index() * Liquid::COUNT + liquid.index()
    }
}

impl<'a> Parse<'a> for LiquidTexture<'a> {
    type Error = image::WrongSize;

    /// Reads a strip from its pack item of 16,384 bytes.
    fn parse(item: &'a [u8]) -> Result<Self, image::WrongSize> {
        IndexedImage::new(Self::WIDTH, Self::HEIGHT, item).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sets_share_out_the_47_items() {
        let mut items: Vec<usize> = EraSet::ALL
            .into_iter()
            .flat_map(|set| {
                (0..TexturePage::count(set)).map(move |page| TexturePage::item(set, page).unwrap())
            })
            .collect();
        items.sort_unstable();
        assert_eq!(items, (0..47).collect::<Vec<_>>());
        assert_eq!(TexturePage::item(Era::Future.into(), 5), Some(46));
        assert_eq!(TexturePage::item(EraSet::Future, 6), None);
        assert_eq!(TexturePage::item(EraSet::Shared, 20), Some(20));
        assert_eq!(TexturePage::item(EraSet::Shared, 21), None);
        assert_eq!(TexturePage::item(EraSet::Medieval, 0), Some(27));
    }

    #[test]
    fn a_page_is_256_pixels_square() {
        let item = vec![0; 65_536];
        let TexturePage(image) = TexturePage::parse(&item).unwrap();
        assert_eq!((image.width(), image.height()), (256, 256));
        assert!(TexturePage::parse(&item[..65_535]).is_err());
    }

    #[test]
    fn liquid_textures_are_indexed_by_era_and_liquid() {
        let mut items: Vec<usize> = Era::ALL
            .into_iter()
            .flat_map(|era| Liquid::ALL.map(|liquid| LiquidTexture::item(era, liquid)))
            .collect();
        assert!(items.is_sorted());
        items.dedup();
        assert_eq!(items, (0..LiquidTexture::COUNT).collect::<Vec<_>>());
        assert_eq!(LiquidTexture::item(Era::Modern, Liquid::Acid), 17);
    }

    #[test]
    fn a_liquid_texture_is_a_strip_256_by_64() {
        let item = vec![9; LiquidTexture::WIDTH * LiquidTexture::HEIGHT];
        let LiquidTexture(image) = LiquidTexture::parse(&item).unwrap();
        assert_eq!((image.width(), image.height()), (256, 64));
        assert!(LiquidTexture::parse(&item[1..]).is_err());
    }
}
