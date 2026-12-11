//! The texture pages of every set in one run, as the models' faces number them once loaded.

use tt_formats::era::{Era, EraSet};
use tt_formats::image::WrongSize;
use tt_formats::kali::{Chunk, ItemError, Pack};
use tt_formats::texture::TexturePage;

/// The texture pages of the sets a level loads, end to end: stone age, medieval, modern,
/// future, then the shared set.
///
/// The original's loader numbers the pages it loads in one run in this order and adds a
/// set's first page to the page of every face of the set's models. It loads 5 pages of each
/// era set in use and 17 of the shared set. A set that is not in use has no pages, so its
/// first page is the first page of the next set that is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexturePages<'a> {
    pages: Vec<TexturePage<'a>>,
    first: [u16; EraSet::ALL.len()],
}

/// The pages the loader gives an era set in use at the game's high resolution.
const ERA_PAGES: usize = 5;

/// The pages it gives the shared set.
const SHARED_PAGES: usize = 17;

/// The page of the shared set the liquid textures are copied into.
pub(crate) const LIQUID_PAGE: u16 = 15;

/// The page of the shared set the shadows are drawn from.
const SHADOW_PAGE: u16 = 14;

/// The page of the shared set a re-textured face is drawn from.
const CHROME_PAGE: u16 = 2;

/// The sets in use for a level of `era`: the era's own, the next era's when there is one, and
/// the shared set.
#[must_use]
pub fn sets_in_use(era: Era) -> [bool; EraSet::ALL.len()] {
    EraSet::ALL.map(|set| match set.era() {
        Some(of_set) => of_set == era || of_set.index() == era.index() + 1,
        None => true,
    })
}

impl<'a> TexturePages<'a> {
    /// A run of the pages of each set, in order of the sets' numbers.
    ///
    /// # Panics
    ///
    /// When the sets hold more than 65,535 pages between them.
    #[must_use]
    pub fn new(sets: [Vec<TexturePage<'a>>; EraSet::ALL.len()]) -> Self {
        let mut pages = Vec::new();
        let first = sets.map(|set| {
            let first = u16::try_from(pages.len()).expect("the pages are few enough to number in 16 bits");
            pages.extend(set);
            first
        });
        Self { pages, first }
    }

    /// The pages of a level of `era`, read from the texture chunk of `pack`: 5 pages of each
    /// era set of [`sets_in_use`] and 17 of the shared set.
    ///
    /// # Errors
    ///
    /// [`ItemError`] for the first page in order that is missing or the wrong size.
    pub fn read(pack: &Pack<'a>, era: Era) -> Result<Self, ItemError<WrongSize>> {
        let in_use = sets_in_use(era);
        let set = |set: EraSet| {
            let count = match set.era() {
                Some(_) if in_use[set.index()] => ERA_PAGES,
                Some(_) => 0,
                None => SHARED_PAGES,
            };
            (0..count)
                .filter_map(|page| TexturePage::item(set, page))
                .map(|item| pack.parse_item(Chunk::Textures, item))
                .collect::<Result<Vec<TexturePage<'a>>, _>>()
        };
        let [stone_age, medieval, modern, future, shared] = EraSet::ALL;
        Ok(Self::new([
            set(stone_age)?,
            set(medieval)?,
            set(modern)?,
            set(future)?,
            set(shared)?,
        ]))
    }

    /// The same run with `page` in the place of the shared set's page 15, which the level's
    /// liquid textures are copied into. A run with no such page is left as it is.
    #[must_use]
    pub fn with_liquids(mut self, page: TexturePage<'a>) -> Self {
        let number = usize::from(self.liquid_page());
        if let Some(held) = self.pages.get_mut(number) {
            *held = page;
        }
        self
    }

    /// The pages, in the order a painter is given them.
    #[must_use]
    pub fn pages(&self) -> &[TexturePage<'a>] {
        &self.pages
    }

    /// Where the pages of `set` start in the run: what is added to the page of each face of
    /// the set's models.
    #[must_use]
    pub fn first(&self, set: EraSet) -> u16 {
        self.first[set.index()]
    }

    /// The number in the run of the page the liquids are drawn from.
    #[must_use]
    pub fn liquid_page(&self) -> u16 {
        self.first(EraSet::Shared).wrapping_add(LIQUID_PAGE)
    }

    /// The number in the run of the page a re-textured face is drawn from: page 2 of the
    /// shared set.
    #[must_use]
    pub fn chrome_page(&self) -> u16 {
        self.first(EraSet::Shared).wrapping_add(CHROME_PAGE)
    }

    /// The number in the run of the page the markers are drawn from: the last page of the
    /// run, which is the last of the shared set.
    #[must_use]
    pub fn marker_page(&self) -> u16 {
        u16::try_from(self.pages.len().saturating_sub(1)).unwrap_or(u16::MAX)
    }

    /// The number in the run of the page the shadows are drawn from.
    #[must_use]
    pub fn shadow_page(&self) -> u16 {
        self.first(EraSet::Shared).wrapping_add(SHADOW_PAGE)
    }
}

#[cfg(test)]
mod tests {
    use tt_formats::Parse as _;
    use tt_formats::testutil::kali;

    use super::*;

    #[test]
    fn a_sets_first_page_is_the_count_of_the_pages_before_it() {
        let bytes = vec![7; 65_536];
        let page = || TexturePage::parse(&bytes).unwrap();
        let pages = TexturePages::new([
            vec![page(); 2],
            vec![],
            vec![page(); 3],
            vec![page()],
            vec![page(); 4],
        ]);
        assert_eq!(pages.pages().len(), 10);
        assert_eq!(EraSet::ALL.map(|set| pages.first(set)), [0, 2, 2, 5, 6]);
    }

    #[test]
    fn a_level_has_its_own_eras_set_the_next_and_the_shared_set() {
        assert_eq!(sets_in_use(Era::StoneAge), [true, true, false, false, true]);
        assert_eq!(sets_in_use(Era::Medieval), [false, true, true, false, true]);
        assert_eq!(sets_in_use(Era::Modern), [false, false, true, true, true]);
        assert_eq!(sets_in_use(Era::Future), [false, false, false, true, true]);
    }

    #[test]
    fn the_pages_of_the_sets_in_use_are_read_from_a_pack() {
        let item = |fill: u8| vec![fill; 65_536];
        let items: Vec<Vec<u8>> = (0..47).map(item).collect();
        let items: Vec<&[u8]> = items.iter().map(Vec::as_slice).collect();
        let mut chunks: Vec<&[&[u8]]> = vec![&[]; usize::from(Chunk::Textures.raw())];
        chunks.push(&items);
        let bytes = kali(&chunks, &[]);
        let pack = Pack::parse(&bytes).unwrap();
        let fills = |pages: &TexturePages<'_>| -> Vec<u8> {
            pages.pages().iter().map(|page| page.0.pixels()[0]).collect()
        };

        let pages = TexturePages::read(&pack, Era::Medieval).unwrap();
        assert_eq!(EraSet::ALL.map(|set| pages.first(set)), [0, 0, 5, 10, 10]);
        let expected: Vec<u8> = (27..32).chain(34..39).chain(0..17).collect();
        assert_eq!(fills(&pages), expected);
        assert_eq!((pages.liquid_page(), pages.shadow_page()), (25, 24));
        assert_eq!(pages.marker_page(), 26, "page 16 of the shared set");

        let pages = TexturePages::read(&pack, Era::Future).unwrap();
        assert_eq!(EraSet::ALL.map(|set| pages.first(set)), [0, 0, 0, 0, 5]);
        assert_eq!(fills(&pages).len(), 22);

        let liquids = vec![200; 65_536];
        let pages = pages.with_liquids(TexturePage::parse(&liquids).unwrap());
        assert_eq!(fills(&pages)[20], 200);
        assert_eq!(fills(&pages)[19], 14);

        let short = kali(&chunks[..chunks.len() - 1], &[]);
        assert!(TexturePages::read(&Pack::parse(&short).unwrap(), Era::StoneAge).is_err());
    }
}
