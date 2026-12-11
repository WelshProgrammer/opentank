//! Cue sheet parsing.
//!
//! A sheet names one or more image files and the tracks stored in each. Times are
//! `minutes:seconds:frames` at 75 frames a second, counted from the start of the file.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use super::{
    Error as DiscError, FRAMES_PER_SECOND, ImageFormat, SECONDS_PER_MINUTE, Stored, TRACK_NUMBERS, Track,
    TrackKind,
};

/// The index that marks where a track's stored pregap starts.
const PREGAP_INDEX: u8 = 0;

/// The index that marks where a track starts.
const START_INDEX: u8 = 1;

/// A parsed sheet: its files in order, each with at least the tracks it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sheet {
    pub files: Vec<SheetFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SheetFile {
    /// The name as the sheet writes it, relative to the sheet's folder.
    pub name: String,
    /// The file type keyword.
    pub format: FileFormat,
    pub tracks: Vec<SheetTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SheetTrack {
    pub number: u8,
    pub kind: TrackType,
    /// `PREGAP`: sectors of silence in front of the track that no file stores.
    pub unstored_pregap: u32,
    /// `INDEX 00`: where the stored pregap starts, in sectors from the start of the file.
    pub pregap_start: Option<u32>,
    /// `INDEX 01`: where the track starts, in sectors from the start of the file.
    pub start: u32,
}

/// A keyword that names none of a closed set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnknownKeyword;

/// A file's type keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileFormat {
    /// Raw sectors, little-endian audio.
    Binary,
    /// Raw sectors, big-endian audio.
    Motorola,
    /// An AIFF audio file.
    Aiff,
    /// A WAVE audio file.
    Wave,
    /// An MP3 audio file.
    Mp3,
}

impl FromStr for FileFormat {
    type Err = UnknownKeyword;

    fn from_str(word: &str) -> Result<Self, UnknownKeyword> {
        match word.to_ascii_uppercase().as_str() {
            "BINARY" => Ok(Self::Binary),
            "MOTOROLA" => Ok(Self::Motorola),
            "AIFF" => Ok(Self::Aiff),
            "WAVE" => Ok(Self::Wave),
            "MP3" => Ok(Self::Mp3),
            _ => Err(UnknownKeyword),
        }
    }
}

/// A track's type keyword, of the types that are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrackType {
    /// `AUDIO`.
    Audio,
    /// `MODE1/2048`.
    Mode1Cooked,
    /// `MODE1/2352`.
    Mode1Raw,
    /// `MODE2/2352`.
    Mode2Raw,
}

impl TrackType {
    fn kind(self) -> TrackKind {
        match self {
            Self::Audio => TrackKind::Audio,
            Self::Mode1Cooked | Self::Mode1Raw | Self::Mode2Raw => TrackKind::Data,
        }
    }

    fn stored(self) -> Stored {
        match self {
            Self::Mode1Cooked => Stored::Cooked,
            Self::Audio | Self::Mode1Raw | Self::Mode2Raw => Stored::Raw,
        }
    }
}

impl FromStr for TrackType {
    type Err = UnknownKeyword;

    fn from_str(word: &str) -> Result<Self, UnknownKeyword> {
        match word.to_ascii_uppercase().as_str() {
            "AUDIO" => Ok(Self::Audio),
            "MODE1/2048" => Ok(Self::Mode1Cooked),
            "MODE1/2352" => Ok(Self::Mode1Raw),
            "MODE2/2352" => Ok(Self::Mode2Raw),
            _ => Err(UnknownKeyword),
        }
    }
}

/// Why a sheet could not be read: a one-based line number, 0 for the sheet as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The line the problem is on.
    pub line: usize,
    /// What is wrong with it.
    pub reason: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            0 => f.write_str(&self.reason),
            line => write!(f, "line {line}: {}", self.reason),
        }
    }
}

impl std::error::Error for Error {}

struct Open {
    line: usize,
    number: u8,
    kind: TrackType,
    unstored_pregap: u32,
    pregap_start: Option<u32>,
    start: Option<u32>,
}

/// Parses the text of a cue sheet. Commands other than `FILE`, `TRACK`, `PREGAP` and `INDEX`
/// are skipped.
pub(crate) fn parse(text: &str) -> Result<Sheet, Error> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut files: Vec<OpenFile> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let fail = |reason: String| Error { line, reason };
        let raw = raw.trim();
        let (keyword, rest) = raw.split_once(char::is_whitespace).unwrap_or((raw, ""));
        let rest = rest.trim();
        match keyword.to_ascii_uppercase().as_str() {
            "FILE" => {
                let (name, format) =
                    file_arguments(rest).ok_or_else(|| fail(format!("cannot read FILE {rest}")))?;
                files.push((name, format, Vec::new()));
            }
            "TRACK" => {
                let Some((_, _, tracks)) = files.last_mut() else {
                    return Err(fail("TRACK comes before any FILE".into()));
                };
                let mut words = rest.split_whitespace();
                let number = words
                    .next()
                    .and_then(|word| word.parse::<u8>().ok())
                    .filter(|number| TRACK_NUMBERS.contains(number))
                    .ok_or_else(|| fail(format!("bad track number in TRACK {rest}")))?;
                let word = words.next().unwrap_or_default();
                let kind = word.parse().map_err(|UnknownKeyword| {
                    fail(format!("track {number} has the type {word}, which is not read"))
                })?;
                tracks.push(Open {
                    line,
                    number,
                    kind,
                    unstored_pregap: 0,
                    pregap_start: None,
                    start: None,
                });
            }
            "PREGAP" => {
                let track =
                    last_track(&mut files).ok_or_else(|| fail("PREGAP comes before any TRACK".into()))?;
                track.unstored_pregap =
                    time(rest).ok_or_else(|| fail(format!("cannot read PREGAP {rest}")))?;
            }
            "INDEX" => {
                let track =
                    last_track(&mut files).ok_or_else(|| fail("INDEX comes before any TRACK".into()))?;
                let mut words = rest.split_whitespace();
                let number = words.next().and_then(|word| word.parse::<u8>().ok());
                let at = words.next().and_then(time);
                match (number, at) {
                    (Some(PREGAP_INDEX), Some(at)) => track.pregap_start = Some(at),
                    (Some(START_INDEX), Some(at)) => track.start = Some(at),
                    (Some(_), Some(_)) => {}
                    _ => return Err(fail(format!("cannot read INDEX {rest}"))),
                }
            }
            _ => {}
        }
    }
    close(files)
}

type OpenFile = (String, FileFormat, Vec<Open>);

fn last_track(files: &mut [OpenFile]) -> Option<&mut Open> {
    files.last_mut().and_then(|(_, _, tracks)| tracks.last_mut())
}

fn close(files: Vec<OpenFile>) -> Result<Sheet, Error> {
    let mut last_number = 0;
    let mut sheet = Sheet { files: Vec::new() };
    for (name, format, open) in files {
        let mut tracks: Vec<SheetTrack> = Vec::with_capacity(open.len());
        for track in open {
            let fail = |reason: String| Error {
                line: track.line,
                reason,
            };
            let start = track
                .start
                .ok_or_else(|| fail(format!("track {} has no INDEX 01", track.number)))?;
            if track.number <= last_number {
                return Err(fail(format!("track {} is out of order", track.number)));
            }
            let first = track.pregap_start.unwrap_or(start);
            if first > start || tracks.last().is_some_and(|before| before.start > first) {
                return Err(fail(format!(
                    "track {} starts before the one in front of it",
                    track.number
                )));
            }
            last_number = track.number;
            tracks.push(SheetTrack {
                number: track.number,
                kind: track.kind,
                unstored_pregap: track.unstored_pregap,
                pregap_start: track.pregap_start,
                start,
            });
        }
        sheet.files.push(SheetFile { name, format, tracks });
    }
    if sheet.files.iter().all(|file| file.tracks.is_empty()) {
        return Err(Error {
            line: 0,
            reason: "the sheet lists no tracks".into(),
        });
    }
    Ok(sheet)
}

/// Splits `"a name.bin" BINARY`, with or without the quotes, into the name and the type.
fn file_arguments(rest: &str) -> Option<(String, FileFormat)> {
    let (name, format) = match rest.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"')?,
        None => rest.rsplit_once(char::is_whitespace)?,
    };
    let name = name.trim();
    let format = format.trim().parse().ok()?;
    (!name.is_empty()).then(|| (name.to_owned(), format))
}

/// Reads `mm:ss:ff` as a count of sectors.
fn time(text: &str) -> Option<u32> {
    let mut parts = text.trim().split(':').map(|part| part.parse::<u32>().ok());
    let (minutes, seconds, frames) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() || seconds >= SECONDS_PER_MINUTE || frames >= FRAMES_PER_SECOND {
        return None;
    }
    minutes
        .checked_mul(SECONDS_PER_MINUTE)?
        .checked_add(seconds)?
        .checked_mul(FRAMES_PER_SECOND)?
        .checked_add(frames)
}

/// A cue sheet with one `BINARY` file for the disc or one per track. Files the sheet names are
/// looked for beside it, ignoring case.
///
/// The track types read are `MODE1/2352`, `MODE1/2048`, `MODE2/2352` and `AUDIO`. A track ends
/// where the next track's `INDEX 00` or `INDEX 01` is, or at the end of its file. `PREGAP` moves
/// the disc address of every later sector.
#[derive(Debug, Clone, Copy)]
pub struct Cue;

impl ImageFormat for Cue {
    const EXTENSION: &'static str = "cue";

    /// Fails with [`DiscError::Io`] when a file cannot be read, [`DiscError::Cue`] when the
    /// sheet does not parse, and [`DiscError::Image`] when a file is missing, is of a type that
    /// is not read, or ends before a track starts.
    fn tracks(path: &Path) -> Result<Vec<Track>, DiscError> {
        let bytes = std::fs::read(path).map_err(|source| super::io_at(path, source))?;
        let sheet = parse(&String::from_utf8_lossy(&bytes)).map_err(|source| DiscError::Cue {
            path: path.to_owned(),
            source,
        })?;
        let fail = |reason: String| DiscError::Image {
            path: path.to_owned(),
            reason,
        };
        let mut tracks = Vec::new();
        let mut file_lba = 0_u64;
        let mut unstored = 0_u64;
        for file in sheet.files.iter().filter(|file| !file.tracks.is_empty()) {
            if file.format != FileFormat::Binary {
                return Err(fail(format!(
                    "{} is a {:?} file; only BINARY files are read",
                    file.name, file.format
                )));
            }
            let on_disk = super::beside(path, &file.name)
                .ok_or_else(|| fail(format!("{} is not beside the sheet", file.name)))?;
            let Some(stored) = file.tracks.first().map(|track| track.kind.stored()) else {
                continue;
            };
            if file.tracks.iter().any(|track| track.kind.stored() != stored) {
                return Err(fail(format!(
                    "{} mixes 2048-byte and 2352-byte sectors",
                    file.name
                )));
            }
            let file_sectors = super::file_len(&on_disk)? / stored.sector_bytes();
            for (index, track) in file.tracks.iter().enumerate() {
                unstored += u64::from(track.unstored_pregap);
                let start = u64::from(track.start);
                let end = file.tracks.get(index + 1).map_or(file_sectors, |next| {
                    u64::from(next.pregap_start.unwrap_or(next.start))
                });
                let lba = u32::try_from(file_lba + unstored + start).ok();
                let (Some(start_lba), true) = (lba, start < end && end <= file_sectors) else {
                    return Err(DiscError::Image {
                        path: on_disk,
                        reason: format!("the file ends before track {} does", track.number),
                    });
                };
                tracks.push(Track {
                    number: track.number,
                    kind: track.kind.kind(),
                    start_lba,
                    sectors: u32::try_from(end - start).unwrap_or(u32::MAX),
                    file: on_disk.clone(),
                    offset: start * stored.sector_bytes(),
                    stored,
                });
            }
            file_lba += file_sectors;
        }
        Ok(tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE_FILE: &str = "FILE \"disc image.bin\" BINARY\n  TRACK 01 MODE1/2352\n    INDEX 01 00:00:00\n  \
                            TRACK 02 AUDIO\n    PREGAP 00:02:00\n    INDEX 01 00:04:10\n  TRACK 03 AUDIO\n    \
                            INDEX 00 00:10:00\n    INDEX 01 00:12:00\n";

    #[test]
    fn reads_a_single_file_sheet() {
        let sheet = parse(ONE_FILE).unwrap();
        assert_eq!(sheet.files.len(), 1);
        let file = &sheet.files[0];
        assert_eq!(
            (file.name.as_str(), file.format),
            ("disc image.bin", FileFormat::Binary)
        );
        assert_eq!(file.tracks[0].kind, TrackType::Mode1Raw);
        assert_eq!(file.tracks[1].kind, TrackType::Audio);
        assert_eq!(file.tracks[1].unstored_pregap, 150);
        assert_eq!(file.tracks[1].start, 4 * 75 + 10);
        assert_eq!(file.tracks[2].pregap_start, Some(750));
        assert_eq!(file.tracks[2].start, 900);
    }

    #[test]
    fn reads_one_file_per_track_among_other_commands() {
        let text = "\u{feff}REM COMMENT made by hand\r\nCATALOG 0000000000000\r\n\
                    file track01.bin binary\r\n track 1 mode1/2048\r\n  index 1 00:00:00\r\n\
                    FILE \"track 02.bin\" BINARY\r\n TRACK 2 AUDIO\r\n  FLAGS DCP\r\n  INDEX 00 00:00:00\r\n  \
                    INDEX 01 00:02:00\r\nFILE c.wav WAVE\r\n TRACK 3 AUDIO\r\n INDEX 01 00:00:00\r\n";
        let sheet = parse(text).unwrap();
        assert_eq!(sheet.files.len(), 3);
        assert_eq!(sheet.files[0].tracks[0].kind, TrackType::Mode1Cooked);
        assert_eq!(sheet.files[1].name, "track 02.bin");
        assert_eq!(sheet.files[1].tracks[0].pregap_start, Some(0));
        assert_eq!(sheet.files[1].tracks[0].start, 150);
        assert_eq!(sheet.files[2].format, FileFormat::Wave);
        assert_eq!(sheet.files[2].tracks[0].kind, TrackType::Audio);
    }

    #[test]
    fn errors_carry_the_line() {
        let line = |text: &str| parse(text).unwrap_err().line;
        assert_eq!(line("TRACK 01 AUDIO"), 1);
        assert_eq!(line("FILE a.bin BINARY\nINDEX 01 00:00:00"), 2);
        assert_eq!(line("FILE a.bin BINARY\nTRACK 01 AUDIO\nINDEX 01 00:61:00"), 3);
        assert_eq!(line("FILE a.bin BINARY\nTRACK 01 AUDIO\nPREGAP soon"), 3);
        assert_eq!(line("FILE a.bin BINARY\nTRACK 01 AUDIO\n"), 2);
        assert_eq!(line("FILE a.bin BINARY\nTRACK 100 AUDIO\n"), 2);
        let backwards = "FILE a BINARY\nTRACK 1 AUDIO\nINDEX 01 00:05:00\nTRACK 2 AUDIO\nINDEX 01 00:01:00";
        assert_eq!(line(backwards), 4);
        let repeated = "FILE a BINARY\nTRACK 2 AUDIO\nINDEX 01 00:00:00\nTRACK 2 AUDIO\nINDEX 01 00:01:00";
        assert_eq!(line(repeated), 4);
        assert_eq!(line("FILE a.bin BINARY\nTRACK 01 MODE2/2336\n"), 2);
        assert_eq!(line("FILE a.bin CASSETTE\n"), 1);
        assert_eq!(line("REM nothing here"), 0);
        assert_eq!(
            parse("REM nothing here").unwrap_err().to_string(),
            "the sheet lists no tracks"
        );
    }

    #[test]
    fn reads_times() {
        assert_eq!(time("00:02:21"), Some(171));
        assert_eq!(time("01:00:00"), Some(4500));
        assert_eq!(time("00:00:75"), None);
        assert_eq!(time("1:2"), None);
        assert_eq!(time("99999999:00:00"), None);
    }
}
