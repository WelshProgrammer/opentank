//! The streams: the WAV files the game plays whole through Miles, beside the samples of the
//! banks.

use std::sync::Arc;

use tt_formats::era::Era;

/// Why a WAV file cannot be played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WaveError {
    /// The file does not start with a `RIFF` header of the `WAVE` form.
    #[error("not a RIFF file of the WAVE form")]
    NotWave,
    /// The file has no whole `fmt ` chunk before its end.
    #[error("no format chunk")]
    NoFormat,
    /// The file has no `data` chunk after its format.
    #[error("no data chunk")]
    NoData,
    /// The samples are of a shape the game's files do not have.
    #[error("format {tag} with {channels} channels of {bits} bits is not 16-bit PCM, mono or stereo")]
    Shape {
        /// The format tag, 1 for PCM.
        tag: u16,
        /// The channels.
        channels: u16,
        /// The bits of a sample.
        bits: u16,
    },
}

/// The samples of a WAV file: signed 16-bit PCM, mono or stereo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wave {
    /// The frames a second.
    pub rate: u32,
    /// Whether a frame holds a left and a right sample.
    pub stereo: bool,
    /// The samples, a frame after a frame.
    pub data: Arc<[i16]>,
}

/// The size of the header of a RIFF file and of a chunk, and of the format chunk's fields
/// that are read.
const RIFF_HEADER: usize = 12;
const CHUNK_HEADER: usize = 8;
const FORMAT_FIELDS: usize = 16;

/// The format tag of PCM and the bits of a sample.
const PCM: u16 = 1;
const BITS: u16 = 16;

impl Wave {
    /// Reads a RIFF file of the WAVE form: the `fmt ` chunk and the `data` chunk after
    /// it, with any other chunk passed over. Data that stops short of its size, or in the
    /// middle of a frame, is played as far as its last whole frame.
    ///
    /// # Errors
    ///
    /// [`WaveError`] when the file is no such file or its samples are not 16-bit PCM in
    /// one or two channels.
    pub fn parse(bytes: &[u8]) -> Result<Self, WaveError> {
        let header = bytes.get(..RIFF_HEADER).ok_or(WaveError::NotWave)?;
        if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
            return Err(WaveError::NotWave);
        }
        let word = |bytes: &[u8], at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let mut format = None;
        let mut rest = &bytes[RIFF_HEADER..];
        while let Some((head, body)) = rest.split_at_checked(CHUNK_HEADER) {
            let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
            let size = usize::try_from(size).unwrap_or(usize::MAX);
            let chunk = &body[..size.min(body.len())];
            match (&head[..4], format) {
                (b"fmt ", _) => {
                    let fields = chunk.get(..FORMAT_FIELDS).ok_or(WaveError::NoFormat)?;
                    let (tag, channels, bits) = (word(fields, 0), word(fields, 2), word(fields, 14));
                    if tag != PCM || bits != BITS || !(1..=2).contains(&channels) {
                        return Err(WaveError::Shape { tag, channels, bits });
                    }
                    let rate = u32::from_le_bytes([fields[4], fields[5], fields[6], fields[7]]);
                    format = Some((rate, channels == 2));
                }
                (b"data", Some((rate, stereo))) => {
                    let frame = if stereo { 4 } else { 2 };
                    let whole = chunk.len() - chunk.len() % frame;
                    let (samples, _) = chunk[..whole].as_chunks::<2>();
                    return Ok(Self {
                        rate,
                        stereo,
                        data: samples.iter().map(|pair| i16::from_le_bytes(*pair)).collect(),
                    });
                }
                _ => {}
            }
            let padded = size.saturating_add(size % 2);
            rest = body.get(padded..).unwrap_or_default();
        }
        Err(if format.is_some() {
            WaveError::NoData
        } else {
            WaveError::NoFormat
        })
    }
}

/// A file the game streams, each in `DATA\AUDIO`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamFile {
    /// `PRTHEAL.WAV`, which [`Sample::MENDED_SILENT`](tt_world::sound::Sample::MENDED_SILENT) starts.
    Heal,
    /// The jingle of a level's end: the win or the loss of the level's era.
    Jingle {
        /// The level's era.
        era: Era,
        /// Whether the keyboard player won.
        won: bool,
    },
}

impl StreamFile {
    /// The file's name in lower case.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Heal => "prtheal.wav",
            Self::Jingle {
                era: Era::StoneAge,
                won: true,
            } => "stnwin.wav",
            Self::Jingle {
                era: Era::StoneAge,
                won: false,
            } => "stnlose.wav",
            Self::Jingle {
                era: Era::Medieval,
                won: true,
            } => "medwin.wav",
            Self::Jingle {
                era: Era::Medieval,
                won: false,
            } => "medlose.wav",
            Self::Jingle {
                era: Era::Modern,
                won: true,
            } => "modwin.wav",
            Self::Jingle {
                era: Era::Modern,
                won: false,
            } => "modlose.wav",
            Self::Jingle {
                era: Era::Future,
                won: true,
            } => "futwin.wav",
            Self::Jingle {
                era: Era::Future,
                won: false,
            } => "futlose.wav",
        }
    }
}

/// Where the streamed files come from.
pub trait Streams {
    /// The samples of `file`, or `None` when it cannot be played.
    fn open(&mut self, file: StreamFile) -> Option<Wave>;
}

/// No files: every stream is silent.
impl Streams for () {
    fn open(&mut self, _file: StreamFile) -> Option<Wave> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(name: [u8; 4], body: &[u8]) -> Vec<u8> {
        let size = u32::try_from(body.len()).unwrap().to_le_bytes();
        let pad = vec![0; body.len() % 2];
        [name.as_slice(), &size, body, &pad].concat()
    }

    fn format(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let block = channels * bits / 8;
        let mut fields = Vec::new();
        fields.extend(tag.to_le_bytes());
        fields.extend(channels.to_le_bytes());
        fields.extend(rate.to_le_bytes());
        fields.extend((rate * u32::from(block)).to_le_bytes());
        fields.extend(block.to_le_bytes());
        fields.extend(bits.to_le_bytes());
        chunk(*b"fmt ", &fields)
    }

    fn riff(chunks: &[Vec<u8>]) -> Vec<u8> {
        let body = chunks.concat();
        let size = u32::try_from(body.len() + 4).unwrap().to_le_bytes();
        [b"RIFF".as_slice(), &size, b"WAVE", &body].concat()
    }

    #[test]
    fn a_wave_file_gives_its_rate_its_channels_and_its_samples() {
        let samples = [1_i16, -2, 300, -400, 5];
        let data: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
        let mono = riff(&[
            format(1, 1, 22_050, 16),
            chunk(*b"LIST", b"odd"),
            chunk(*b"data", &data),
        ]);
        let wave = Wave::parse(&mono).unwrap();
        assert_eq!(
            (wave.rate, wave.stereo, &*wave.data),
            (22_050, false, samples.as_slice())
        );

        let stereo = riff(&[format(1, 2, 44_100, 16), chunk(*b"data", &data)]);
        let wave = Wave::parse(&stereo).unwrap();
        assert!(wave.stereo);
        assert_eq!(
            &*wave.data,
            [1, -2, 300, -400],
            "half a frame at the end is left out"
        );

        let mut short = stereo.clone();
        short.truncate(stereo.len() - 5);
        assert_eq!(
            &*Wave::parse(&short).unwrap().data,
            [1, -2],
            "data that stops short"
        );
    }

    #[test]
    fn a_file_of_another_shape_is_refused() {
        assert_eq!(Wave::parse(b"RIFF"), Err(WaveError::NotWave));
        assert_eq!(Wave::parse(b"RIFF\x04\0\0\0AVI "), Err(WaveError::NotWave));
        assert_eq!(Wave::parse(&riff(&[])), Err(WaveError::NoFormat));
        assert_eq!(
            Wave::parse(&riff(&[chunk(*b"data", &[0; 4])])),
            Err(WaveError::NoFormat)
        );
        assert_eq!(
            Wave::parse(&riff(&[chunk(*b"fmt ", &[0; 8])])),
            Err(WaveError::NoFormat)
        );
        assert_eq!(
            Wave::parse(&riff(&[format(1, 2, 22_050, 16)])),
            Err(WaveError::NoData)
        );
        for (tag, channels, bits) in [(2, 1, 16), (1, 3, 16), (1, 0, 16), (1, 1, 8)] {
            let file = riff(&[format(tag, channels, 22_050, bits), chunk(*b"data", &[0; 4])]);
            assert_eq!(Wave::parse(&file), Err(WaveError::Shape { tag, channels, bits }));
        }
    }

    #[test]
    fn each_era_has_a_jingle_for_a_win_and_one_for_a_loss() {
        let eras = [Era::StoneAge, Era::Medieval, Era::Modern, Era::Future];
        let names: Vec<_> = eras
            .iter()
            .flat_map(|era| [true, false].map(|won| StreamFile::Jingle { era: *era, won }.name()))
            .collect();
        assert_eq!(
            names,
            [
                "stnwin.wav",
                "stnlose.wav",
                "medwin.wav",
                "medlose.wav",
                "modwin.wav",
                "modlose.wav",
                "futwin.wav",
                "futlose.wav"
            ]
        );
        assert_eq!(StreamFile::Heal.name(), "prtheal.wav");
    }
}
