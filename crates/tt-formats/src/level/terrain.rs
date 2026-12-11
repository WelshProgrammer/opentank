//! The terrain section of a level: the height grid and the height bands.

use super::{Error, check_version, reserved};
use crate::bytes::Reader;
use crate::objects::Band;

/// One byte of the height grid: the height of a map point, from 0 to 31.
///
/// A byte above 31 is refused here. The game keeps the low 6 bits as a signed number, so it
/// reads 32 as −32, and averaging a square's corners can then give a height its band table has
/// no entry for. No point on the retail disc is above 30.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MapPoint(u8);

impl MapPoint {
    /// The highest a point can be.
    pub const MAX_HEIGHT: u8 = 31;

    /// The point of a grid byte, or `None` for a byte above [`MapPoint::MAX_HEIGHT`].
    #[must_use]
    pub fn new(byte: u8) -> Option<Self> {
        (byte <= Self::MAX_HEIGHT).then_some(Self(byte))
    }

    /// The point's height, which is the byte the level holds.
    #[must_use]
    pub fn height(self) -> u8 {
        self.0
    }
}

/// The height grid and the height bands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Terrain<'a> {
    width: u8,
    height: u8,
    points: &'a [u8],
    band_floors: [u8; Band::COUNT],
}

impl<'a> Terrain<'a> {
    /// The longest side the grid may have. The game's map array has 128 points to a row
    /// whatever the level's size.
    pub const MAX_SIDE: u8 = 128;

    /// The highest value a band's floor may have. The game's table of the band of each height
    /// has 32 entries.
    pub const MAX_BAND_FLOOR: u8 = MapPoint::MAX_HEIGHT;

    const HEADER_BYTES: usize = 4;
    const PARAMETER_BYTES: usize = 8;

    /// Which parameter byte holds the floor of each band, lowest band first.
    const PARAMETER_OF_BAND: [usize; Band::COUNT] = [0, 2, 1, 3, 4];

    /// The parameter bytes that hold no floor, which are 0.
    const SPARE_PARAMETERS: std::ops::Range<usize> = Band::COUNT..Self::PARAMETER_BYTES;

    /// A grid of `width` by `height` points, stored x first, with the lowest height of each
    /// band.
    ///
    /// # Errors
    ///
    /// [`Error::MapSize`] for a side above [`Terrain::MAX_SIDE`], [`Error::PointCount`] when
    /// `points` is not `width × height` bytes, [`Error::TerrainPoint`] for a byte above
    /// [`MapPoint::MAX_HEIGHT`], and [`Error::BandFloors`] for floors that fall from one band to
    /// the next or lie above [`Terrain::MAX_BAND_FLOOR`].
    pub fn new(
        width: u8,
        height: u8,
        points: &'a [u8],
        band_floors: [u8; Band::COUNT],
    ) -> Result<Self, Error> {
        if width > Self::MAX_SIDE || height > Self::MAX_SIDE {
            return Err(Error::MapSize { width, height });
        }
        let needed = usize::from(width) * usize::from(height);
        if points.len() != needed {
            return Err(Error::PointCount {
                width,
                height,
                found: points.len(),
            });
        }
        if let Some((index, &value)) = points
            .iter()
            .enumerate()
            .find(|(_, byte)| MapPoint::new(**byte).is_none())
        {
            return Err(Error::TerrainPoint { index, value });
        }
        if !band_floors.is_sorted() || band_floors.iter().any(|floor| *floor > Self::MAX_BAND_FLOOR) {
            return Err(Error::BandFloors(band_floors));
        }
        Ok(Self {
            width,
            height,
            points,
            band_floors,
        })
    }

    /// The grid's width in points.
    #[must_use]
    pub fn width(&self) -> u8 {
        self.width
    }

    /// The grid's height in points.
    #[must_use]
    pub fn height(&self) -> u8 {
        self.height
    }

    /// One byte per map point, `width × height` of them, stored x first: the byte of point
    /// (x, z) is at index `x × height + z`. Every byte is at most [`MapPoint::MAX_HEIGHT`].
    #[must_use]
    pub fn points(&self) -> &'a [u8] {
        self.points
    }

    /// Map point (`x`, `z`), or `None` outside the grid. These are the x and z of object
    /// positions, whose whole parts name the point an object stands on. A water cell's and a
    /// terrain sprite's x and y are the same x and z.
    #[must_use]
    pub fn point(&self, x: u8, z: u8) -> Option<MapPoint> {
        let inside = x < self.width && z < self.height;
        let index = usize::from(x) * usize::from(self.height) + usize::from(z);
        inside
            .then(|| self.points.get(index).copied().and_then(MapPoint::new))
            .flatten()
    }

    /// The lowest height of each of the five bands, lowest band first.
    #[must_use]
    pub fn band_floors(&self) -> [u8; Band::COUNT] {
        self.band_floors
    }
}

/// Reads the two dimensions, the format version, a spare byte, the grid
/// and the eight parameter bytes.
///
/// The game reads a grid of the terrain's own width and height and never compares them with
/// the header's map size, which everything after the terrain walks the grid by. A level where
/// they differ is an error here.
pub(super) fn read<'a>(reader: &mut Reader<'a>, map_size: u8) -> Result<Terrain<'a>, Error> {
    let [width, height, version, spare]: [u8; Terrain::HEADER_BYTES] = reader.array()?;
    check_version("terrain", version)?;
    reserved("byte 3 of the terrain section", spare)?;
    if width > Terrain::MAX_SIDE || height > Terrain::MAX_SIDE {
        return Err(Error::MapSize { width, height });
    }
    if width != map_size || height != map_size {
        return Err(Error::TerrainSize {
            width,
            height,
            map_size,
        });
    }
    let points = reader.bytes(usize::from(width) * usize::from(height))?;
    let parameters: [u8; Terrain::PARAMETER_BYTES] = reader.array()?;
    for spare in &parameters[Terrain::SPARE_PARAMETERS] {
        reserved("a spare terrain parameter", *spare)?;
    }
    let band_floors = Terrain::PARAMETER_OF_BAND.map(|parameter| parameters[parameter]);
    Terrain::new(width, height, points, band_floors)
}
