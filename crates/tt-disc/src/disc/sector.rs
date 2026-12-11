//! How sectors are stored in an image file, and a reader that hands back their user bytes.

use std::io::{self, Read, Seek, SeekFrom};

use tt_formats::raw::raw_enum;

/// Bytes in a raw CD sector, which is also 1/75 of a second of audio.
pub const RAW_SECTOR_BYTES: usize = 2352;

/// User bytes in a Mode 1 or Mode 2 Form 1 data sector.
pub const DATA_SECTOR_BYTES: usize = 2048;

/// The pattern every raw data sector starts with.
const SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];

/// Bytes of a raw data sector's header after the sync pattern: three of address and the mode.
const HEADER_BYTES: usize = 4;

/// Where a raw sector's header holds its mode.
const MODE_AT: usize = SYNC.len() + HEADER_BYTES - 1;

/// Bytes of the subheader between the header and the user data of a Mode 2 Form 1 sector.
const MODE2_SUBHEADER_BYTES: usize = 8;

raw_enum! {
    /// The mode in a raw data sector's header.
    enum SectorMode(u8) as "sector mode" {
        /// Mode 1: user data straight after the header.
        Mode1 = 1,
        /// Mode 2: a subheader, then user data.
        Mode2 = 2,
    }
}

/// How many sectors the reader fetches from the file at a time.
const WINDOW_SECTORS: u64 = 32;

/// How the user bytes sit inside each stored sector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Layout {
    /// Bytes per sector in the file.
    pub stored: usize,
    /// Offset of the user bytes within a stored sector.
    pub offset: usize,
    /// User bytes per sector.
    pub payload: usize,
}

impl Layout {
    pub const COOKED: Self = Self {
        stored: DATA_SECTOR_BYTES,
        offset: 0,
        payload: DATA_SECTOR_BYTES,
    };
    pub const MODE1_RAW: Self = Self {
        stored: RAW_SECTOR_BYTES,
        offset: SYNC.len() + HEADER_BYTES,
        payload: DATA_SECTOR_BYTES,
    };
    pub const MODE2_FORM1_RAW: Self = Self {
        stored: RAW_SECTOR_BYTES,
        offset: SYNC.len() + HEADER_BYTES + MODE2_SUBHEADER_BYTES,
        payload: DATA_SECTOR_BYTES,
    };
    pub const AUDIO: Self = Self {
        stored: RAW_SECTOR_BYTES,
        offset: 0,
        payload: RAW_SECTOR_BYTES,
    };

    /// The layout a raw data sector's own header gives, or `None` when `sector` does not start
    /// with a sync pattern and a mode of 1 or 2.
    pub fn of_raw_sector(sector: &[u8]) -> Option<Self> {
        if sector.get(..SYNC.len()) != Some(&SYNC) {
            return None;
        }
        match SectorMode::try_from(*sector.get(MODE_AT)?).ok()? {
            SectorMode::Mode1 => Some(Self::MODE1_RAW),
            SectorMode::Mode2 => Some(Self::MODE2_FORM1_RAW),
        }
    }
}

/// Reads the user bytes of a run of sectors, leaving out sector headers and error correction.
#[derive(Debug)]
pub struct SectorReader<R> {
    inner: R,
    layout: Layout,
    base: u64,
    sectors: u64,
    pos: u64,
    window: Vec<u8>,
    window_start: u64,
    scratch: Vec<u8>,
}

impl<R: Read + Seek> SectorReader<R> {
    /// A reader over `sectors` sectors of `inner`, the first stored at byte `base`.
    pub(crate) fn new(inner: R, layout: Layout, base: u64, sectors: u64) -> Self {
        Self {
            inner,
            layout,
            base,
            sectors,
            pos: 0,
            window: Vec::new(),
            window_start: 0,
            scratch: Vec::new(),
        }
    }

    /// How many user bytes the run holds.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.sectors.saturating_mul(self.layout.payload as u64)
    }

    /// Whether the run holds no sectors.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sectors == 0
    }

    fn fill(&mut self) -> io::Result<()> {
        let payload = self.layout.payload as u64;
        let first = self.pos / payload;
        let count = WINDOW_SECTORS.min(self.sectors - first);
        let stored = self.layout.stored;
        self.window.clear();
        self.scratch.resize(to_usize(count) * stored, 0);
        self.inner
            .seek(SeekFrom::Start(self.base + first * stored as u64))?;
        self.inner.read_exact(&mut self.scratch)?;
        let user = self.layout.offset..self.layout.offset + self.layout.payload;
        for sector in self.scratch.chunks_exact(stored) {
            self.window.extend_from_slice(&sector[user.clone()]);
        }
        self.window_start = first * payload;
        Ok(())
    }
}

impl<R: Read + Seek> Read for SectorReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() || self.pos >= self.len() {
            return Ok(0);
        }
        let cached = self.window_start..self.window_start + self.window.len() as u64;
        if !cached.contains(&self.pos) {
            self.fill().inspect_err(|_| self.window.clear())?;
        }
        let from = to_usize(self.pos - self.window_start);
        let take = buf.len().min(self.window.len() - from);
        buf[..take].copy_from_slice(&self.window[from..from + take]);
        self.pos += take as u64;
        Ok(take)
    }
}

impl<R: Read + Seek> Seek for SectorReader<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(delta) => self.len().checked_add_signed(delta),
            SeekFrom::Current(delta) => self.pos.checked_add_signed(delta),
        };
        self.pos = target.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek out of range"))?;
        Ok(self.pos)
    }
}

/// Narrows a length to `usize`, saturating where it cannot fit.
pub(crate) fn to_usize(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::testutil::{pattern, raw_mode1};

    fn read_all(mut reader: impl Read) -> Vec<u8> {
        let mut out = Vec::new();
        reader.read_to_end(&mut out).unwrap();
        out
    }

    #[test]
    fn the_sector_header_picks_the_layout() {
        let mut raw = raw_mode1(&[0; DATA_SECTOR_BYTES]);
        assert_eq!(Layout::of_raw_sector(&raw), Some(Layout::MODE1_RAW));
        raw[MODE_AT] = 2;
        assert_eq!(Layout::of_raw_sector(&raw), Some(Layout::MODE2_FORM1_RAW));
        raw[MODE_AT] = 0;
        assert_eq!(Layout::of_raw_sector(&raw), None);
        assert_eq!(Layout::of_raw_sector(&[0; RAW_SECTOR_BYTES]), None);
        assert_eq!(Layout::of_raw_sector(&SYNC), None);
    }

    #[test]
    fn raw_and_cooked_sectors_read_the_same_bytes() {
        let user = pattern(DATA_SECTOR_BYTES * 70);
        let raw = raw_mode1(&user);
        let cooked = SectorReader::new(Cursor::new(&user), Layout::COOKED, 0, 70);
        assert_eq!(read_all(cooked), user);
        let reader = SectorReader::new(Cursor::new(&raw), Layout::MODE1_RAW, 0, 70);
        assert_eq!(reader.len(), user.len() as u64);
        assert_eq!(read_all(reader), user);
    }

    #[test]
    fn a_run_starts_at_its_base_and_stops_at_its_last_sector() {
        let user = pattern(DATA_SECTOR_BYTES * 8);
        let mut file = vec![7; 100];
        file.extend(raw_mode1(&user));
        let reader = SectorReader::new(Cursor::new(&file), Layout::MODE1_RAW, 100, 5);
        assert_eq!(read_all(reader), user[..DATA_SECTOR_BYTES * 5]);
    }

    #[test]
    fn seeks_land_on_user_bytes() {
        let user = pattern(DATA_SECTOR_BYTES * 40);
        let raw = raw_mode1(&user);
        let mut reader = SectorReader::new(Cursor::new(&raw), Layout::MODE1_RAW, 0, 40);
        let mut buf = [0; 16];
        reader.seek(SeekFrom::End(-16)).unwrap();
        reader.read_exact(&mut buf).unwrap();
        assert_eq!(buf, user[user.len() - 16..]);
        reader.seek(SeekFrom::Start(2040)).unwrap();
        reader.read_exact(&mut buf).unwrap();
        assert_eq!(buf, user[2040..2056]);
        reader.seek(SeekFrom::Current(-32)).unwrap();
        reader.read_exact(&mut buf).unwrap();
        assert_eq!(buf, user[2024..2040]);
        assert!(reader.seek(SeekFrom::Current(-100_000)).is_err());
        reader.seek(SeekFrom::Start(user.len() as u64 + 5)).unwrap();
        assert_eq!(reader.read(&mut buf).unwrap(), 0);
    }

    #[test]
    fn a_file_shorter_than_the_run_is_an_error() {
        let raw = raw_mode1(&pattern(DATA_SECTOR_BYTES * 2));
        let mut reader = SectorReader::new(Cursor::new(&raw), Layout::MODE1_RAW, 0, 3);
        assert!(reader.read_to_end(&mut Vec::new()).is_err());
    }
}
