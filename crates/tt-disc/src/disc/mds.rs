//! Alcohol 120% images: an MDS descriptor with its MDF beside it.
//!
//! An MDS file describes the disc and its MDF file holds the sectors. Only the first session is
//! read, which is every track of a single-session disc. Of a track's mode byte only audio or data
//! is taken; a data track's layout comes from its sector headers.

use std::path::Path;

use super::{Error as DiscError, ImageFormat, RAW_SECTOR_BYTES, Stored, TRACK_NUMBERS, Track, TrackKind};
use tt_formats::bytes::{Reader, Truncated};
use tt_formats::raw::{Unknown, raw_enum};

/// What an MDS descriptor starts with.
const SIGNATURE: &[u8; 16] = b"MEDIA DESCRIPTOR";

/// Where the descriptor's header holds the offset of the first session block.
const SESSION_OFFSET_AT: usize = 80;

/// Offsets into a session block.
mod session {
    pub const BLOCK_COUNT_AT: usize = 10;
    pub const BLOCKS_OFFSET_AT: usize = 20;
}

/// The layout of a track block.
mod track_block {
    pub const BYTES: usize = 80;
    pub const MODE_AT: usize = 0;
    pub const POINT_AT: usize = 4;
    pub const INDEX_OFFSET_AT: usize = 12;
    pub const SECTOR_BYTES_AT: usize = 16;
    pub const START_SECTOR_AT: usize = 36;
    pub const START_OFFSET_AT: usize = 40;
}

/// Offsets into a track's index block.
mod index_block {
    pub const SECTORS_AT: usize = 4;
}

raw_enum! {
    /// The mode byte of a track block.
    enum TrackMode(u8) as "track mode" {
        /// Red Book audio.
        Audio = 169,
        /// Mode 1 data.
        Mode1 = 170,
        /// Mode 2 data.
        Mode2 = 171,
    }
}

impl TrackMode {
    fn kind(self) -> TrackKind {
        match self {
            Self::Audio => TrackKind::Audio,
            Self::Mode1 | Self::Mode2 => TrackKind::Data,
        }
    }
}

/// Why a file is not a usable MDS descriptor.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The file does not start with the MDS signature.
    #[error("the file does not start with \"MEDIA DESCRIPTOR\"")]
    Signature,
    /// The descriptor ends before one of its tables does.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// A track's mode byte is none of audio, Mode 1 and Mode 2.
    #[error("track {track}: {source}")]
    Mode {
        /// The track's number.
        track: u8,
        /// The mode byte.
        source: Unknown,
    },
    /// The descriptor lists no tracks.
    #[error("the descriptor lists no tracks")]
    NoTracks,
}

/// One track block of the descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MdsTrack {
    number: u8,
    kind: TrackKind,
    /// Bytes per sector in the MDF, including any subchannel data.
    sector_bytes: u16,
    /// The track's first sector on the disc.
    start_sector: u32,
    /// Where the track's first sector is in the MDF.
    start_offset: u64,
    sectors: u32,
}

/// Reads the tracks of the first session, in disc order.
fn parse(mds: &[u8]) -> Result<Vec<MdsTrack>, Error> {
    if mds.get(..SIGNATURE.len()) != Some(SIGNATURE) {
        return Err(Error::Signature);
    }
    let session_at = Reader::at(mds, SESSION_OFFSET_AT)?.size()?;
    let block_count = Reader::at(mds, session_at.saturating_add(session::BLOCK_COUNT_AT))?.u8()?;
    let blocks_at = Reader::at(mds, session_at.saturating_add(session::BLOCKS_OFFSET_AT))?.size()?;
    let mut tracks = Vec::new();
    for block in 0..usize::from(block_count) {
        let at = blocks_at.saturating_add(block * track_block::BYTES);
        let field = |offset: usize| Reader::at(mds, at.saturating_add(offset));
        let number = field(track_block::POINT_AT)?.u8()?;
        if !TRACK_NUMBERS.contains(&number) {
            continue;
        }
        let mode = field(track_block::MODE_AT)?.u8()?;
        let mode = TrackMode::try_from(mode).map_err(|source| Error::Mode {
            track: number,
            source,
        })?;
        let index_at = field(track_block::INDEX_OFFSET_AT)?.size()?;
        tracks.push(MdsTrack {
            number,
            kind: mode.kind(),
            sector_bytes: field(track_block::SECTOR_BYTES_AT)?.u16()?,
            start_sector: field(track_block::START_SECTOR_AT)?.u32()?,
            start_offset: field(track_block::START_OFFSET_AT)?.u64()?,
            sectors: Reader::at(mds, index_at.saturating_add(index_block::SECTORS_AT))?.u32()?,
        });
    }
    if tracks.is_empty() {
        return Err(Error::NoTracks);
    }
    Ok(tracks)
}

/// An Alcohol 120% image, opened by its `.mds` descriptor. The MDF is the file beside it with
/// the same name and the extension `.mdf`, in any case.
#[derive(Debug, Clone, Copy)]
pub struct Mds;

impl ImageFormat for Mds {
    const EXTENSION: &'static str = "mds";

    /// Fails with [`DiscError::Io`] when a file cannot be read, [`DiscError::Mds`] when the
    /// descriptor does not parse, and [`DiscError::Image`] when the MDF is missing, stores
    /// sectors of another size than 2,352 bytes, or ends before a track does.
    fn tracks(path: &Path) -> Result<Vec<Track>, DiscError> {
        let bytes = std::fs::read(path).map_err(|source| super::io_at(path, source))?;
        let listed = parse(&bytes).map_err(|source| DiscError::Mds {
            path: path.to_owned(),
            source,
        })?;
        let fail = |reason: String| DiscError::Image {
            path: path.to_owned(),
            reason,
        };
        let name = path.with_extension("mdf");
        let name = name.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let mdf =
            super::beside(path, name).ok_or_else(|| fail(format!("{name} is not beside the descriptor")))?;
        let mdf_bytes = super::file_len(&mdf)?;
        let mut tracks = Vec::with_capacity(listed.len());
        for track in listed {
            if usize::from(track.sector_bytes) != RAW_SECTOR_BYTES {
                return Err(fail(format!(
                    "track {} is stored as {}-byte sectors; only {RAW_SECTOR_BYTES}-byte sectors are read",
                    track.number, track.sector_bytes
                )));
            }
            let bytes = u64::from(track.sectors) * RAW_SECTOR_BYTES as u64;
            if track
                .start_offset
                .checked_add(bytes)
                .is_none_or(|end| end > mdf_bytes)
            {
                return Err(DiscError::Image {
                    path: mdf,
                    reason: format!("the file ends before track {} does", track.number),
                });
            }
            tracks.push(Track {
                number: track.number,
                kind: track.kind,
                start_lba: track.start_sector,
                sectors: track.sectors,
                file: mdf.clone(),
                offset: track.start_offset,
                stored: Stored::Raw,
            });
        }
        Ok(tracks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{MdsEntry, mds};

    #[test]
    fn reads_track_blocks_and_skips_lead_in_points() {
        let entries = [
            MdsEntry {
                number: 1,
                audio: false,
                start_sector: 0,
                start_offset: 0,
                sectors: 20,
            },
            MdsEntry {
                number: 2,
                audio: true,
                start_sector: 170,
                start_offset: 47_040,
                sectors: 3,
            },
        ];
        let tracks = parse(&mds(&entries)).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].kind, TrackKind::Data);
        assert_eq!(tracks[0].sectors, 20);
        assert_eq!(tracks[0].sector_bytes, 2352);
        assert_eq!(
            tracks[1],
            MdsTrack {
                number: 2,
                kind: TrackKind::Audio,
                sector_bytes: 2352,
                start_sector: 170,
                start_offset: 47_040,
                sectors: 3,
            }
        );
    }

    #[test]
    fn rejects_other_files_and_cut_off_descriptors() {
        assert_eq!(parse(b"not a descriptor"), Err(Error::Signature));
        assert_eq!(parse(&[]), Err(Error::Signature));
        let whole = mds(&[MdsEntry {
            number: 1,
            audio: false,
            start_sector: 0,
            start_offset: 0,
            sectors: 1,
        }]);
        for len in SIGNATURE.len()..whole.len() {
            assert!(parse(&whole[..len]).is_err(), "length {len}");
        }
        assert_eq!(parse(&mds(&[])), Err(Error::NoTracks));
        let mut other_mode = whole;
        let first_track_block = 88 + 24 + 3 * track_block::BYTES;
        other_mode[first_track_block] = 172;
        assert!(matches!(parse(&other_mode), Err(Error::Mode { track: 1, .. })));
    }
}
