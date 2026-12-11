//! The water section of a level.

use std::convert::Infallible;

use super::{Error, check_version, reserved};
use crate::bytes::Reader;
use crate::liquid::Liquid;
use crate::record::{self, Fields, Record};

/// A position on the map grid, as the water lists hold it. The y is the map's z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridPosition {
    /// The x of the map point.
    pub x: u16,
    /// The y of the map point.
    pub y: u16,
}

impl GridPosition {
    const X_AT: usize = 0;
    const Y_AT: usize = 2;
}

impl Record for GridPosition {
    const NAME: &'static str = "position list";
    type Bytes = [u8; 4];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            x: bytes.u16_at::<{ Self::X_AT }>(),
            y: bytes.u16_at::<{ Self::Y_AT }>(),
        })
    }
}

/// The box around a pool's two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bounds {
    /// The lowest x.
    pub min_x: u8,
    /// The highest x.
    pub max_x: u8,
    /// The lowest y.
    pub min_y: u8,
    /// The highest y.
    pub max_y: u8,
}

impl Bounds {
    /// The box around `positions`, or `None` when there are none or one lies past 255.
    fn around<'a>(positions: impl IntoIterator<Item = &'a GridPosition>) -> Option<Self> {
        positions
            .into_iter()
            .try_fold(None, |bounds: Option<Self>, position| {
                let x = u8::try_from(position.x).ok()?;
                let y = u8::try_from(position.y).ok()?;
                let bounds = bounds.unwrap_or(Self {
                    min_x: x,
                    max_x: x,
                    min_y: y,
                    max_y: y,
                });
                Some(Some(Self {
                    min_x: bounds.min_x.min(x),
                    max_x: bounds.max_x.max(x),
                    min_y: bounds.min_y.min(y),
                    max_y: bounds.max_y.max(y),
                }))
            })
            .flatten()
    }
}

/// The 16-byte record at the head of a pool.
struct PoolRecord {
    link: i16,
    edge_count: u16,
    cell_count: u16,
    level: u8,
    beside: u8,
    bounds: Bounds,
    liquid: u8,
    spare: [u8; 3],
}

impl PoolRecord {
    const LINK_AT: usize = 0;
    const EDGE_COUNT_AT: usize = 2;
    const CELL_COUNT_AT: usize = 4;
    const LEVEL_AT: usize = 6;
    const BESIDE_AT: usize = 7;
    const MIN_X_AT: usize = 8;
    const MAX_X_AT: usize = 9;
    const MIN_Y_AT: usize = 10;
    const MAX_Y_AT: usize = 11;
    const LIQUID_AT: usize = 12;
    const SPARE_AT: usize = 13;
}

impl Record for PoolRecord {
    const NAME: &'static str = "pool";
    type Bytes = [u8; 16];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            link: bytes.i16_at::<{ Self::LINK_AT }>(),
            edge_count: bytes.u16_at::<{ Self::EDGE_COUNT_AT }>(),
            cell_count: bytes.u16_at::<{ Self::CELL_COUNT_AT }>(),
            level: bytes.u8_at::<{ Self::LEVEL_AT }>(),
            beside: bytes.u8_at::<{ Self::BESIDE_AT }>(),
            bounds: Bounds {
                min_x: bytes.u8_at::<{ Self::MIN_X_AT }>(),
                max_x: bytes.u8_at::<{ Self::MAX_X_AT }>(),
                min_y: bytes.u8_at::<{ Self::MIN_Y_AT }>(),
                max_y: bytes.u8_at::<{ Self::MAX_Y_AT }>(),
            },
            liquid: bytes.u8_at::<{ Self::LIQUID_AT }>(),
            spare: bytes.bytes_at::<{ Self::SPARE_AT }, 3>(),
        })
    }
}

/// One pool: a 16-byte record and two lists of map positions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pool {
    /// The index of another pool, or −1.
    pub link: i16,
    /// A level from 1 to 24 on the retail disc. It mostly falls by one from each pool of a
    /// system to the next.
    pub level: u8,
    /// Not 0 on a pool another pool's link names: one beside the pool before it, for a body
    /// that splits as it falls. The game does not make it the inner pool of the one before.
    pub beside: u8,
    /// The box around the pool's two lists.
    pub bounds: Bounds,
    /// What the pool is filled with.
    pub liquid: Liquid,
    /// The pool's edge, which the game links into a ring.
    pub edges: Vec<GridPosition>,
    /// The pool's cells.
    pub cells: Vec<GridPosition>,
}

/// The water of a level: systems, each a chain of pools.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Water {
    /// The header's fifth value: how many pieces the game makes of the squares the first pool
    /// of each system covers.
    pub piece_count: u32,
    /// The systems, each with its pools in file order.
    pub systems: Vec<Vec<Pool>>,
}

impl Water {
    /// The most systems a level has: the game reads only the low byte of the count.
    pub const MAX_SYSTEMS: u32 = 255;

    /// Every pool of every system, in file order.
    pub fn pools(&self) -> impl Iterator<Item = &Pool> {
        self.systems.iter().flatten()
    }
}

/// The 36-byte header of the section: nine 32-bit values.
struct Header {
    systems: u32,
    pools: u32,
    edges: u32,
    cells: u32,
    piece_count: u32,
    spare: [u32; 3],
    version: u8,
}

impl Header {
    const SYSTEMS_AT: usize = 0;
    const POOLS_AT: usize = 4;
    const EDGES_AT: usize = 8;
    const CELLS_AT: usize = 12;
    const PIECE_COUNT_AT: usize = 16;
    const SPARE_0_AT: usize = 20;
    const SPARE_1_AT: usize = 24;
    const SPARE_2_AT: usize = 28;
    const VERSION_AT: usize = 32;
}

impl Record for Header {
    const NAME: &'static str = "water header";
    type Bytes = [u8; 36];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            systems: bytes.u32_at::<{ Self::SYSTEMS_AT }>(),
            pools: bytes.u32_at::<{ Self::POOLS_AT }>(),
            edges: bytes.u32_at::<{ Self::EDGES_AT }>(),
            cells: bytes.u32_at::<{ Self::CELLS_AT }>(),
            piece_count: bytes.u32_at::<{ Self::PIECE_COUNT_AT }>(),
            spare: [
                bytes.u32_at::<{ Self::SPARE_0_AT }>(),
                bytes.u32_at::<{ Self::SPARE_1_AT }>(),
                bytes.u32_at::<{ Self::SPARE_2_AT }>(),
            ],
            version: bytes.u8_at::<{ Self::VERSION_AT }>(),
        })
    }
}

fn check_count(what: &'static str, stated: u32, actual: usize) -> Result<(), Error> {
    if usize::try_from(stated) == Ok(actual) {
        Ok(())
    } else {
        Err(Error::WaterCount { what, stated, actual })
    }
}

/// Reads one pool, or `None` at the record with no edges that ends a system and has no lists:
/// the record, the edge list and the cell list.
fn read_pool(reader: &mut Reader<'_>, pool: usize) -> Result<Option<Pool>, Error> {
    let record: PoolRecord = record::read(&reader.array()?);
    if record.edge_count == 0 {
        return Ok(None);
    }
    for spare in record.spare {
        reserved("a spare byte of a pool", spare)?;
    }
    let edges: Vec<GridPosition> =
        record::read_all(reader.records::<GridPosition>(usize::from(record.edge_count))?);
    let cells: Vec<GridPosition> =
        record::read_all(reader.records::<GridPosition>(usize::from(record.cell_count))?);
    if Bounds::around(edges.iter().chain(&cells)) != Some(record.bounds) {
        return Err(Error::PoolBounds { pool });
    }
    Ok(Some(Pool {
        link: record.link,
        level: record.level,
        beside: record.beside,
        bounds: record.bounds,
        liquid: Liquid::try_from(record.liquid).map_err(|source| Error::Liquid { pool, source })?,
        edges,
        cells,
    }))
}

/// Reads the header and every system's chain of pools, which the original then links
/// outward.
pub(super) fn read(reader: &mut Reader<'_>) -> Result<Water, Error> {
    let header: Header = record::read(&reader.array()?);
    check_version("water", header.version)?;
    for spare in header.spare {
        reserved("a spare value of the water header", spare)?;
    }
    if header.systems > Water::MAX_SYSTEMS {
        return Err(Error::SystemCount(header.systems));
    }
    let mut systems = Vec::new();
    let mut pool_count = 0;
    for _ in 0..header.systems {
        let mut pools = Vec::new();
        while let Some(pool) = read_pool(reader, pool_count)? {
            pools.push(pool);
            pool_count += 1;
        }
        systems.push(pools);
    }
    let water = Water {
        piece_count: header.piece_count,
        systems,
    };
    check_count("pools", header.pools, pool_count)?;
    check_count(
        "edge positions",
        header.edges,
        water.pools().map(|pool| pool.edges.len()).sum(),
    )?;
    check_count(
        "cell positions",
        header.cells,
        water.pools().map(|pool| pool.cells.len()).sum(),
    )?;
    Ok(water)
}
