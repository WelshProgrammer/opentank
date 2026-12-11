//! The wave presets of the liquids: the text the game reads, one line for
//! each preset, in which a number may have a fraction.

#[cfg(test)]
mod tests;

use std::num::NonZeroU8;

use crate::fixed::Fixed;
use crate::kali::{Chunk, PackItem};
use crate::lines;
use crate::parse::Parse;

/// One preset: two waves, one along x and one along z, whose heights are added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct WavePreset {
    /// The angle the x wave starts at, in degrees.
    pub x_angle: i16,
    /// The angle the z wave starts at, in degrees.
    pub z_angle: i16,
    /// The degrees the x angle moves on each step.
    pub x_speed: i16,
    /// The degrees the z angle moves on each step.
    pub z_speed: i16,
    /// The map points the heights repeat after along x.
    pub x_period: NonZeroU8,
    /// The map points the heights repeat after along z.
    pub z_period: NonZeroU8,
    /// The height of the x wave in rows of the surface, as 16.16.
    pub x_amplitude: Fixed,
    /// The height of the z wave in rows of the surface, as 16.16.
    pub z_amplitude: Fixed,
}

/// What is wrong with one field of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// The line does not have a name and eight numbers.
    #[error("it has {0} fields where a name and eight numbers are expected")]
    Fields(usize),
    /// The name is empty or holds something other than printable ASCII.
    #[error("its name is not printable ASCII")]
    Name,
    /// An angle or a speed is not a whole number that fits 16 bits.
    #[error("its {0} is not a whole number of 16 bits")]
    Number(&'static str),
    /// A period is not a whole number from 1 to 255.
    #[error("its {0} is not a whole number from 1 to 255")]
    Period(&'static str),
    /// An amplitude is not a decimal number from 0 up to 32,768 that is a whole number of
    /// 65,536ths.
    #[error("its {0} is not a decimal number of whole 65,536ths")]
    Amplitude(&'static str),
}

/// Why the preset text could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The text holds a byte that is not ASCII.
    #[error("byte {0} of the wave preset text is not ASCII")]
    NotAscii(usize),
    /// The text has no `*` to end its last preset.
    #[error("the wave preset text has no end mark")]
    NoEnd,
    /// A line is malformed.
    #[error("wave preset {line}: {fault}")]
    Line {
        /// The preset's number.
        line: usize,
        /// What is wrong with it.
        fault: Fault,
    },
    /// The text does not hold one line for each preset.
    #[error("the wave preset text has {0} lines before its end mark; the game reads 12")]
    Count(usize),
}

/// The 12 presets, in order of their numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WavePresets([WavePreset; Self::COUNT]);

impl WavePresets {
    /// How many presets the game reads.
    pub const COUNT: usize = 12;

    /// Numbers in a line.
    const NUMBERS: usize = 8;

    /// Presets made up by the caller.
    #[must_use]
    pub const fn new(presets: [WavePreset; Self::COUNT]) -> Self {
        Self(presets)
    }

    /// The presets, in order of their numbers.
    #[must_use]
    pub fn presets(&self) -> &[WavePreset; Self::COUNT] {
        &self.0
    }

    /// A line's name and its eight numbers. The name ends at a comma, or at the white space
    /// before the first number when no comma follows it.
    fn fields(line: &str) -> Result<(&str, [&str; Self::NUMBERS]), Fault> {
        let mut fields: Vec<&str> = line.split(',').map(trim).collect();
        if fields.len() == Self::NUMBERS
            && let Some((name, number)) = fields[0].rsplit_once([' ', '\t'])
        {
            fields[0] = number;
            fields.insert(0, trim(name));
        }
        match <[&str; Self::NUMBERS + 1]>::try_from(fields.as_slice()) {
            Ok([name, numbers @ ..]) => Ok((name, numbers)),
            Err(_) => Err(Fault::Fields(fields.len())),
        }
    }

    fn line(line: &str) -> Result<WavePreset, Fault> {
        let (name, numbers) = Self::fields(line)?;
        if !lines::is_name(name) {
            return Err(Fault::Name);
        }
        let [
            x_angle,
            z_angle,
            x_speed,
            z_speed,
            x_period,
            z_period,
            x_amplitude,
            z_amplitude,
        ] = numbers;
        let whole = |text: &str, what| text.parse::<i16>().map_err(|_| Fault::Number(what));
        let period = |text: &str, what| text.parse::<NonZeroU8>().map_err(|_| Fault::Period(what));
        let amplitude = |text: &str, what| sixteen_sixteen(text).ok_or(Fault::Amplitude(what));
        Ok(WavePreset {
            x_angle: whole(x_angle, "x angle")?,
            z_angle: whole(z_angle, "z angle")?,
            x_speed: whole(x_speed, "x speed")?,
            z_speed: whole(z_speed, "z speed")?,
            x_period: period(x_period, "x period")?,
            z_period: period(z_period, "z period")?,
            x_amplitude: amplitude(x_amplitude, "x amplitude")?,
            z_amplitude: amplitude(z_amplitude, "z amplitude")?,
        })
    }
}

/// A field without the spaces and tabs around it.
fn trim(field: &str) -> &str {
    field.trim_matches([' ', '\t'])
}

/// A decimal number such as `2.5` as 16.16, or `None` when it is not digits with at most one
/// point among them, does not fit, or is not a whole number of 65,536ths.
fn sixteen_sixteen(text: &str) -> Option<Fixed> {
    const TEN: i64 = 10;
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) {
        return None;
    }
    let one = i64::from(Fixed::ONE.0);
    let whole = i64::from(whole.parse::<u16>().ok()?) * one;
    let scale = TEN.checked_pow(u32::try_from(fraction.len()).ok()?)?;
    let parts = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<i64>().ok()?.checked_mul(one)?
    };
    if parts % scale != 0 {
        return None;
    }
    i32::try_from(whole + parts / scale).ok().map(Fixed)
}

impl PackItem<'_> for WavePresets {
    const CHUNK: Chunk = Chunk::WaterPresets;
}

impl Parse<'_> for WavePresets {
    type Error = Error;

    /// Reads the text: 12 lines, each a name and then the x angle, z angle, x speed, z speed,
    /// x period, z period, x amplitude and z amplitude with commas between them. A field may
    /// have spaces and tabs around it, a line ends with a line feed and may have a carriage
    /// return before it, and a `*` ends the twelfth line. What follows the `*` is not read,
    /// as the game does not read it.
    fn parse(item: &[u8]) -> Result<Self, Error> {
        let (lines, rest) = lines::lines(item).map_err(Error::NotAscii)?;
        rest.ok_or(Error::NoEnd)?;
        let lines =
            <[&str; Self::COUNT]>::try_from(lines.as_slice()).map_err(|_| Error::Count(lines.len()))?;
        let mut presets = Vec::with_capacity(Self::COUNT);
        for (line, text) in lines.into_iter().enumerate() {
            presets.push(Self::line(text).map_err(|fault| Error::Line { line, fault })?);
        }
        <[WavePreset; Self::COUNT]>::try_from(presets)
            .map(Self)
            .map_err(|presets| Error::Count(presets.len()))
    }
}

/// Twelve presets with no height and no speed, for tests.
#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub fn still() -> WavePresets {
    WavePresets::new(
        [WavePreset {
            x_angle: 0,
            z_angle: 0,
            x_speed: 0,
            z_speed: 0,
            x_period: NonZeroU8::MIN,
            z_period: NonZeroU8::MIN,
            x_amplitude: Fixed::ZERO,
            z_amplitude: Fixed::ZERO,
        }; WavePresets::COUNT],
    )
}

/// The text of `presets` for tests, with a line after the end mark that is not a preset.
/// Amplitudes are written to four decimal places.
#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub fn text(presets: &[WavePreset; WavePresets::COUNT]) -> Vec<u8> {
    let decimal = |value: Fixed| format!("{:.4}", value.to_f64());
    let lines: Vec<String> = presets
        .iter()
        .enumerate()
        .map(|(number, preset)| {
            format!(
                "WAVE_{number}\t\t,{:4},{:4},{:3},{:3},{:3},{:3}, {}, {}",
                preset.x_angle,
                preset.z_angle,
                preset.x_speed,
                preset.z_speed,
                preset.x_period,
                preset.z_period,
                decimal(preset.x_amplitude),
                decimal(preset.z_amplitude),
            )
        })
        .collect();
    format!("{}*\r\n\r\nname, angles, speeds\r\n", lines.join("\r\n")).into_bytes()
}
