//! The tables a fill looks colours up in, and the palette index it writes for a pixel.

use tt_formats::shade::{LIGHT_TABLES, LightTable, Row};

use crate::error::Error;
use crate::shade::ShadeArray;

/// One of the five tables a polygon's flags can name.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Table<'a> {
    /// The shade array: 224 rows.
    Shades(ShadeArray<'a>),
    /// A light table: 256 rows.
    Light(LightTable<'a>),
}

impl<'a> Table<'a> {
    /// Row `row`, or `None` past the last row of the shade array.
    fn row(&self, row: u8) -> Option<&'a Row> {
        match self {
            Self::Shades(shades) => shades.row(row),
            Self::Light(light) => light.rows().get(usize::from(row)),
        }
    }
}

/// The tables in the order the original keeps them: the shade array,
/// then the four light tables.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tables<'a> {
    pub(crate) shades: ShadeArray<'a>,
    pub(crate) lights: [LightTable<'a>; LIGHT_TABLES],
}

impl<'a> Tables<'a> {
    /// How many tables there are.
    const COUNT: usize = 1 + LIGHT_TABLES;

    /// Table `number`.
    ///
    /// # Errors
    ///
    /// [`Error::Table`] for a number past the last table, where the original takes whatever
    /// follows its five addresses as a sixth.
    pub(crate) fn get(&self, number: u16) -> Result<Table<'a>, Error> {
        match usize::from(number).checked_sub(1) {
            None => Ok(Table::Shades(self.shades)),
            Some(light) => self
                .lights
                .get(light)
                .map(|light| Table::Light(*light))
                .ok_or(Error::Table {
                    number,
                    count: Self::COUNT,
                }),
        }
    }
}

/// What a fill writes for a pixel. With s the pixel's source, which is the polygon's colour or
/// a texel, d the index already on the surface, A(i) the entry of table A at the polygon's
/// shade row and column i, and B(i, d) the entry of table B at row i and column d:
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blend {
    /// A(s): the plain fill and the textured fill.
    Shaded,
    /// A(s), and nothing where s is 0: routine number 6.
    ShadedKeyed,
    /// B(s, d): numbers 8 and 10.
    Mixed,
    /// B(A(s), d): numbers 9 and 11.
    ShadedMixed,
    /// B(s, d), and nothing where s is 0: number 14.
    MixedKeyed,
    /// B(A(s), d), and nothing where s is 0: the flat picture's shaded blend.
    ShadedMixedKeyed,
}

/// A [`Blend`] with the rows it reads.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ink<'a> {
    keyed: bool,
    shade: Option<&'a Row>,
    mix: Option<Table<'a>>,
}

impl<'a> Ink<'a> {
    /// The ink of a polygon drawn with `blend` through tables `a` and `b`. A blend that does
    /// not read table A ignores the shade row.
    ///
    /// # Errors
    ///
    /// [`Error::ShadeRow`] when the blend reads a row of table A that the table does not have.
    pub(crate) fn new(blend: Blend, a: Table<'a>, b: Table<'a>, shade_row: u8) -> Result<Self, Error> {
        let (shaded, mixed) = match blend {
            Blend::Shaded | Blend::ShadedKeyed => (true, false),
            Blend::Mixed | Blend::MixedKeyed => (false, true),
            Blend::ShadedMixed | Blend::ShadedMixedKeyed => (true, true),
        };
        Ok(Self {
            keyed: matches!(
                blend,
                Blend::ShadedKeyed | Blend::MixedKeyed | Blend::ShadedMixedKeyed
            ),
            shade: shaded
                .then(|| a.row(shade_row).ok_or(Error::ShadeRow(shade_row)))
                .transpose()?,
            mix: mixed.then_some(b),
        })
    }

    /// The index to write over `under` for a pixel whose source is `source`, or `None` when
    /// the pixel is passed over.
    ///
    /// # Errors
    ///
    /// [`Error::ShadeRow`] when table B is the shade array and the pixel reads a row past its
    /// last. Which row is read depends on the source alone.
    pub(crate) fn index(&self, source: u8, under: u8) -> Result<Option<u8>, Error> {
        if self.keyed && source == 0 {
            return Ok(None);
        }
        let shaded = self.shade.map_or(source, |row| row[usize::from(source)]);
        match self.mix {
            None => Ok(Some(shaded)),
            Some(table) => table
                .row(shaded)
                .map(|row| Some(row[usize::from(under)]))
                .ok_or(Error::ShadeRow(shaded)),
        }
    }

    /// Whether [`Ink::index`] can refuse a source.
    pub(crate) fn refuses_sources(&self) -> bool {
        matches!(self.mix, Some(Table::Shades(_)))
    }

    /// Writes one pixel, and says whether it did. A source [`Ink::index`] refuses or passes
    /// over leaves it as it was.
    pub(crate) fn put(&self, pixel: &mut u8, source: u8) -> bool {
        if let Ok(Some(index)) = self.index(source, *pixel) {
            *pixel = index;
            return true;
        }
        false
    }

    /// Writes a run of pixels that share one source.
    pub(crate) fn fill(&self, pixels: &mut [u8], source: u8) {
        match (self.mix, self.index(source, 0)) {
            (None, Ok(Some(index))) => pixels.fill(index),
            (None, _) => {}
            (Some(_), _) => pixels.iter_mut().for_each(|pixel| {
                self.put(pixel, source);
            }),
        }
    }
}
