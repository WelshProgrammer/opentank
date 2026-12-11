//! Palettes: 256 colours with 6-bit components.
//!
//! The front end has one and the game has another, in the same form.

use crate::parse::Parse;
use crate::record::{self, Record};

/// Colours in a palette.
pub const COLOURS: usize = 256;

/// Why a palette could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The item is not 256 colours of 3 bytes.
    #[error("the palette is {0} bytes long; it should be 768")]
    WrongSize(usize),
    /// A component is above 63.
    #[error("colour {colour} has the component {value}, above the 6-bit limit of 63")]
    Component {
        /// The colour's index.
        colour: usize,
        /// The component's value.
        value: u8,
    },
}

/// A component above 63.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the component {0} is above the 6-bit limit of 63")]
pub struct BadComponent(pub u8);

/// A colour as the files hold it: red, green and blue, each from 0 to 63.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Colour {
    /// Red.
    pub red: u8,
    /// Green.
    pub green: u8,
    /// Blue.
    pub blue: u8,
}

impl Colour {
    /// The largest value a component takes.
    pub const MAX_COMPONENT: u8 = 63;

    /// What the game multiplies a component by to display it, so 63 becomes 252.
    pub const DISPLAY_SCALE: u8 = 4;

    /// The colour as the game displays it: red, green and blue, each from 0 to 252.
    #[must_use]
    pub fn to_display(self) -> [u8; 3] {
        [self.red, self.green, self.blue].map(|component| component * Self::DISPLAY_SCALE)
    }
}

impl Record for Colour {
    const NAME: &'static str = "palette";
    type Bytes = [u8; 3];
    type Error = BadComponent;

    fn read(&[red, green, blue]: &[u8; 3]) -> Result<Self, BadComponent> {
        match [red, green, blue]
            .into_iter()
            .find(|component| *component > Self::MAX_COMPONENT)
        {
            Some(component) => Err(BadComponent(component)),
            None => Ok(Self { red, green, blue }),
        }
    }
}

/// 256 colours.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Palette {
    colours: Vec<Colour>,
}

impl Palette {
    /// Every colour, by pixel value.
    #[must_use]
    pub fn colours(&self) -> &[Colour] {
        &self.colours
    }

    /// The colour a pixel value stands for.
    #[must_use]
    pub fn colour(&self, index: u8) -> Colour {
        self.colours[usize::from(index)]
    }

    /// The colours as the game displays them.
    #[must_use]
    pub fn to_display(&self) -> Vec<[u8; 3]> {
        self.colours.iter().map(|colour| colour.to_display()).collect()
    }
}

impl Parse<'_> for Palette {
    type Error = Error;

    /// Reads a palette from its 768 bytes.
    fn parse(data: &[u8]) -> Result<Self, Error> {
        let records = record::split::<Colour>(data, COLOURS).map_err(|_| Error::WrongSize(data.len()))?;
        let colours = record::try_read_all(records)
            .map_err(|(colour, BadComponent(value))| Error::Component { colour, value })?;
        Ok(Self { colours })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(red: u8, green: u8, blue: u8) -> Colour {
        Colour { red, green, blue }
    }

    fn ramp() -> Vec<u8> {
        (0..=u8::MAX).flat_map(|i| [i % 64, 63 - i % 64, 0]).collect()
    }

    #[test]
    fn colours_come_back_by_index() {
        let palette = Palette::parse(&ramp()).unwrap();
        assert_eq!(palette.colours().len(), COLOURS);
        assert_eq!(palette.colour(0), rgb(0, 63, 0));
        assert_eq!(palette.colour(65), rgb(1, 62, 0));
        assert_eq!(palette.colour(255), rgb(63, 0, 0));
        let display = palette.to_display();
        assert_eq!(display.len(), COLOURS);
        assert_eq!(display[65], [4, 248, 0]);
        assert_eq!(display[255], [252, 0, 0]);
    }

    #[test]
    fn wrong_sizes_and_8_bit_components_are_errors() {
        let mut bytes = ramp();
        assert_eq!(Palette::parse(&bytes[..767]), Err(Error::WrongSize(767)));
        assert_eq!(Palette::parse(&[]), Err(Error::WrongSize(0)));
        bytes[3 * 7 + 2] = 64;
        assert_eq!(
            Palette::parse(&bytes),
            Err(Error::Component { colour: 7, value: 64 })
        );
    }
}
