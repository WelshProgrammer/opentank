//! The radar map's picture of the level's ground: 128 × 128 bytes, the byte
//! of map square (x, z) at z × 128 + x.

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::palette::Palette;
use tt_world::{Kind, QuicksandShifts, World};

use super::SIDE;
use crate::team::nearest;

/// The entries of each land ramp less one.
const LAND_STEPS: usize = 48;

/// The first and last colour of the land ramp of each surface 0 to 4.
const LAND: [([i32; 3], [i32; 3]); 5] = [
    ([252, 252, 96], [180, 76, 0]),
    ([80, 176, 28], [24, 72, 12]),
    ([168, 128, 92], [64, 28, 0]),
    ([136, 136, 136], [24, 24, 24]),
    ([252, 252, 252], [180, 180, 180]),
];

/// The first and last colour of the ramp of each liquid 0 to 5, lava to oil. Quicksand, 6,
/// takes a land ramp with a random shift instead.
const LIQUIDS: [([i32; 3], [i32; 3]); 6] = [
    ([168, 0, 0], [252, 0, 0]),
    ([0, 20, 92], [0, 152, 252]),
    ([64, 28, 0], [168, 128, 92]),
    ([120, 144, 164], [192, 220, 232]),
    ([4, 72, 0], [80, 176, 28]),
    ([24, 24, 24], [72, 72, 72]),
];

/// What a slope code adds to a land entry before its shift, by code 0 to 8.
const SLOPE_SHADE: [i32; 9] = [0, 4, -2, -4, 2, 1, -3, -1, 3];

/// What a land entry starts from above the height, and its last value.
const LAND_BASE: i32 = 8;
const LAND_LAST: i32 = 47;

/// The bytes a terrain sprite, a length of wall and a switch put in the picture.
const SPRITE: u8 = 78;
const WALL: u8 = 208;
const SWITCH: u8 = 102;

/// The colour ramps of the ground picture, as palette entries.
struct Ramps {
    land: Vec<Vec<u8>>,
    liquids: Vec<Vec<u8>>,
}

/// A ramp of `steps` + 1 entries from `first`, entry `steps`, to `second`,
/// entry 0. The colour moves by a `steps`th of the difference for each entry, in double
/// precision, and each entry is the palette entry nearest to it with its parts cut toward
/// 0. With no steps the one entry is the first colour.
pub(super) fn ramp(shown: &[[u8; 3]], steps: usize, (first, second): ([i32; 3], [i32; 3])) -> Vec<u8> {
    let mut entries = vec![0; steps + 1];
    let count = f64::from(u32::try_from(steps).unwrap_or(u32::MAX));
    let step: [f64; 3] = std::array::from_fn(|part| f64::from(first[part] - second[part]) / count);
    let mut colour = first.map(f64::from);
    for entry in entries.iter_mut().rev() {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the routine cuts each part toward 0"
        )]
        let cut = colour.map(|part| part.trunc() as i32);
        *entry = nearest(shown, cut);
        for (part, step) in colour.iter_mut().zip(step) {
            *part -= step;
        }
    }
    entries
}

/// The signed height of point (x, z), from the low 6 bits of its record's signed height byte.
fn height(world: &World, x: usize, z: usize) -> i32 {
    let low = i32::from(world.map().record(x, z).bytes()[4] & 63);
    if low >= 32 { low - 64 } else { low }
}

/// The ground picture of `world` in the colours of `palette`, its quicksand shifted by
/// `shifts`.
///
/// 1. The ramps are made: one of 49 entries for each surface 0 to 4, and one more that
///    nothing reads, and one of D + 1 entries for each liquid 0 to 5, D being the greatest
///    depth of a liquid over the ground, its level less the point's height, or 0 with
///    none above 0.
/// 2. Every byte is cleared.
/// 3. Each square, in the order of [`squares`], takes its liquid's colour when it lies in a
///    liquid whose level is not 0 and not below the point's height, and its
///    land's colour otherwise. Liquids 0 to 5 give the entry of their ramp at
///    their depth; quicksand gives the land's colour with its shift from `shifts`.
/// 4. Each map point with a terrain sprite puts 78 in its byte.
/// 5. Each length of wall and each switch puts 208 or 102 in the 2 × 2 block from its
///    map point.
/// 6. The picture is blurred along z for each x and then along x for each z.
///
pub(super) fn picture(world: &World, shifts: &QuicksandShifts, palette: &Palette) -> Vec<u8> {
    let shown = palette.to_display();
    let (n, m) = (
        usize::from(world.map().width()),
        usize::from(world.map().height()),
    );
    let deepest = (0..n)
        .flat_map(|x| (0..m).map(move |z| (x, z)))
        .filter_map(|(x, z)| {
            let wet = world.liquids().at(u8::try_from(x).ok()?, u8::try_from(z).ok()?)?;
            (wet.level != 0).then(|| i32::from(wet.level) - height(world, x, z))
        })
        .max()
        .filter(|deepest| *deepest > 0)
        .map_or(0, |deepest| deepest & 255);
    let ramps = Ramps {
        land: LAND.iter().map(|ends| ramp(&shown, LAND_STEPS, *ends)).collect(),
        liquids: LIQUIDS
            .iter()
            .map(|ends| ramp(&shown, usize::try_from(deepest).unwrap_or(0), *ends))
            .collect(),
    };
    let mut picture = vec![0; SIDE * SIDE];
    for (x, z) in squares(n, m) {
        let byte = square(world, shifts, &ramps, (x, z), (n, m));
        if let Some(at) = picture.get_mut(z * SIDE + x) {
            *at = byte;
        }
    }
    for sprite in world.sprites().iter().filter(|sprite| sprite.in_use()) {
        let (x, z) = sprite.point();
        picture[usize::from(z) * SIDE + usize::from(x)] = SPRITE;
    }
    for object in world.objects().iter().filter(|object| !object.is_gone()) {
        let byte = match object.kind() {
            Kind::Wall => WALL,
            Kind::Switch(_) => SWITCH,
            _ => continue,
        };
        let [x, _, z] = object.matrix().translation().map(|value| value / Fixed::ONE.0);
        let at = i64::from(z) * i64::try_from(SIDE).unwrap_or(0) + i64::from(x);
        for offset in [0, 1, 128, 129] {
            if let Some(pixel) = usize::try_from(at + offset)
                .ok()
                .and_then(|at| picture.get_mut(at))
            {
                *pixel = byte;
            }
        }
    }
    blur(&mut picture, &shown, (n, m), true);
    blur(&mut picture, &shown, (n, m), false);
    picture
}

/// The squares of step 3 of [`picture`] in the order taken, x and z: each z from 0 to
/// `rows` − 2 and within it each x from 0 to `side` − 2, the order the quicksand's shifts
/// were drawn in.
pub(super) fn squares(side: usize, rows: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..rows.saturating_sub(1)).flat_map(move |z| (0..side.saturating_sub(1)).map(move |x| (x, z)))
}

/// The byte of the square at (x, z).
fn square(
    world: &World,
    shifts: &QuicksandShifts,
    ramps: &Ramps,
    (x, z): (usize, usize),
    sides: (usize, usize),
) -> u8 {
    let ground = height(world, x, z);
    let wet = u8::try_from(x)
        .ok()
        .zip(u8::try_from(z).ok())
        .and_then(|(px, pz)| world.liquids().at(px, pz));
    match wet.filter(|wet| wet.level != 0 && ground <= i32::from(wet.level)) {
        Some(wet) if wet.liquid == Liquid::Quicksand => {
            land(world, ramps, (x, z), sides, shifts.at(x, z).unwrap_or(0))
        }
        Some(wet) => {
            let depth = usize::try_from(i32::from(wet.level) - ground).unwrap_or(0);
            ramps.liquids[wet.liquid.index()].get(depth).copied().unwrap_or(0)
        }
        None => land(world, ramps, (x, z), sides, 0),
    }
}

/// The land's colour at (x, z). Inside the edge the slope code at the point gives a shade,
/// times 2 to the power `shift` + 1; on the edge the shade is x. The colour is entry height +
/// 8 + shade, held to 0 to 47, of the ramp of the surface, the band of the square's upper
/// left piece. A surface above 4 gives the slope code, or x on the edge, as the colour.
fn land(world: &World, ramps: &Ramps, (x, z): (usize, usize), (n, m): (usize, usize), shift: i32) -> u8 {
    let record = world.map().record(x, z);
    let inside = x + 2 < n && z + 2 < m;
    let x_byte = u8::try_from(x).unwrap_or(0);
    let (shade, code) = if inside {
        let at = |value: usize| Fixed(i32::try_from(value).unwrap_or(0) << 16);
        let code = world.map().ground_at(at(x), at(z)).slope.raw();
        let shade = SLOPE_SHADE
            .get(usize::from(code))
            .copied()
            .unwrap_or(i32::from(code));
        (shade << (shift + 1), code)
    } else {
        (i32::from(x_byte), x_byte)
    };
    let entry = (height(world, x, z) + LAND_BASE + shade).clamp(0, LAND_LAST);
    let surface = usize::from(record.bytes()[10] & 31) / 4;
    match ramps.land.get(surface) {
        Some(ramp) => ramp[usize::try_from(entry).unwrap_or(0)],
        None => code,
    }
}

/// Blurs each line, along z for each x or along x for each z, read whole: byte i becomes the
/// palette entry nearest to (a + 2b + c) / 4, rounded down in each part, with a, b and c the
/// colours of bytes i − 1, i and i + 1, held to the line. Both ways take the map's second side
/// for the number of lines and its first side for their length.
pub(super) fn blur(picture: &mut [u8], shown: &[[u8; 3]], (side, rows): (usize, usize), along_z: bool) {
    let (lines, length) = (rows, side);
    let at = |line: usize, i: usize| if along_z { i * SIDE + line } else { line * SIDE + i };
    for line in 0..lines.min(SIDE) {
        let read: Vec<u8> = (0..length.min(SIDE)).map(|i| picture[at(line, i)]).collect();
        let Some(last) = read.len().checked_sub(1) else {
            continue;
        };
        for i in 0..read.len() {
            let colour = |byte: u8| shown[usize::from(byte)].map(i32::from);
            let (a, b, c) = (
                colour(read[i.saturating_sub(1)]),
                colour(read[i]),
                colour(read[(i + 1).min(last)]),
            );
            let mixed: [i32; 3] = std::array::from_fn(|part| ((a[part] + 2 * b[part] + c[part]) >> 2) & 255);
            picture[at(line, i)] = nearest(shown, mixed);
        }
    }
}
