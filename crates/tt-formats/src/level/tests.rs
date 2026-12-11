use insta::assert_debug_snapshot;

use super::*;
use crate::fixed::Fixed;
use crate::raw::Unknown;

const MAP_SIZE: u8 = 4;

fn le16(value: u16) -> [u8; 2] {
    value.to_le_bytes()
}

/// One in 16.16 fixed point.
const ONE: u32 = Fixed::ONE.0.cast_unsigned();

fn le32(value: u32) -> [u8; 4] {
    value.to_le_bytes()
}

fn header(era: u8, players: u8) -> Vec<u8> {
    vec![
        era,
        era,
        era,
        1,
        0,
        1,
        0,
        0,
        1,
        0,
        MAP_SIZE,
        MAP_SIZE,
        0,
        players,
        FORMAT_VERSION,
    ]
}

fn player(name: &str, last: u8) -> Vec<u8> {
    let mut record: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    record.resize(Player::BYTES, 0);
    record[Player::BYTES - 1] = last;
    record
}

fn terrain() -> Vec<u8> {
    let mut out = vec![MAP_SIZE, MAP_SIZE, FORMAT_VERSION, 0];
    out.extend(0..MAP_SIZE * MAP_SIZE);
    out.extend([0, 4, 2, 8, 14, 0, 0, 0]);
    out
}

fn pool(link: i16, level: u8, kind: u8, edges: &[[u16; 2]], cells: &[[u16; 2]]) -> Vec<u8> {
    let all = || edges.iter().chain(cells);
    let bound = |pick: fn(&[u16; 2]) -> u16, highest: bool| {
        let values = all().map(pick);
        u8::try_from(if highest { values.max() } else { values.min() }.unwrap()).unwrap()
    };
    let mut out = link.to_le_bytes().to_vec();
    out.extend(le16(u16::try_from(edges.len()).unwrap()));
    out.extend(le16(u16::try_from(cells.len()).unwrap()));
    out.extend([level, 0]);
    out.extend([
        bound(|p| p[0], false),
        bound(|p| p[0], true),
        bound(|p| p[1], false),
        bound(|p| p[1], true),
    ]);
    out.extend([kind, 0, 0, 0]);
    for [x, y] in edges.iter().chain(cells) {
        out.extend(le16(*x));
        out.extend(le16(*y));
    }
    out
}

fn end_of_system() -> Vec<u8> {
    let mut out = vec![0; 16];
    out[4] = 9;
    out
}

/// Two systems: one of two pools and one with none.
fn water() -> Vec<u8> {
    let mut out: Vec<u8> = [2, 2, 3, 1, 0, 0, 0, 0, u32::from(FORMAT_VERSION)]
        .into_iter()
        .flat_map(le32)
        .collect();
    out.extend(pool(-1, 5, 1, &[[1, 1], [2, 1]], &[[1, 2]]));
    out.extend(pool(0, 4, 6, &[[2, 2]], &[]));
    out.extend(end_of_system());
    out.extend(end_of_system());
    out
}

/// What the sample level's object section holds, by array number.
struct ObjectCounts {
    loose_parts: u16,
    tanks: u16,
    tank_parts: u16,
}

fn loose_part_record(kind: u8, number: u8) -> Vec<u8> {
    let mut record = vec![0; 36];
    record[..4].copy_from_slice(&le32(9));
    record[4] = 7;
    record[8..12].copy_from_slice(&le32(3 * ONE));
    record[12..16].copy_from_slice(&le32(ONE / 2));
    record[16..20].copy_from_slice(&(-Fixed::ONE.0).to_le_bytes());
    record[20..24].copy_from_slice(&le32(6));
    record[24..30].copy_from_slice(&[1, 0, 2, 0, 3, 0]);
    record[32] = kind;
    record[33] = number;
    record
}

fn objects(counts: &ObjectCounts, part_kind: u8) -> Vec<u8> {
    let mut header_1 = vec![0; 24];
    header_1[0] = 1;
    header_1[5] = FORMAT_VERSION;
    header_1[6] = 1;
    header_1[10..12].copy_from_slice(&le16(counts.loose_parts));
    header_1[12..14].copy_from_slice(&le16(counts.tanks));
    header_1[14..16].copy_from_slice(&le16(counts.tank_parts));
    let mut header_2 = vec![0; 20];
    header_2[8] = 2;
    header_2[10] = FORMAT_VERSION;
    header_2[16..18].copy_from_slice(&le16(2));
    let mut out = [header_1, header_2].concat();
    for index in 0..counts.loose_parts {
        out.extend(loose_part_record(part_kind, u8::try_from(index).unwrap()));
    }
    let mut crane = vec![0; 32];
    for (at, value) in [(0, 5 * ONE), (4, 3 * ONE / 2), (8, 9 * ONE)] {
        crane[at..at + 4].copy_from_slice(&le32(value));
    }
    crane[25] = 6;
    out.extend(crane);
    for _ in 0..counts.tanks {
        let mut group = vec![0; 36];
        group[33] = 2;
        out.extend(group);
    }
    if counts.tanks > 0 {
        for index in 0..counts.tank_parts {
            let mut object = vec![0; 36];
            object[32] = 2;
            object[33] = u8::try_from(index).unwrap() + 40;
            out.extend(object);
        }
    }
    for (x, sprite_type) in [(1_u16, 16_u32), (300, 122)] {
        out.extend(le16(x));
        out.extend(le16(2));
        out.extend(le32(17));
        out.extend(le32(sprite_type));
    }
    out.extend([1, 2, 3, 4, 5, 6, 7, 8]);
    out
}

fn aliases(list: &[(&[u8], u32)]) -> Vec<u8> {
    let mut out = le32(u32::try_from(list.len()).unwrap()).to_vec();
    for (name, number) in list {
        let mut entry = name.to_vec();
        entry.resize(40, 0);
        out.extend(entry);
        out.extend(le32(*number));
    }
    out
}

fn tank_types(types: &[&[(u8, u8)]]) -> Vec<u8> {
    let mut out = vec![u8::try_from(types.len()).unwrap()];
    for parts in types {
        out.push(u8::try_from(parts.len()).unwrap());
        for (kind, number) in *parts {
            out.extend([*number, *kind]);
        }
    }
    out
}

fn argument(kind: u32, size: u32, value: u32, extra: &[u8]) -> Vec<u8> {
    let mut out = [
        le32(kind),
        le32(size),
        le32(u32::try_from(extra.len()).unwrap()),
        le32(value),
    ]
    .concat();
    out.extend_from_slice(extra);
    out
}

fn statement(flag: Option<u32>, kind: u32, arguments: &[Vec<u8>]) -> Vec<u8> {
    let mut out: Vec<u8> = flag.into_iter().flat_map(le32).collect();
    out.extend(le32(kind));
    out.extend(le32(u32::try_from(arguments.len()).unwrap()));
    out.extend(arguments.concat());
    out
}

fn list(statements: &[Vec<u8>]) -> Vec<u8> {
    let mut out = le32(u32::try_from(statements.len()).unwrap()).to_vec();
    out.extend(statements.concat());
    out
}

fn trigger(id: u32, mode: u32, conditions: &[Vec<u8>], actions: &[Vec<u8>], second: &[Vec<u8>]) -> Vec<u8> {
    let body = [
        le32(0).to_vec(),
        le32(u32::try_from(conditions.len()).unwrap()).to_vec(),
        le32(mode).to_vec(),
        conditions.concat(),
        list(actions),
        list(second),
    ]
    .concat();
    let mut out = le32(id).to_vec();
    out.extend(le32(u32::try_from(body.len()).unwrap() + 4));
    out.extend(body);
    out
}

fn trigger_section(triggers: &[Vec<u8>]) -> Vec<u8> {
    let body = triggers.concat();
    let mut out = le32(u32::try_from(triggers.len()).unwrap()).to_vec();
    out.extend(le32(u32::try_from(body.len()).unwrap() + 8));
    out.extend(body);
    out
}

fn sample_triggers() -> Vec<u8> {
    trigger_section(&[
        trigger(
            10,
            1,
            &[
                statement(
                    Some(0),
                    5,
                    &[argument(1, 4, 100, &[]), argument(7, 4, 7, &[9, 9, 9])],
                ),
                statement(Some(1), 90, &[]),
            ],
            &[statement(None, 84, &[argument(3, 4, 12, &[])])],
            &[],
        ),
        trigger(11, 2, &[], &[], &[statement(None, 10, &[])]),
    ])
}

struct Sections {
    header: Vec<u8>,
    players: Vec<u8>,
    terrain: Vec<u8>,
    water: Vec<u8>,
    objects: Vec<u8>,
    aliases: Vec<u8>,
    tank_types: Vec<u8>,
    triggers: Vec<u8>,
}

impl Sections {
    fn sample() -> Self {
        let counts = ObjectCounts {
            loose_parts: 2,
            tanks: 1,
            tank_parts: 2,
        };
        Self {
            header: header(1, 2),
            players: [player("Player1", 3), player("Player2x", 4)].concat(),
            terrain: terrain(),
            water: water(),
            objects: objects(&counts, 3),
            aliases: aliases(&[(b"boulder", 3), (b"sheep1", 70_000)]),
            tank_types: tank_types(&[&[(0, 4), (1, 3), (2, 19), (3, 0)], &[]]),
            triggers: sample_triggers(),
        }
    }

    fn blob(&self) -> Vec<u8> {
        [
            &self.header,
            &self.players,
            &self.terrain,
            &self.water,
            &self.objects,
            &self.aliases,
            &self.tank_types,
            &self.triggers,
        ]
        .into_iter()
        .flatten()
        .copied()
        .collect()
    }

    fn error(&self) -> Error {
        Level::parse(&self.blob()).unwrap_err()
    }
}

#[test]
fn the_header_and_players_read_field_by_field() {
    let blob = Sections::sample().blob();
    let level = Level::parse(&blob).unwrap();
    assert_debug_snapshot!(level.header);
    let names: Vec<&str> = level.players.iter().map(|player| player.name.as_str()).collect();
    assert_eq!(names, ["Player1", "Player2x"]);
    assert_eq!(level.players[1].record[43], 4);
}

#[test]
fn a_players_era_is_byte_36_of_its_record() {
    let with_era = |era: u8| {
        let mut record = [0; Player::BYTES];
        record[36] = era;
        Player {
            name: String::new(),
            record,
        }
        .era_set()
    };
    assert_eq!(with_era(0), Ok(EraSet::StoneAge));
    assert_eq!(with_era(3), Ok(EraSet::Future));
    assert_eq!(with_era(4), Ok(EraSet::Shared));
    assert_eq!(with_era(5).unwrap_err().to_string(), "era set 5 does not exist");
}

/// A 32-byte record with a position of (2, 0.25, 7), turn order 2 and angles 10, −1 and 1,024
/// from `at`, as arrays 2, 10, 13 and 17 hold them.
fn placed_record(at: usize) -> Vec<u8> {
    let mut record = vec![0; 32];
    for (field, value) in [2 * ONE, ONE / 4, 7 * ONE, 2].into_iter().enumerate() {
        record[at + field * 4..at + field * 4 + 4].copy_from_slice(&le32(value));
    }
    record[at + 16..at + 22].copy_from_slice(&[10, 0, 255, 255, 0, 4]);
    record
}

#[test]
fn the_arrays_of_single_things_read_their_places_and_turns() {
    let mut boulder = placed_record(4);
    boulder[..4].copy_from_slice(&le32(8_193));
    let mut sheep = placed_record(4);
    sheep[29] = 4;
    sheep[30..].copy_from_slice(&le16(513));
    let mut wall = placed_record(4);
    wall[28..30].copy_from_slice(&[3, 1]);
    let mut barrel = placed_record(4);
    barrel[28] = 1;
    let mut transmitter = placed_record(0);
    transmitter[24..27].copy_from_slice(&[0, 9, 2]);
    let section = object_section(&[
        (Array::BouldersAndSheep, &[&boulder, &sheep]),
        (Array::Cranes, &[&[0; 32]]),
        (Array::Walls, &[&wall]),
        (Array::Crates, &[&barrel]),
        (Array::TransmittersAndReceivers, &[&transmitter]),
    ]);
    let objects = Objects::parse(&section).unwrap();
    assert!(objects.creates_late_arrays());
    assert_eq!(objects.cranes().len(), 1);
    assert_debug_snapshot!((
        objects.boulders_and_sheep().collect::<Vec<_>>(),
        objects.walls().collect::<Vec<_>>(),
        objects.crates().collect::<Vec<_>>(),
        objects.transmitters_and_receivers().collect::<Vec<_>>(),
    ));

    let mut long = section.clone();
    long.push(0);
    assert_eq!(Objects::parse(&long), Err(Error::Trailing(1)));
    assert!(matches!(
        Objects::parse(&section[..section.len() - 1]),
        Err(Error::Truncated(_))
    ));
}

#[test]
fn a_part_o_matic_reads_its_owner_its_place_and_the_entries_its_count_lists() {
    let mut record = vec![0; 552];
    record[..4].copy_from_slice(&[1, 2, 3, 1]);
    for (field, value) in [2 * ONE, ONE / 4, 7 * ONE, 2].into_iter().enumerate() {
        record[8 + field * 4..12 + field * 4].copy_from_slice(&le32(value));
    }
    record[24..30].copy_from_slice(&[10, 0, 255, 255, 0, 4]);
    record[32..48].copy_from_slice(&[9, 0, 2, 19, 0, 20, 7, 0, 0, 0, 1, 3, 5, 0, 3, 0]);
    let section = object_section(&[(Array::PartOMatics, &[&record])]);
    let objects = Objects::parse(&section).unwrap();
    let [machine] = &objects.part_o_matics().collect::<Vec<_>>()[..] else {
        panic!("one part-o-matic");
    };
    assert_eq!(
        (
            machine.owner.raw(),
            machine.era.raw(),
            machine.count,
            machine.list_bits
        ),
        (1, 2, 3, 1)
    );
    assert_eq!(
        machine.placement.position,
        [2 * ONE, ONE / 4, 7 * ONE].map(|part| Fixed(part.cast_signed()))
    );
    assert_eq!(machine.placement.turn.angles, [10, -1, 1_024]);
    assert_eq!(machine.entries.len(), PartOMatic::ROOM);
    let entry = |unused_0, class, kind, number| Entry {
        unused_0,
        class,
        kind,
        number,
    };
    assert_eq!(
        machine.list(),
        [entry(9, 0, 2, 19), entry(0, 20, 7, 0), entry(0, 0, 1, 3)],
        "the fourth entry is past the count"
    );
    assert_eq!(PartOMatic::ROOM, 130);
}

#[test]
fn a_turn_order_above_6_is_an_error_in_every_array_that_places_a_thing() {
    let order_7 = Unknown {
        what: "turn order",
        value: 7,
    };
    let mut wall = placed_record(4);
    wall[16..20].copy_from_slice(&le32(7));
    let section = object_section(&[(Array::Walls, &[&placed_record(4), &wall])]);
    let error = Objects::parse(&section).unwrap_err();
    assert_eq!(
        error,
        Error::TurnOrder {
            array: Array::Walls,
            index: 1,
            source: order_7
        }
    );
    assert_eq!(
        error.to_string(),
        "record 1 of object array 10: turn order 7 does not exist"
    );

    let mut part = loose_part_record(0, 0);
    part[20..24].copy_from_slice(&le32(7));
    let section = object_section(&[(Array::LooseParts, &[&part])]);
    assert_eq!(
        Objects::parse(&section),
        Err(Error::TurnOrder {
            array: Array::LooseParts,
            index: 0,
            source: order_7
        })
    );
}

#[test]
fn the_terrain_is_a_grid_and_five_band_floors() {
    let blob = Sections::sample().blob();
    let terrain = Level::parse(&blob).unwrap().terrain;
    assert_eq!((terrain.width(), terrain.height()), (MAP_SIZE, MAP_SIZE));
    assert_eq!(terrain.points().len(), 16);
    let height = |x, z| terrain.point(x, z).map(MapPoint::height);
    assert_eq!(height(1, 1), Some(5));
    assert_eq!(height(3, 2), Some(14));
    assert_eq!(height(0, MAP_SIZE), None);
    assert_eq!(height(MAP_SIZE, 0), None);
    assert_eq!(terrain.band_floors(), [0, 2, 4, 8, 14]);
}

#[test]
fn a_height_runs_from_0_to_31() {
    let height = |byte| MapPoint::new(byte).map(MapPoint::height);
    assert_eq!(height(0), Some(0));
    assert_eq!(height(31), Some(31));
    assert_eq!(height(32), None);
    assert_eq!(height(255), None);
}

#[test]
fn water_reads_as_systems_of_pools() {
    let blob = Sections::sample().blob();
    let water = Level::parse(&blob).unwrap().water;
    assert_eq!(water.systems.len(), 2);
    assert_eq!(water.systems[1].len(), 0);
    assert_eq!(water.pools().count(), 2);
    assert_debug_snapshot!(water.systems[0]);
}

#[test]
fn objects_read_as_arrays_with_typed_views() {
    let blob = Sections::sample().blob();
    let objects = Level::parse(&blob).unwrap().objects;
    assert!(objects.creates_late_arrays());
    let lengths: Vec<usize> = Array::ALL
        .into_iter()
        .map(|array| objects.array(array).len())
        .collect();
    assert_eq!(lengths, [2, 0, 1, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 2]);
    assert!(Array::try_from(0).is_err());
    assert!(Array::try_from(20).is_err());
    assert_eq!(Array::try_from(16), Ok(Array::TerrainSprites));
    assert_eq!(objects.array(Array::Unused19).record_bytes(), 4);
    assert_eq!(
        objects.array(Array::Unused19).iter().nth(1),
        Some(&[5, 6, 7, 8][..])
    );
    assert_debug_snapshot!((
        objects.loose_parts(),
        objects.cranes(),
        objects.tanks(),
        objects.tank_parts(),
        objects.terrain_sprites(),
    ));
}

#[test]
fn tank_parts_are_absent_when_there_are_no_tanks() {
    let mut sections = Sections::sample();
    let counts = ObjectCounts {
        loose_parts: 0,
        tanks: 0,
        tank_parts: 5,
    };
    sections.objects = objects(&counts, 0);
    let blob = sections.blob();
    let level = Level::parse(&blob).unwrap();
    assert_eq!(level.objects.tanks().len(), 0);
    assert_eq!(level.objects.tank_parts().len(), 0);
    assert_eq!(level.objects.terrain_sprites().len(), 2);
    assert_eq!(level.aliases.len(), 2);
}

#[test]
fn aliases_tank_types_and_triggers_read_in_order() {
    let blob = Sections::sample().blob();
    let level = Level::parse(&blob).unwrap();
    assert_debug_snapshot!((level.aliases, level.tank_types, level.triggers));
}

#[test]
fn a_blob_cut_short_or_run_long_is_an_error() {
    let blob = Sections::sample().blob();
    for len in 0..blob.len() {
        assert!(Level::parse(&blob[..len]).is_err(), "length {len}");
    }
    let mut longer = blob;
    longer.push(0);
    assert_eq!(Level::parse(&longer), Err(Error::Trailing(1)));
}

/// The error of the sample level after `change` has been made to its sections.
fn error_after(change: impl FnOnce(&mut Sections)) -> Error {
    let mut sections = Sections::sample();
    change(&mut sections);
    sections.error()
}

#[test]
fn other_format_versions_are_refused() {
    let version = |section, found| Error::Version { section, found };
    assert_eq!(error_after(|s| s.header[14] = 12), version("header", 12));
    assert_eq!(error_after(|s| s.terrain[2] = 13), version("terrain", 13));
    assert_eq!(error_after(|s| s.water[32] = 1), version("water", 1));
    assert_eq!(
        error_after(|s| s.objects[5] = 13),
        version("first object header", 13)
    );
    assert_eq!(
        error_after(|s| s.objects[24 + 10] = 0),
        version("second object header", 0)
    );
}

#[test]
fn fields_that_should_be_zero_are_checked() {
    let reserved = |change: fn(&mut Sections)| match error_after(change) {
        Error::Reserved { what, found } => (what, found),
        other => panic!("{other:?}"),
    };
    assert_eq!(reserved(|s| s.header[12] = 1), ("byte 12 of the level header", 1));
    assert_eq!(
        reserved(|s| s.terrain[3] = 9),
        ("byte 3 of the terrain section", 9)
    );
    let last = |s: &mut Sections| *s.terrain.last_mut().unwrap() = 2;
    assert_eq!(reserved(last), ("a spare terrain parameter", 2));
    assert_eq!(
        reserved(|s| s.water[20] = 1),
        ("a spare value of the water header", 1)
    );
    assert_eq!(reserved(|s| s.water[36 + 15] = 3), ("a spare byte of a pool", 3));
    assert_eq!(
        reserved(|s| s.objects[1] = 4),
        ("a spare byte of the object headers", 4)
    );
    assert_eq!(
        reserved(|s| s.objects[24 + 19] = 5),
        ("a spare byte of the object headers", 5)
    );
    assert_eq!(
        reserved(|s| s.triggers[8 + 8] = 6),
        ("the third field of a trigger", 6)
    );
}

#[test]
fn header_values_the_game_has_no_place_for_are_errors() {
    for byte in 0..3 {
        let error = error_after(|s| s.header[byte] = 4);
        assert_eq!(
            error,
            Error::Era(Unknown {
                what: "era",
                value: 4
            })
        );
    }
    assert_eq!(
        error_after(|s| s.header[5] = 2),
        Error::HeaderFlag { index: 2, value: 2 }
    );
    let surrogate = |s: &mut Sections| s.players[..2].copy_from_slice(&56_320_u16.to_le_bytes());
    assert_eq!(error_after(surrogate), Error::PlayerName(0));
}

#[test]
fn terrain_the_game_has_no_room_for_is_an_error() {
    let wide = |s: &mut Sections| {
        s.terrain[0] = 129;
        s.terrain.splice(4..4, vec![0; 125 * 4]);
    };
    assert_eq!(
        error_after(wide),
        Error::MapSize {
            width: 129,
            height: 4
        }
    );
    let narrow = |s: &mut Sections| {
        s.terrain[0] = MAP_SIZE - 1;
        s.terrain.drain(4..4 + usize::from(MAP_SIZE));
    };
    assert_eq!(
        error_after(narrow),
        Error::TerrainSize {
            width: MAP_SIZE - 1,
            height: MAP_SIZE,
            map_size: MAP_SIZE
        }
    );
    assert_eq!(
        error_after(|s| s.header[10] += 1),
        Error::TerrainSize {
            width: MAP_SIZE,
            height: MAP_SIZE,
            map_size: MAP_SIZE + 1
        }
    );
    assert_eq!(
        error_after(|s| s.terrain[4 + 7] = 32),
        Error::TerrainPoint { index: 7, value: 32 }
    );
    let floors = |parameters: [u8; 5]| {
        error_after(|s| {
            let at = s.terrain.len() - 8;
            s.terrain[at..at + 5].copy_from_slice(&parameters);
        })
    };
    assert_eq!(floors([0, 2, 4, 8, 14]), Error::BandFloors([0, 4, 2, 8, 14]));
    assert_eq!(floors([0, 4, 2, 8, 32]), Error::BandFloors([0, 2, 4, 8, 32]));
}

#[test]
fn water_that_disagrees_with_itself_is_an_error() {
    assert_eq!(error_after(|s| s.water[1] = 1), Error::SystemCount(258));
    let count = |at: usize, what| {
        let stated = u32::from(water()[at]) + 1;
        let error = error_after(|s| s.water[at] += 1);
        assert!(
            matches!(error, Error::WaterCount { what: found, stated: count, .. } if found == what && count == stated)
        );
    };
    count(4, "pools");
    count(8, "edge positions");
    count(12, "cell positions");
    assert_eq!(
        error_after(|s| s.water[36 + 9] += 1),
        Error::PoolBounds { pool: 0 }
    );
    let liquid = error_after(|s| s.water[36 + 12] = 7);
    assert!(matches!(liquid, Error::Liquid { pool: 0, .. }), "{liquid:?}");
}

#[test]
fn objects_the_game_has_no_place_for_are_errors() {
    let counts = ObjectCounts {
        loose_parts: 1,
        tanks: 0,
        tank_parts: 0,
    };
    let error = error_after(|s| s.objects = objects(&counts, 4));
    assert!(
        matches!(
            error,
            Error::LoosePart {
                index: 0,
                source: PartError::Kind(_)
            }
        ),
        "{error:?}"
    );

    let crowded = |s: &mut Sections| {
        let sprites_at = s.objects.len() - 8 - 2 * 12;
        s.objects[24 + 16..24 + 18].copy_from_slice(&le16(513));
        let extra = vec![0; 511 * 12];
        s.objects.splice(sprites_at..sprites_at, extra);
    };
    assert_eq!(error_after(crowded), Error::TerrainSprites(513));
}

#[test]
fn aliases_and_tank_types_the_game_has_no_place_for_are_errors() {
    let bad_name = |s: &mut Sections| s.aliases = aliases(&[(b"fine", 1), (&[b'b', 200], 2)]);
    assert_eq!(error_after(bad_name), Error::AliasName(1));
    assert_eq!(error_after(|s| s.aliases[1] = 1), Error::AliasCount(258));

    let kind = error_after(|s| s.tank_types = tank_types(&[&[(1, 0)], &[(4, 0)]]));
    assert!(
        matches!(
            kind,
            Error::TankTypePart {
                tank_type: 1,
                source: PartError::Kind(_)
            }
        ),
        "{kind:?}"
    );
    let number = error_after(|s| s.tank_types = tank_types(&[&[(2, 80)]]));
    assert!(
        matches!(
            number,
            Error::TankTypePart {
                tank_type: 0,
                source: PartError::Number(_)
            }
        ),
        "{number:?}"
    );
    let parts = error_after(|s| s.tank_types = tank_types(&[&[(1, 0); 11]]));
    assert_eq!(
        parts,
        Error::TankTypeParts {
            tank_type: 0,
            parts: 11
        }
    );
    let mut sections = Sections::sample();
    sections.tank_types = tank_types(&[&[(1, 0); 10]]);
    assert!(Level::parse(&sections.blob()).is_ok());
}

#[test]
fn triggers_the_game_cannot_hold_are_errors() {
    let with = |triggers: Vec<u8>| {
        let mut sections = Sections::sample();
        sections.triggers = triggers;
        Level::parse(&sections.blob()).map(|level| level.triggers.len())
    };
    let one =
        |argument: Vec<u8>| trigger_section(&[trigger(1, 1, &[], &[statement(None, 1, &[argument])], &[])]);
    for kind in [0, 2, 8, 258] {
        let error = with(one(argument(kind, 4, 0, &[])));
        let source = Unknown {
            what: "trigger argument type",
            value: kind,
        };
        assert_eq!(error, Err(Error::ArgumentType { trigger: 0, source }));
    }
    assert_eq!(
        with(one(argument(1, 8, 0, &[]))),
        Err(Error::ArgumentSize { trigger: 0, size: 8 })
    );
    for mode in [0, 3] {
        let error = with(trigger_section(&[trigger(1, mode, &[], &[], &[])]));
        assert!(
            matches!(error, Err(Error::TriggerMode { trigger: 0, .. })),
            "{error:?}"
        );
    }
    let wide = trigger_section(&[trigger(1, 1, &[], &[statement(None, 256, &[])], &[])]);
    assert_eq!(
        with(wide),
        Err(Error::StatementType {
            trigger: 0,
            kind: 256
        })
    );

    let plain = || statement(None, 1, &[]);
    let limit = |what, count, limit| {
        Err(Error::TriggerLimit {
            trigger: 0,
            what,
            count,
            limit,
        })
    };
    let conditions = vec![statement(Some(0), 1, &[]); 4];
    assert_eq!(
        with(trigger_section(&[trigger(1, 1, &conditions, &[], &[])])),
        limit("conditions", 4, 3)
    );
    assert_eq!(
        with(trigger_section(&[trigger(1, 1, &[], &vec![plain(); 5], &[])])),
        limit("actions", 5, 4)
    );
    assert_eq!(
        with(trigger_section(&[trigger(1, 1, &[], &[], &vec![plain(); 5])])),
        limit("second actions", 5, 4)
    );
    let crowded = statement(None, 1, &vec![argument(1, 4, 0, &[]); 9]);
    assert_eq!(
        with(trigger_section(&[trigger(1, 1, &[], &[crowded], &[])])),
        limit("arguments in one statement", 9, 8)
    );
    let full = trigger(
        1,
        1,
        &conditions[..3],
        &vec![statement(None, 1, &vec![argument(1, 4, 0, &[]); 8]); 4],
        &vec![plain(); 4],
    );
    assert_eq!(with(trigger_section(&[full])), Ok(1));

    let mut wrong_size = sample_triggers();
    wrong_size[8 + 4] += 1;
    assert!(matches!(
        with(wrong_size),
        Err(Error::TriggerSize { trigger: 0, .. })
    ));
    let mut wrong_length = sample_triggers();
    wrong_length[4] += 1;
    assert!(matches!(
        with(wrong_length),
        Err(Error::TriggerSectionLength { .. })
    ));
    let mut huge_count = trigger_section(&[]);
    huge_count[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(with(huge_count), Err(Error::Truncated(_))));
    assert_eq!(with(trigger_section(&[])), Ok(0));
}

/// Checks that every byte comes back from `T` as itself and serialises and hashes as the bare
/// byte, and that each named type has its own byte.
fn types_keep_their_bytes<T>(named: &[T])
where
    T: From<u8> + Copy + Eq + std::hash::Hash + std::fmt::Debug + serde::Serialize,
    u8: From<T>,
{
    use crate::hash::StableHash;

    for byte in 0..=u8::MAX {
        let kind = T::from(byte);
        assert_eq!(u8::from(kind), byte);
        assert_eq!(postcard::to_stdvec(&kind), postcard::to_stdvec(&byte));
        assert_eq!(kind.stable_hash(), byte.stable_hash());
    }
    let bytes: std::collections::BTreeSet<u8> = named.iter().map(|kind| u8::from(*kind)).collect();
    assert_eq!(bytes.len(), named.len());
    assert!(named.iter().all(|kind| T::from(u8::from(*kind)) == *kind));
}

#[test]
fn a_statement_type_with_no_variant_loads_and_keeps_its_byte() {
    let section = trigger_section(&[trigger(
        1,
        1,
        &[statement(Some(1), 44, &[]), statement(Some(0), 14, &[])],
        &[statement(None, 1, &[])],
        &[statement(None, 255, &[])],
    )]);
    let mut sections = Sections::sample();
    sections.triggers = section;
    let blob = sections.blob();
    let level = Level::parse(&blob).unwrap();
    let conditions = &level.triggers[0].conditions;
    assert_eq!(
        conditions
            .iter()
            .map(|condition| condition.kind)
            .collect::<Vec<_>>(),
        [TriggerCondition::Other(44), TriggerCondition::Other(14)]
    );
    let trigger = &level.triggers[0];
    assert_eq!(
        (trigger.actions[0].kind, trigger.second_actions[0].kind),
        (TriggerAction::Other(1), TriggerAction::Other(255))
    );
    assert_eq!(TriggerCondition::from(90), TriggerCondition::ObjectNearPoint);
    assert_eq!(TriggerAction::from(51), TriggerAction::CloseObject);
    assert_eq!(
        (TriggerCondition::NAMED.len(), TriggerAction::NAMED.len()),
        (29, 61)
    );
    types_keep_their_bytes(&TriggerCondition::NAMED);
    types_keep_their_bytes(&TriggerAction::NAMED);
    assert!(
        TriggerCondition::NAMED
            .iter()
            .all(|condition| matches!(TriggerAction::from(condition.raw()), TriggerAction::Other(_))),
        "conditions and actions share one numbering"
    );
}

#[test]
fn equal_levels_hash_alike() {
    use crate::hash::StableHash;

    let blob = Sections::sample().blob();
    let level = Level::parse(&blob).unwrap();
    assert_eq!(
        level.stable_hash(),
        Level::parse(&blob.clone()).unwrap().stable_hash()
    );
    let mut sections = Sections::sample();
    sections.header[3] = 0;
    let other = sections.blob();
    assert_ne!(level.stable_hash(), Level::parse(&other).unwrap().stable_hash());
}

#[test]
fn the_liquids_in_use_are_the_first_four_flagged() {
    let blob = Sections::sample().blob();
    let mut header = Level::parse(&blob).unwrap().header;
    header.liquids = [true, false, true, true, false, true, true];
    assert_eq!(
        header.liquids_in_use(),
        [Liquid::Lava, Liquid::Mud, Liquid::Acid, Liquid::Oil],
        "a fifth flag set is passed over"
    );
    header.liquids = [false; Header::FLAGS];
    assert_eq!(header.liquids_in_use(), []);
}
