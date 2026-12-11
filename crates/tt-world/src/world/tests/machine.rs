use tt_formats::era::EraSet;
use tt_formats::level::Entry;
use tt_formats::objects::{Part, radar_type_number};

use super::pull::LOOSE;
use super::*;
use crate::animation::shared;
use crate::machine::{Machine, SheepState};
use crate::object::{PartBits, Pickup, Side};
use tt_formats::pickup::PickupType;

/// The types of the hopper, the ring and the funnel of era 0.
const HOPPER_TYPE: u16 = 61;
const RING_TYPE: u16 = 62;
const FUNNEL_TYPE: u16 = 63;

/// How high the ring and the hopper of these tests are.
pub(super) const RING_HEIGHT: i32 = ONE / 2;
const HOPPER_HEIGHT: i32 = 2 * ONE;

/// Where the part-o-matic of these tests stands.
pub(super) const X: i32 = 10 * ONE;
pub(super) const Z: i32 = 8 * ONE;

/// A part-o-matic of player 0 and era 0, with the objects it is made of.
pub(super) struct Made {
    pub(super) pack: Pack,
    pub(super) world: World,
    pub(super) machine: usize,
    pub(super) ring: usize,
    pub(super) hopper: usize,
    pub(super) funnel: usize,
}

impl Made {
    pub(super) fn record(&self) -> Machine {
        self.world.machine_at(self.machine).unwrap()
    }

    pub(super) fn change(&mut self, change: impl FnOnce(&mut Machine)) {
        self.world.change_machine(self.machine, change);
    }

    /// One step of the machine alone.
    pub(super) fn step(&mut self) {
        self.world.step_machine(self.machine, &self.pack.tables());
    }

    /// Gives the machine the stock for one entry and the progress that builds it on the
    /// next step, and takes that step.
    pub(super) fn build_next(&mut self) {
        self.change(|record| {
            record.stock = 2;
            record.progress = 400;
        });
        self.step();
    }

    pub(super) fn alive(&self) -> usize {
        let alive = |object: &&Object| !object.is_gone();
        self.world.objects().iter().filter(alive).count()
    }

    /// The object a hit by the mover `index` on `piece` of the machine is handed on for.
    pub(super) fn touch(&mut self, index: usize, piece: usize) {
        let pair = [(index, index), (self.machine, piece)];
        self.world.hand_on(pair, &self.pack.tables());
    }
}

/// A flat map of 24 points a side at height 2.
pub(super) fn wide_map() -> Map {
    const SIDE: u8 = 24;
    let points = vec![2; usize::from(SIDE) * usize::from(SIDE)];
    Map::plain(&Terrain::new(SIDE, SIDE, &points, [0, 2, 4, 8, 14]).unwrap()).unwrap()
}

/// A record of `Array::PartOMatics` for a machine of player 0 and era 0 at ([`X`], [`Z`]).
pub(super) fn record(y_angle: i16, list_bits: u8, entries: &[[u8; 4]]) -> Vec<u8> {
    let mut record = vec![0; 552];
    record[2] = u8::try_from(entries.len()).unwrap();
    record[3] = list_bits;
    put_place(&mut record, 8, [X, 0, Z], 2, [0, y_angle, 0]);
    record[32..32 + 4 * entries.len()].copy_from_slice(entries.as_flattened());
    record
}

/// A pack in which engines are of era 1 and every other part of era 0, with the boxes of
/// the machine's pieces and of wheels 0 and engine 0.
pub(super) fn pack() -> Pack {
    Pack {
        eras: Eras::parse(&eras_item(|kind, _| u8::from(kind == 1))).unwrap(),
        ..Pack::round(&[
            (HOPPER_TYPE, [-384, 0, -384], [384, 512, 384]),
            (RING_TYPE, [-960, 0, -960], [960, 128, 960]),
            (FUNNEL_TYPE, [-256, 0, -256], [256, 1_024, 256]),
            (0, [-100, -20, -90], [100, 60, 90]),
            (8, [-50, -10, -50], [50, 40, 50]),
        ])
    }
}

/// The machine of `record` on flat ground, with the objects of `others`.
pub(super) fn machine_among(record: &[u8], others: &[(Array, &[&[u8]])]) -> Made {
    let pack = pack();
    let mut arrays = others.to_vec();
    let records: [&[u8]; 1] = [record];
    arrays.push((Array::PartOMatics, &records));
    let world = world_of(wide_map(), &arrays, &[player(0)], &pack).unwrap();
    let find = |kind: fn(&Kind) -> bool| {
        let objects = world.objects().iter();
        objects.clone().position(|object| kind(&object.kind())).unwrap()
    };
    Made {
        machine: find(|kind| matches!(kind, Kind::Machine(_))),
        ring: find(|kind| *kind == Kind::Ring),
        hopper: find(|kind| *kind == Kind::Hopper),
        funnel: find(|kind| *kind == Kind::Funnel),
        pack,
        world,
    }
}

pub(super) fn machine(y_angle: i16, list_bits: u8, entries: &[[u8; 4]]) -> Made {
    machine_among(&record(y_angle, list_bits, entries), &[])
}

pub(super) const WHEELS: [u8; 4] = [0, 0, 0, 0];
pub(super) const ENGINE: [u8; 4] = [0, 0, 1, 0];

#[test]
fn a_part_o_matic_is_a_holder_with_a_ring_and_a_hopper_and_a_funnel_before_it() {
    let made = machine(0, 1, &[WHEELS]);
    let world = &made.world;
    let object = |index: usize| &world.objects()[index];
    let number = ObjectNumber::new;
    let place = |index: usize| object(index).world.translation();

    let holder = object(made.machine);
    assert_eq!(
        world.part_o_matic(Player::new(0)),
        number(made.machine),
        "its owner's machine"
    );
    assert_eq!(world.part_o_matic(Player::new(1)), None);
    assert_eq!((holder.model(), holder.side()), (None, Side::Nobody));
    assert_eq!(holder.flags(), Flags::MACHINE);
    assert!(!holder.is_aloft());
    assert_eq!(place(made.machine), [X, GROUND, Z]);
    let reach = 245_760;
    assert_eq!(
        (
            holder.bounds().lowest.map(|part| part.0),
            holder.bounds().highest.map(|part| part.0)
        ),
        ([-reach, 0, -reach], [reach, RING_HEIGHT + HOPPER_HEIGHT, reach]),
        "the ring's box across and from the ring's foot to the hopper's top"
    );
    assert_eq!(holder.strength(), FULL_STRENGTH, "the hopper's");
    let record = made.record();
    assert_eq!(
        (record.ring, record.hopper, record.funnel),
        (number(made.ring), number(made.hopper), number(made.funnel))
    );
    assert_eq!(
        (record.stock, record.speed, record.count, record.entry),
        (0, 0, 0, 0)
    );

    for (piece, flags) in [
        (made.ring, Flags::HOPPER_OR_RING),
        (made.hopper, Flags::HOPPER_OR_RING),
    ] {
        assert_eq!(object(piece).parent(), number(made.machine));
        assert_eq!(
            (object(piece).flags(), object(piece).side()),
            (flags, Side::Nobody)
        );
    }
    assert_eq!(place(made.ring), [X, GROUND, Z]);
    assert_eq!(
        place(made.hopper),
        [X, GROUND + RING_HEIGHT, Z],
        "on top of the ring"
    );
    assert_eq!(
        object(made.hopper).bounds().highest.map(|part| part.0),
        [98_304, HOPPER_HEIGHT, 98_304]
    );

    let funnel = object(made.funnel);
    assert_eq!(funnel.parent(), None);
    assert_eq!((funnel.flags(), funnel.side()), (Flags::FUNNEL, Side::Nobody));
    assert_eq!(place(made.funnel), [X, GROUND, Z + 8 * ONE], "8 points along z");
    assert_eq!(funnel.bounds().highest.map(|part| part.0), [ONE, 2 * ONE, ONE]);

    let turned = machine(1_024, 1, &[WHEELS]);
    let object = |index: usize| &turned.world.objects()[index];
    assert_eq!(
        object(turned.funnel).world.translation(),
        [X + 8 * ONE, GROUND, Z]
    );
    assert_eq!(
        [turned.machine, turned.funnel].map(|index| object(index).turn().y),
        [1_024; 2],
        "the holder and the funnel take the record's y angle"
    );
}

#[test]
fn a_list_of_more_than_128_entries_is_an_error() {
    let mut long = record(0, 0, &[]);
    long[2] = 129;
    let pack = pack();
    let records: [&[u8]; 1] = [&long];
    let made = world_of(wide_map(), &[(Array::PartOMatics, &records)], &[player(0)], &pack);
    assert_eq!(
        made.unwrap_err().to_string(),
        "record 0 of object array 15 lists 129 entries; a part-o-matic's record has room for 128"
    );
}

#[test]
fn an_entry_is_built_once_its_progress_is_over_400_and_costs_2_of_the_stock() {
    let mut made = machine(0, 0, &[WHEELS, WHEELS]);
    let before = made.alive();
    let state = |made: &Made| {
        let record = made.record();
        (record.stock, record.progress, record.entry, made.alive() - before)
    };
    for _ in 0..5 {
        made.step();
    }
    assert_eq!(state(&made), (0, 0, 0, 0), "no stock, no work");

    made.change(|record| record.stock = 3);
    for _ in 0..400 {
        made.step();
    }
    assert_eq!(state(&made), (3, 400, 0, 0), "at 400 exactly nothing is built");
    made.step();
    assert_eq!(state(&made), (1, 1, 1, 1), "the 401st step at speed 0");
    for _ in 0..5 {
        made.step();
    }
    assert_eq!(state(&made), (1, 1, 1, 1), "a stock of 1 is not enough");

    made.change(|record| {
        record.stock = 2;
        record.speed = 6;
    });
    for _ in 0..57 {
        made.step();
    }
    assert_eq!(state(&made).3, 1);
    made.step();
    assert_eq!(state(&made), (0, 7, 2, 2), "58 steps at speed 6");

    made.change(|record| record.stock = 10);
    for _ in 0..500 {
        made.step();
    }
    assert_eq!(state(&made), (10, 7, 2, 2), "the list has ended");
}

#[test]
fn a_list_starts_again_at_its_end_when_bit_0_of_its_list_bits_is_set() {
    let mut made = machine(0, 1, &[WHEELS, ENGINE]);
    for expected in [1, 0, 1] {
        made.build_next();
        assert_eq!(made.record().entry, expected);
    }
    assert_eq!(made.world.builds(), 3, "each build counts");
}

#[test]
fn an_entry_makes_a_part_or_a_pickup_by_its_byte_1_and_costs_its_stock_when_it_makes_nothing() {
    let pickup = [0, 20, 7, 0];
    let nothing: [[u8; 4]; 5] = [
        [0, 1, 49, 0],
        [0, 9, 0, 0],
        [0, 20, 200, 0],
        [0, 0, 9, 0],
        [0, 0, 0, 200],
    ];
    let entries: Vec<[u8; 4]> = [WHEELS, ENGINE, pickup].into_iter().chain(nothing).collect();
    let mut made = machine(0, 0, &entries);
    let before = made.world.objects().len();

    made.build_next();
    let wheels = &made.world.objects()[before];
    assert_eq!(wheels.kind(), Kind::Part(Part::new(0, 0).unwrap()));
    assert_eq!((wheels.flags(), wheels.side()), (Flags::PART, Side::Anyone));
    let marks = wheels.part_marks();
    assert!(wheels.is_aloft() && marks.bits.contains(PartBits::NO_STEER));
    assert!(
        !marks.bits.contains(PartBits::STEER_WAIT),
        "wheels are left as made"
    );

    made.build_next();
    let engine = &made.world.objects()[before + 1];
    assert_eq!(engine.kind(), Kind::Part(Part::new(1, 0).unwrap()));
    let marks = engine.part_marks();
    assert_eq!(
        (marks.bits.contains(PartBits::STEER_WAIT), marks.steer_wait),
        (true, 255),
        "an engine waits for good before it steers"
    );

    made.build_next();
    let dropped = &made.world.objects()[before + 2];
    let expected = Pickup {
        kind: PickupType::TankShield,
        steps_left: None,
        armed: false,
    };
    assert_eq!(dropped.kind(), Kind::Pickup(expected));
    assert!(dropped.is_aloft());

    for entry in 4..=8 {
        made.build_next();
        let record = made.record();
        assert_eq!(
            (record.stock, record.entry, made.world.objects().len()),
            (0, entry, before + 3),
            "nothing is made, and the stock and the entry are spent"
        );
    }
}

#[test]
fn an_entry_of_type_1_makes_a_hidden_mine_of_the_owner_or_a_bomb_out_of_the_funnel() {
    let mut made = machine(0, 0, &[[0, 1, 50, 0], [0, 1, 51, 0]]);
    let before = made.world.objects().len();
    made.build_next();
    made.build_next();
    let numbers: Vec<_> = made.world.objects()[before..]
        .iter()
        .filter_map(|object| match object.kind() {
            Kind::Shot(shot) => Some(shot.number.get()),
            _ => None,
        })
        .collect();
    assert_eq!(numbers, [50, 51]);
    let fifty = &made.world.objects()[before];
    assert_eq!(fifty.side(), Side::Player(Player::new(0)));
    assert!(
        matches!(fifty.kind(), Kind::Shot(shot) if !shot.hung),
        "byte 14 is 0"
    );
    assert_ne!(fifty.position()[0].0, 0, "put out of the funnel");
}

#[test]
fn what_is_built_comes_out_of_the_funnel_with_74_random_numbers_drawn() {
    let mut made = machine(0, 1, &[WHEELS]);
    let before = made.world.objects().len();
    let mut seen = [false; 3];
    for built in before..before + 12 {
        let mut random = made.world.sim.random.clone();
        made.build_next();
        random.draw();
        let side = usize::try_from(random.below(3)).unwrap();
        for _ in 0..72 {
            random.draw();
        }
        assert_eq!(
            made.world.sim.random, random,
            "one dropped, one for the side, 72 for effects"
        );

        let angle = [4_096 - 341, 0, 341][side];
        let (x, z) = super::super::turned_about_y((0, ONE / 2), angle, &made.pack.trig);
        let object = &made.world.objects()[built];
        assert_eq!(object.velocity().map(|part| part.0), [x, 0, z]);
        assert!(
            z > 0 && x.signum() == [-1, 0, 1][side],
            "out of the front, to one side or neither"
        );
        seen[side] = true;

        let funnel = &made.world.objects()[made.funnel];
        let reach = funnel.bounds().highest[2].0 - object.bounds().lowest[2].0 + ONE / 2;
        let top = GROUND + 2 * ONE - ONE - object.bounds().highest[1].0;
        let [at_x, at_y, at_z] = object.world.translation();
        assert_eq!([at_x, at_z], [X, Z + 8 * ONE + reach], "past the funnel's front");
        let rises = u32::try_from(at_y - top).unwrap();
        assert_eq!(
            rises % 131_072,
            0,
            "a point below the funnel's top, raised 2 points at a time"
        );
        assert_eq!(
            rises == 0,
            built == before,
            "only the first finds the place empty"
        );
        assert_eq!(object.turn().y, 0);
    }
    assert_eq!(seen, [true; 3]);
}

#[test]
fn the_ring_and_the_hopper_turn_against_each_other_by_the_speed() {
    let mut made = machine(0, 1, &[]);
    let angles = |made: &Made| [made.ring, made.hopper].map(|piece| made.world.objects()[piece].turn().y);
    made.step();
    assert_eq!(angles(&made), [6, 4_090], "6 at speed 0, each kept to 12 bits");
    made.change(|record| record.speed = 3);
    made.step();
    assert_eq!(angles(&made), [36, 4_060], "8 more for each step of the speed");
}

#[test]
fn the_speed_falls_to_the_number_of_sheep_after_a_frenzy_and_the_count_then_stays_at_0() {
    let mut made = machine(0, 1, &[]);
    let trig = made.pack.trig.clone();
    let state = |made: &Made| {
        let record = made.record();
        (record.in_frenzy(), record.speed, record.count)
    };
    for _ in 0..50 {
        made.step();
    }
    assert_eq!(
        state(&made),
        (false, 0, 0),
        "nothing counts before the first frenzy"
    );

    made.world.start_frenzy(made.machine, &trig);
    assert_eq!(state(&made), (true, 8, 360));
    for _ in 0..359 {
        made.step();
    }
    assert_eq!(state(&made), (true, 8, 1));
    made.step();
    assert_eq!(state(&made), (false, 8, 20), "the frenzy ends");
    for speed in (0..8).rev() {
        for _ in 0..20 {
            made.step();
        }
        assert_eq!(state(&made), (false, speed, 20), "1 slower every 20 steps");
    }
    for _ in 0..200 {
        made.step();
    }
    assert_eq!(state(&made), (false, 0, 0), "settled: the count stays at 0");

    made.change(|record| record.sheep = 9);
    made.world.start_frenzy(made.machine, &trig);
    for _ in 0..600 {
        made.step();
    }
    assert_eq!(
        state(&made),
        (false, 6, 0),
        "no faster than 6, whatever the sheep"
    );
}

#[test]
fn a_mover_finds_the_holder_and_the_funnel_from_the_marks_on_the_map_points_under_them() {
    let over_hopper = [X, GROUND + 6 * ONE, Z];
    let over_funnel = [X, GROUND + 6 * ONE, Z + 8 * ONE];
    let parts = [over_hopper, over_funnel].map(|place| loose_part(LOOSE, place, [0; 3], 0, 0));
    let mut made = machine_among(
        &record(0, 1, &[WHEELS]),
        &[(Array::LooseParts, &[&parts[0], &parts[1]])],
    );
    let marked = |made: &Made, x: i32, z: i32| {
        let point = |at: i32| usize::try_from(at / ONE).unwrap();
        made.world.sim.grid.is_marked(point(x), point(z))
    };
    assert!(
        marked(&made, X, Z) && marked(&made, X + 3 * ONE, Z - 3 * ONE),
        "under the ring"
    );
    assert!(!marked(&made, X + 4 * ONE, Z) && !marked(&made, X, Z + 5 * ONE));
    assert!(
        marked(&made, X, Z + 8 * ONE) && marked(&made, X - ONE, Z + 7 * ONE),
        "under the funnel"
    );
    let filed = |index: usize| {
        made.world
            .sim
            .grid
            .candidates(ObjectNumber::new(index).unwrap())
            .count()
    };
    assert_eq!(
        [made.machine, made.funnel].map(filed),
        [0, 0],
        "neither is in a cell of the grid"
    );

    let tables = made.pack.tables();
    let mut met_funnel = false;
    for _ in 0..60 {
        made.world.step(&tables);
        met_funnel |= made.world.objects()[1].flags().contains(Flags::TOUCHED);
    }
    assert!(
        made.world.objects()[0].is_gone(),
        "the part over the hopper falls into it"
    );
    assert_eq!(made.record().stock, 1, "and is recycled");
    assert!(
        met_funnel && !made.world.objects()[1].is_gone(),
        "the other meets the funnel"
    );
}

#[test]
fn a_sheep_starts_by_the_routine_its_sheep_start_picks() {
    let sheep = |sheep_start: u16| {
        let mut record = placed(8_192, [4 * ONE, GROUND + ONE, 4 * ONE], [0, 4]);
        record[30..32].copy_from_slice(&sheep_start.to_le_bytes());
        record
    };
    let records = [0, 1, 2, 4, 3].map(sheep);
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let pack = Pack::new(&[]);
    let world = world_of(map(|_, _| 2), &[(Array::BouldersAndSheep, &records)], &[], &pack).unwrap();
    let made: Vec<_> = world
        .objects()
        .iter()
        .map(|object| {
            let Kind::Sheep(sheep) = object.kind() else {
                panic!("a sheep");
            };
            let hardy = Flags::FIREPROOF | Flags::INVULNERABLE;
            (
                sheep.state,
                sheep.energy,
                sheep.blackness,
                object.side(),
                object.flags().contains(hardy),
            )
        })
        .collect();
    assert_eq!(
        made,
        [
            (SheepState::Chosen, 32_767, 0, Side::Anyone, false),
            (SheepState::Chosen, 0, 0, Side::Anyone, false),
            (SheepState::Infected, 32_767, 54, Side::Anyone, false),
            (SheepState::Chosen, 32_767, 32_767, Side::Nobody, true),
            (SheepState::Chosen, 0, 0, Side::Anyone, false),
        ],
        "none, bit 0, bit 1, bit 2, and bit 0 before bit 1"
    );
    assert!(world.objects().iter().all(|object| object.strength() == 1_024));
}

#[test]
fn the_lists_of_two_machines_are_kept_apart() {
    let first = record(0, 1, &[WHEELS]);
    let mut second = record(0, 1, &[ENGINE, ENGINE]);
    put_place(&mut second, 8, [X, 0, Z + 12 * ONE], 2, [0, 2_048, 0]);
    second[0] = 1;
    let pack = pack();
    let records: [&[u8]; 2] = [&first, &second];
    let world = world_of(
        wide_map(),
        &[(Array::PartOMatics, &records)],
        &[player(0), player(0)],
        &pack,
    )
    .unwrap();
    let lists: Vec<Vec<Entry>> = world.sim.lists.clone();
    assert_eq!(lists.iter().map(Vec::len).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(lists[1][0].kind, 1);
    assert_eq!(
        world.part_o_matic(Player::new(1)),
        ObjectNumber::new(7),
        "the second holder"
    );
}

#[test]
fn the_part_o_matic_view_shows_up_to_10_entries_from_the_current_one() {
    let entries = [[0, 0, 0, 0], [0, 0, 1, 0], [0, 0, 3, 0], [0, 20, 1, 0]];
    let mut made = machine(0, 0, &entries);
    made.change(|record| record.entry = 1);
    let shown = made.world.machine_view();
    let wheels = |number| Part::new(0, number).unwrap().type_number();
    assert_eq!(shown.len(), 3, "stopping at the end of the list");
    assert_eq!(shown[0], (Part::new(1, 0).unwrap().type_number(), false));
    assert_eq!(
        shown[1],
        (radar_type_number(EraSet::try_from(0).unwrap()), true),
        "player 0's era"
    );
    assert!(!shown[2].1, "a pickup");

    let mut looping = machine(0, 1, &entries);
    looping.change(|record| record.entry = 3);
    let shown = looping.world.machine_view();
    assert_eq!(shown.len(), 10, "going round to fill all 10");
    assert_eq!(shown[1], (wheels(0), false));
    assert_eq!(shown[5], shown[1]);
}

#[test]
fn the_points_under_the_ring_carry_the_machines_mark_and_raise_a_shadow_within_its_reach() {
    let mut made = machine(0, 0, &[WHEELS]);
    let mark = |world: &World, x: usize, z: usize| world.map().record(x, z).machine_mark();
    let marked = |world: &World| {
        let points = (0..24).flat_map(|x| (0..24).map(move |z| (x, z)));
        points
            .filter(|(x, z)| mark(world, *x, *z) != 0)
            .collect::<Vec<_>>()
    };
    let under: Vec<(usize, usize)> = (6..=13).flat_map(|x| (4..=11).map(move |z| (x, z))).collect();
    assert_eq!(marked(&made.world), under, "the ring's box, 3.75 points each way");
    assert_eq!(mark(&made.world, 10, 8), 1, "machine 0 plus 1");
    assert_eq!(made.world.map().record(10, 8).height(), 2, "the height is kept");

    let own = 2 * tt_map::HEIGHT_UNIT.0;
    let height = |x: i32, z: i32| made.world.height_over_machine(x, z);
    assert_eq!(
        height(X, Z),
        Some(own + RING_HEIGHT),
        "the ring's height at its middle"
    );
    assert_eq!(
        height(X + 3 * ONE, Z),
        Some(own + RING_HEIGHT),
        "within its reach"
    );
    assert_eq!(
        height(X + 7 * ONE / 2, Z + 7 * ONE / 2),
        Some(own),
        "a corner of the box past the reach"
    );
    assert_eq!(height(2 * ONE, 2 * ONE), None, "a point with no mark");

    made.world.free(made.machine, &made.pack.tables());
    assert_eq!(marked(&made.world), [], "freeing clears the marks");
    assert_eq!(made.world.map().record(10, 8).height(), 2);
}

#[test]
fn a_carried_sheep_wades_within_reach_of_the_hopper_and_pants_within_reach_of_the_ring() {
    let sheep = placed(8_192, [X, GROUND + ONE, Z], [0, 4]);
    let mut made = machine_among(&record(0, 1, &[WHEELS]), &[(Array::BouldersAndSheep, &[&sheep])]);
    let reach = |index: usize| made.world.objects()[index].reaches.sphere.0;
    assert_eq!(
        [made.hopper, made.ring, 0].map(reach),
        [HOPPER_HEIGHT, 245_760, 3 * ONE / 4],
        "the hopper's height is its reach"
    );
    let trig = made.pack.trig.clone();
    let at = |made: &mut Made, x: i32| {
        let pose = Pose {
            position: [Fixed(x), Fixed(GROUND + ONE), Fixed(Z)],
            ..made.world.objects()[0].pose
        };
        made.world.place(0, pose, &trig);
        made.world.over_machine(0, 1)
    };
    let wades = Some(shared::SHEEP_WADES);
    let pants = Some(shared::SHEEP_PANTS);
    assert_eq!(at(&mut made, X), wades);
    assert_eq!(at(&mut made, X + 10 * ONE / 4), wades, "under 2.75 points");
    assert_eq!(
        at(&mut made, X + 11 * ONE / 4),
        pants,
        "2.75, the hopper's reach and its own"
    );
    assert_eq!(
        at(&mut made, X + 12 * ONE / 4),
        None,
        "3, the ring's reach less its own"
    );
}
