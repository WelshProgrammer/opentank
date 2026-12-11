//! The flat pictures: rectangles of texture pages that the game draws in place of a model.
//!
//! The game builds 215 picture models when it starts, each a model of one face on a page of
//! the picture's set. Their rectangles come from the one item of the sprite type chunk, a text
//! file. 209 object types are drawn as a picture, and each terrain sprite type takes the model
//! of one of those types.

#[cfg(test)]
mod tests;

use crate::era::EraSet;
use crate::kali::{Chunk, PackItem};
use crate::lines;
use crate::model::FaceFlags;
use crate::objects::TypeNumber;
use crate::parse::Parse;
use crate::raw::number;
use crate::texture::TexturePage;

number! {
    /// The number of a flat picture.
    pub struct PictureNumber(u8), 215, "flat picture"
}

number! {
    /// The type of a terrain sprite. Type 49 has no model.
    pub struct SpriteType(u8), 123, "terrain sprite type"
}

/// A run of numbers that map onto another run one for one.
#[derive(Clone, Copy)]
struct Run {
    first: u16,
    last: u16,
    onto: u16,
}

const fn run(first: u16, last: u16, onto: u16) -> Run {
    Run { first, last, onto }
}

impl Run {
    fn map(runs: &[Self], number: u16) -> Option<u16> {
        runs.iter()
            .find(|run| (run.first..=run.last).contains(&number))
            .map(|run| run.onto + (number - run.first))
    }
}

/// The pictures of the object types that have one: runs of types, each with the picture of its
/// first type.
const TYPE_PICTURES: &[Run] = &[
    run(56, 56, 0),
    run(70, 70, 189),
    run(85, 99, 72),
    run(193, 194, 1),
    run(223, 223, 190),
    run(224, 239, 94),
    run(328, 328, 3),
    run(330, 330, 4),
    run(347, 347, 191),
    run(357, 357, 113),
    run(358, 378, 117),
    run(470, 470, 6),
    run(485, 485, 192),
    run(488, 512, 140),
    run(567, 567, 174),
    run(570, 570, 173),
    run(572, 572, 176),
    run(574, 574, 175),
    run(577, 592, 11),
    run(616, 618, 27),
    run(622, 654, 30),
    run(655, 655, 64),
    run(657, 657, 65),
    run(679, 679, 63),
    run(685, 685, 66),
    run(697, 704, 165),
    run(705, 709, 67),
    run(710, 716, 87),
    run(717, 719, 110),
    run(720, 722, 114),
    run(723, 724, 138),
    run(725, 725, 173),
    run(880, 885, 177),
    run(886, 890, 184),
    run(891, 891, 193),
    run(895, 895, 194),
    run(919, 923, 195),
    run(924, 932, 201),
    run(975, 979, 210),
];

/// The model numbers the terrain sprite types take: runs of sprite types, each
/// with the model of its first type.
const SPRITE_MODELS: &[Run] = &[
    run(0, 15, 577),
    run(16, 20, 85),
    run(21, 28, 224),
    run(29, 36, 357),
    run(37, 48, 488),
    run(50, 77, 697),
    run(78, 87, 90),
    run(88, 95, 232),
    run(96, 109, 365),
    run(110, 122, 500),
];

/// The pictures of each era's set, as inclusive runs. Every other picture is in the shared
/// set.
const ERA_PICTURES: [(EraSet, &[(u8, u8)]); 4] = [
    (EraSet::StoneAge, &[(0, 0), (72, 86), (189, 189)]),
    (EraSet::Medieval, &[(1, 2), (94, 109), (190, 190)]),
    (EraSet::Modern, &[(3, 4), (113, 113), (117, 137), (191, 191)]),
    (EraSet::Future, &[(5, 7), (140, 164), (192, 192)]),
];

/// The pictures whose face is [`FaceFlags::BLENDED`] as well.
const BLENDED_PICTURES: [u8; 8] = [8, 42, 43, 48, 55, 63, 213, 214];

impl PictureNumber {
    /// The set whose texture pages hold the picture.
    #[must_use]
    pub fn set(self) -> EraSet {
        let within = |runs: &[(u8, u8)]| {
            runs.iter()
                .any(|(first, last)| (*first..=*last).contains(&self.0))
        };
        ERA_PICTURES
            .iter()
            .find(|(_, runs)| within(runs))
            .map_or(EraSet::Shared, |(set, _)| *set)
    }

    /// The flags of the picture model's one face: [`FaceFlags::TEXTURED`] and
    /// [`FaceFlags::PICTURE`], and [`FaceFlags::BLENDED`] for the eight blended pictures.
    #[must_use]
    pub fn flags(self) -> FaceFlags {
        let plain = FaceFlags::TEXTURED.union(FaceFlags::PICTURE);
        if BLENDED_PICTURES.contains(&self.0) {
            plain.union(FaceFlags::BLENDED)
        } else {
            plain
        }
    }
}

impl TypeNumber {
    /// The flat picture an object of this type is drawn as in place of its model, for the 209
    /// types that have one.
    #[must_use]
    pub fn picture(self) -> Option<PictureNumber> {
        let picture = Run::map(TYPE_PICTURES, self.get())?;
        u8::try_from(picture).ok().and_then(PictureNumber::new)
    }
}

impl SpriteType {
    /// The model number of a sprite of this type, which is an object type with a flat picture.
    /// Type 49 has none.
    #[must_use]
    pub fn model(self) -> Option<TypeNumber> {
        Run::map(SPRITE_MODELS, u16::from(self.0)).and_then(|model| TypeNumber::try_from(model).ok())
    }
}

/// A rectangle of a texture page, by its first and last column and its first and last row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rectangle {
    /// The first column.
    pub u0: u8,
    /// The first row.
    pub v0: u8,
    /// The last column.
    pub u1: u8,
    /// The last row, which is the bottom edge of the picture.
    pub v1: u8,
}

impl Rectangle {
    /// The widest and the tallest a picture can be. The game takes each side as a signed byte
    /// plus 1, so a longer side counts as empty.
    pub const MAX_SIDE: u16 = 128;

    /// The rectangle `width` by `height` whose top left corner is column `x` of row `y`, or
    /// `None` when it has no pixels, a side above [`Rectangle::MAX_SIDE`] or a part off the page.
    #[must_use]
    pub fn new(x: u16, y: u16, width: u16, height: u16) -> Option<Self> {
        let side = 1..=Self::MAX_SIDE;
        if !side.contains(&width) || !side.contains(&height) {
            return None;
        }
        Some(Self {
            u0: u8::try_from(x).ok()?,
            v0: u8::try_from(y).ok()?,
            u1: u8::try_from(x.checked_add(width - 1)?).ok()?,
            v1: u8::try_from(y.checked_add(height - 1)?).ok()?,
        })
    }

    /// The width in pixels.
    #[must_use]
    pub fn width(&self) -> u16 {
        u16::from(self.u1 - self.u0) + 1
    }

    /// The height in pixels.
    #[must_use]
    pub fn height(&self) -> u16 {
        u16::from(self.v1 - self.v0) + 1
    }
}

/// One flat picture: what the one face of its picture model holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Picture {
    name: String,
    number: PictureNumber,
    page: u8,
    rectangle: Rectangle,
    added: FaceFlags,
}

impl Picture {
    /// The name the developers' text gives the picture.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The picture's number.
    #[must_use]
    pub fn number(&self) -> PictureNumber {
        self.number
    }

    /// The set whose texture pages hold the picture.
    #[must_use]
    pub fn set(&self) -> EraSet {
        self.number.set()
    }

    /// The texture page, counted from 0 within the picture's set.
    #[must_use]
    pub fn page(&self) -> u8 {
        self.page
    }

    /// The rectangle of the page.
    #[must_use]
    pub fn rectangle(&self) -> Rectangle {
        self.rectangle
    }

    /// The flags of the picture model's face: those it is built with and any added since.
    #[must_use]
    pub fn flags(&self) -> FaceFlags {
        self.number.flags() | self.added
    }

    /// Adds `flags` to the picture model's face, as a level's set-up does to some.
    pub fn add_flags(&mut self, flags: FaceFlags) {
        self.added |= flags;
    }
}

/// What is wrong with one field of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// The line does not have a name and five numbers with commas between them.
    #[error("it has {0} fields where a name and five numbers are expected")]
    Fields(usize),
    /// The name is empty or holds something other than printable ASCII.
    #[error("its name is not printable ASCII")]
    Name,
    /// A number is not a run of decimal digits that fits 16 bits.
    #[error("its {0} is not a whole number")]
    Number(&'static str),
    /// The page is past the last page of the picture's set.
    #[error("it names page {page} of a set of {count}")]
    Page {
        /// The page.
        page: u16,
        /// How many pages the set has.
        count: usize,
    },
    /// The rectangle is empty, reaches off the page or has a side above 128 pixels.
    #[error("its rectangle is {width} by {height} at ({x}, {y})")]
    Rectangle {
        /// The first column.
        x: u16,
        /// The first row.
        y: u16,
        /// The width.
        width: u16,
        /// The height.
        height: u16,
    },
}

/// Why the picture text could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The text holds a byte that is not ASCII.
    #[error("byte {0} of the picture text is not ASCII")]
    NotAscii(usize),
    /// A line is malformed.
    #[error("picture {line}: {fault}")]
    Line {
        /// The line's place among the pictures, from 0.
        line: usize,
        /// What is wrong with it.
        fault: Fault,
    },
    /// The text does not hold one line for each picture.
    #[error("the picture text has {0} lines; the game builds 215 pictures")]
    Count(usize),
    /// Something other than white space follows the `*` that ends the text.
    #[error("the picture text goes on after its end mark")]
    Trailing,
}

/// The 215 flat pictures, in order of their numbers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PictureTable {
    pictures: Vec<Picture>,
}

impl PictureTable {
    /// The names of a line's numbers, in order.
    const NUMBERS: [&'static str; 5] = ["page", "x", "y", "width", "height"];

    /// Fields in a line: the name and the numbers.
    const FIELDS: usize = 1 + Self::NUMBERS.len();

    /// The pictures, in order of their numbers.
    #[must_use]
    pub fn pictures(&self) -> &[Picture] {
        &self.pictures
    }

    /// Picture `number`.
    #[must_use]
    pub fn get(&self, number: PictureNumber) -> &Picture {
        &self.pictures[usize::from(number.get())]
    }

    /// The picture an object of type `number` is drawn as, to change, when its type has one.
    #[must_use]
    pub fn of_type_mut(&mut self, number: TypeNumber) -> Option<&mut Picture> {
        number
            .picture()
            .map(|picture| &mut self.pictures[usize::from(picture.get())])
    }

    /// The picture an object of type `number` is drawn as, when its type has one.
    #[must_use]
    pub fn of_type(&self, number: TypeNumber) -> Option<&Picture> {
        number.picture().map(|picture| self.get(picture))
    }

    fn line(number: PictureNumber, line: &str) -> Result<Picture, Fault> {
        let fields: Vec<&str> = line
            .split(',')
            .map(|field| field.trim_matches([' ', '\t']))
            .collect();
        let Ok([name, numbers @ ..]) = <[&str; Self::FIELDS]>::try_from(fields.as_slice()) else {
            return Err(Fault::Fields(fields.len()));
        };
        if !lines::is_name(name) {
            return Err(Fault::Name);
        }
        let mut values = [0_u16; Self::NUMBERS.len()];
        for ((value, text), what) in values.iter_mut().zip(numbers).zip(Self::NUMBERS) {
            let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
            *value = text.parse().ok().filter(|_| digits).ok_or(Fault::Number(what))?;
        }
        let [page, x, y, width, height] = values;
        let count = TexturePage::count(number.set());
        let page = u8::try_from(page)
            .ok()
            .filter(|page| usize::from(*page) < count)
            .ok_or(Fault::Page { page, count })?;
        let rectangle =
            Rectangle::new(x, y, width, height).ok_or(Fault::Rectangle { x, y, width, height })?;
        Ok(Picture {
            name: name.to_owned(),
            number,
            page,
            rectangle,
            added: FaceFlags::empty(),
        })
    }
}

impl PackItem<'_> for PictureTable {
    const CHUNK: Chunk = Chunk::SpriteTypes;
}

impl Parse<'_> for PictureTable {
    type Error = Error;

    /// Reads the text: one line for each picture, as a name, a page and the x, y, width and
    /// height of a rectangle of the page, with commas between them. A field may have spaces
    /// and tabs around it, a line ends with a line feed and may have a carriage return before
    /// it, and a `*` or the end of the item ends the text. A line of white space alone is
    /// passed over.
    fn parse(item: &[u8]) -> Result<Self, Error> {
        let (lines, rest) = lines::lines(item).map_err(Error::NotAscii)?;
        if !rest.unwrap_or_default().trim_ascii().is_empty() {
            return Err(Error::Trailing);
        }
        if lines.len() != PictureNumber::COUNT {
            return Err(Error::Count(lines.len()));
        }
        let pictures = PictureNumber::all()
            .zip(lines)
            .map(|(number, line)| {
                Self::line(number, line).map_err(|fault| Error::Line {
                    line: usize::from(number.get()),
                    fault,
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { pictures })
    }
}

/// The text of 215 pictures for tests: picture `n` is `rectangle(n)` of `page(n)`, as x, y,
/// width and height.
#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub fn text(page: impl Fn(u8) -> u8, rectangle: impl Fn(u8) -> [u16; 4]) -> Vec<u8> {
    let mut text = String::new();
    for number in PictureNumber::all().map(PictureNumber::get) {
        let [x, y, width, height] = rectangle(number);
        let line = format!(
            "PICTURE_{number} \t,{},{x},{y},{width},{height}\r\n",
            page(number)
        );
        text.push_str(&line);
    }
    text.truncate(text.trim_end().len());
    text.push(lines::END);
    text.into_bytes()
}
