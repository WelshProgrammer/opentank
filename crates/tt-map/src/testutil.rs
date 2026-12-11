//! Synthetic terrain for the tests.

use tt_formats::Parse as _;
use tt_formats::level::Terrain;
use tt_formats::trig::TrigTable;

use crate::map::Map;
use crate::shape::NoShape;

/// Band floors that put two heights in each of the first three bands.
pub(crate) const FLOORS: [u8; 5] = [0, 2, 4, 8, 14];

/// A grid of `width` by `height` points stored x first, with the height `at(x, z)` at each.
pub(crate) fn points(width: u8, height: u8, at: impl Fn(u8, u8) -> u8) -> Vec<u8> {
    (0..width)
        .flat_map(|x| (0..height).map(move |z| (x, z)))
        .map(|(x, z)| at(x, z))
        .collect()
}

/// The map of a synthetic grid before blending.
pub(crate) fn plain(width: u8, height: u8, at: impl Fn(u8, u8) -> u8) -> Result<Map, NoShape> {
    let points = points(width, height, at);
    Map::plain(&Terrain::new(width, height, &points, FLOORS).unwrap())
}

/// The shapes of a map's squares as text: one line for each z, one number for each x.
pub(crate) fn shapes(map: &Map) -> String {
    let mut text = String::new();
    for z in map.square_rows() {
        let row: Vec<String> = map
            .square_columns()
            .map(|x| format!("{:2}", map.at(x, z).shape().get()))
            .collect();
        text.push_str(&row.join(" "));
        text.push('\n');
    }
    text
}

/// Trig tables whose arctangent of 0 to 1 holds `entry(index)` at each index. Every other entry
/// is 0.
pub(crate) fn trig_with(entry: impl Fn(usize) -> u16) -> TrigTable {
    const ENTRY_BYTES: usize = size_of::<u16>();
    let table_bytes = TrigTable::INVERSE_ENTRIES * ENTRY_BYTES;
    let start = TrigTable::BYTES - 2 * table_bytes;
    let mut bytes = vec![0; TrigTable::BYTES];
    let (entries, _) = bytes[start..start + table_bytes].as_chunks_mut::<ENTRY_BYTES>();
    for (index, bytes) in entries.iter_mut().enumerate() {
        *bytes = entry(index).to_le_bytes();
    }
    TrigTable::parse(&bytes).unwrap()
}

/// Trig tables whose arctangent of 0 to 1 holds its own index at each entry, so an angle read
/// from it names the entry.
pub(crate) fn trig() -> TrigTable {
    trig_with(|index| u16::try_from(index).unwrap())
}
