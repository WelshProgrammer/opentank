use tt_formats::tiles::{Choice, Other, Piece};

use super::rules::Direction::{self, HigherX, HigherZ, LowerX, LowerZ};
use super::rules::Who::{A, A1, A2, B, B1, B2};
use super::rules::{LEFT, RIGHT};
use super::*;
use crate::testutil::{FLOORS, points};
use tt_formats::level::Terrain;

/// The square whose edges the scenes blend, in the middle of a grid of five points a side.
const X: usize = 2;
const Z: usize = 2;
const SIDE: u8 = 5;

/// The ground of every piece a scene has no use for: band 4, which neighbours neither of the
/// bands the scenes blend.
const ELSEWHERE: PieceGround = PieceGround {
    terrain: 16,
    other: Other::TOP_PLAIN,
};

/// An `other` number that is not plain.
const MIXED: Other = Other::MIXED_BELOW;

/// The terrain values of bands 1 and 2 with variant 0.
const BAND_1: u8 = 4;
const BAND_2: u8 = 8;

/// What an edge did to one piece: who, what was added to its terrain value, and how many times
/// it was mixed.
type Effect = (Who, i16, i16);

/// One edge with the border running through it in a chosen direction at each end.
struct Scene {
    map: Map,
    edge: &'static Edge,
    ways: [Way; 2],
    random: Random,
}

impl Scene {
    /// A scene where A and B have the terrain values given, the border leaves end 1 by `d1`
    /// and end 2 by `d2`, and every piece is plain.
    fn new(edge: &'static Edge, a: u8, b: u8, d1: Direction, d2: Direction) -> Self {
        let mut map = Map::blank(SIDE, SIDE);
        for x in 0..usize::from(SIDE) {
            for z in 0..usize::from(SIDE) {
                for piece in Piece::ALL {
                    map.at_mut(x, z).set_piece(piece, ELSEWHERE);
                }
            }
        }
        let way = |end: &End, direction| *end.iter().find(|way| way.direction == direction).unwrap();
        let mut scene = Self {
            map,
            edge,
            ways: [way(&edge.ends[0], d1), way(&edge.ends[1], d2)],
            random: Random::new(Random::LEVEL_SEED),
        };
        let on_band = |terrain: u8| PieceGround {
            terrain: terrain / 4 * 4,
            other: Other::PLAIN,
        };
        scene.set(
            A,
            PieceGround {
                terrain: a,
                other: Other::PLAIN,
            },
        );
        scene.set(
            B,
            PieceGround {
                terrain: b,
                other: Other::PLAIN,
            },
        );
        for who in [A1, A2] {
            scene.set(who, on_band(a));
        }
        for who in [B1, B2] {
            scene.set(who, on_band(b));
        }
        scene
    }

    fn spot(&self, who: Who) -> Spot {
        let [way_1, way_2] = self.ways;
        match who {
            A => self.edge.a,
            B => self.edge.b,
            A1 => way_1.first,
            B1 => way_1.second,
            B2 => way_2.first,
            A2 => way_2.second,
        }
    }

    fn get(&self, who: Who) -> PieceGround {
        piece_at(&self.map, X, Z, self.spot(who))
    }

    fn set(&mut self, who: Who, ground: PieceGround) {
        self.put(self.spot(who), ground);
    }

    fn put(&mut self, spot: Spot, ground: PieceGround) {
        let (x, z) = spot.square_from(X, Z);
        self.map.at_mut(x, z).set_piece(spot.piece, ground);
    }

    fn with_other(mut self, who: Who, other: Other) -> Self {
        let terrain = self.get(who).terrain;
        self.set(who, PieceGround { terrain, other });
        self
    }

    fn with_terrain(mut self, who: Who, terrain: u8) -> Self {
        let other = self.get(who).other;
        self.set(who, PieceGround { terrain, other });
        self
    }

    fn with_seed(mut self, seed: u32) -> Self {
        self.random = Random::new(seed);
        self
    }

    /// Blends the edge and gives the six pieces as they then stand. No other piece of the map
    /// may have changed.
    fn blend(&mut self) -> [PieceGround; 6] {
        let before = self.map.clone();
        blend_edge(&mut self.map, &mut self.random, X, Z, self.edge);
        let after = Who::ALL.map(|who| self.get(who));
        let mut rest = self.map.clone();
        for who in Who::ALL {
            let (x, z) = self.spot(who).square_from(X, Z);
            let spot = self.spot(who);
            rest.at_mut(x, z)
                .set_piece(spot.piece, before.piece(x, z, spot.piece));
        }
        assert_eq!(rest, before, "a piece outside the six changed");
        after
    }

    /// Blends the edge and gives what it did to each piece it changed.
    fn effects(&mut self) -> Vec<(Who, i16, i16)> {
        let before = Who::ALL.map(|who| self.get(who));
        let after = self.blend();
        Who::ALL
            .into_iter()
            .zip(before.into_iter().zip(after))
            .filter(|(_, (before, after))| before != after)
            .map(|(who, (before, after))| {
                (
                    who,
                    i16::from(after.terrain) - i16::from(before.terrain),
                    i16::from(after.other.get()) - i16::from(before.other.get()),
                )
            })
            .collect()
    }

    fn is_untouched(&mut self) -> bool {
        self.effects().is_empty()
    }
}

/// What the left edge does for each way the border can run, with A, B, A2 and B2 plain. The
/// random row and the corner are left out.
fn left_effects(d1: Direction, d2: Direction, a1_plain: bool, b1_plain: bool) -> &'static [Effect] {
    match (d1, d2, a1_plain, b1_plain) {
        (HigherX, HigherX | HigherZ, _, _) | (LowerZ, HigherX | HigherZ, false, true) => &[(B, 0, 1)],
        (HigherX, LowerX, _, _) | (LowerZ, LowerX, false, true) => &[(A2, 0, 1), (A, 1, 1), (B, 1, 1)],
        (LowerZ, HigherX, true, false) | (LowerX, HigherX, false, true) => &[(A, 2, 1), (B, 2, 1)],
        (LowerZ, HigherX, true, true) => &[(A1, 0, 1), (B, 0, 1)],
        (LowerZ, LowerX, true, false) | (LowerX, LowerX, false, _) => &[(A2, 0, 1), (A, 0, 1)],
        (LowerZ, LowerX, true, true) => &[(A2, 0, 1), (B1, 0, 1), (A, 0, 1)],
        (LowerZ, HigherZ, true, false) | (LowerX, HigherZ, false, _) => &[(A, 0, 1)],
        (LowerX, HigherX, true, true) => &[(A1, 0, 1), (A, 2, 1), (B, 2, 1)],
        (LowerX, LowerX, true, true) => &[(A2, 0, 1), (A1, 0, 1), (A, 0, 1)],
        (LowerX, HigherZ, true, true) => &[(A1, 0, 1), (A, 0, 1)],
        _ => &[],
    }
}

/// What the right edge does for each way the border can run, with A, B, A2 and B2 plain. The
/// random row and the corner are left out.
fn right_effects(d1: Direction, d2: Direction, a1_plain: bool, b1_plain: bool) -> &'static [Effect] {
    match (d1, d2, a1_plain, b1_plain) {
        (LowerZ, HigherX, true, true) => &[(B1, 0, 1), (B, 0, 1)],
        (LowerZ, HigherX, _, false) | (LowerX, HigherX, false, true) => &[(B, 0, 1)],
        (LowerZ, LowerZ, true, true) => &[(B2, 0, 1), (B1, 0, 1), (B, 0, 1)],
        (LowerZ, LowerZ, _, false) | (LowerX, LowerZ, false, true) => &[(B2, 0, 1), (B, 0, 1)],
        (LowerZ, HigherZ, true, false) | (LowerX, HigherZ, false, true) => &[(A, 1, 1), (B, 1, 1)],
        (LowerZ, HigherZ, true, true) => &[(B1, 0, 1), (A, 1, 1), (B, 1, 1)],
        (LowerX, HigherX | HigherZ, true, false) | (HigherZ, HigherX | HigherZ, _, _) => &[(A, 0, 1)],
        (LowerX, LowerZ, true, false) | (HigherZ, LowerZ, _, _) => &[(B2, 0, 1), (A, 2, 1), (B, 2, 1)],
        (LowerX, LowerZ, true, true) => &[(B2, 0, 1), (A1, 0, 1), (B, 0, 1)],
        (LowerX, HigherZ, true, true) => &[(B1, 0, 1), (A, 0, 1)],
        _ => &[],
    }
}

/// What a mix adds to a piece's `other` number: 1 on the higher band and 2 on the lower.
fn gain(who: Who, b_is_lower: bool) -> i16 {
    if matches!(who, A | A1 | A2) == b_is_lower {
        1
    } else {
        2
    }
}

/// Runs an edge through every pair of directions and every state of A1 and B1, with B on the
/// lower band and on the higher, and gives how many of the scenes blended.
fn sweep(
    edge: &'static Edge,
    effects: fn(Direction, Direction, bool, bool) -> &'static [Effect],
    left_out: [(Direction, Direction, bool, bool); 2],
) -> usize {
    let mut blended = 0;
    let directions = |end: &End| end.map(|way| way.direction);
    for d1 in directions(&edge.ends[0]) {
        for d2 in directions(&edge.ends[1]) {
            for (a1_plain, b1_plain) in [(true, true), (true, false), (false, true), (false, false)] {
                if left_out.contains(&(d1, d2, a1_plain, b1_plain)) {
                    continue;
                }
                for (a, b) in [(BAND_2, BAND_1), (BAND_1, BAND_2)] {
                    let other = |plain| if plain { Other::PLAIN } else { MIXED };
                    let mut scene = Scene::new(edge, a, b, d1, d2)
                        .with_other(A1, other(a1_plain))
                        .with_other(B1, other(b1_plain));
                    let mut expected: Vec<Effect> = effects(d1, d2, a1_plain, b1_plain)
                        .iter()
                        .map(|(who, turned, mixes)| (*who, *turned, mixes * gain(*who, b < a)))
                        .collect();
                    let mut found = scene.effects();
                    expected.sort_by_key(|(who, ..)| who.index());
                    found.sort_by_key(|(who, ..)| who.index());
                    let what =
                        format!("{d1:?}, {d2:?}, A1 plain {a1_plain}, B1 plain {b1_plain}, A {a}, B {b}");
                    assert_eq!(found, expected, "{what}");
                    assert_eq!(scene.random.state(), Random::LEVEL_SEED, "{what}");
                    blended += usize::from(!found.is_empty());
                }
            }
        }
    }
    blended
}

/// A seed whose first draw of 0 or 1 is `drawn`.
fn seed_that_draws(drawn: u32) -> u32 {
    (0..1000)
        .find(|seed| Random::new(*seed).below(2) == drawn)
        .unwrap()
}

#[test]
fn the_left_edge_follows_its_table() {
    let left_out = [(LowerZ, HigherZ, true, true), (LowerX, HigherX, false, false)];
    assert_eq!(sweep(&LEFT, left_effects, left_out), 2 * 28);
}

#[test]
fn the_right_edge_follows_its_table() {
    let left_out = [(LowerX, HigherX, true, true), (LowerZ, HigherZ, false, false)];
    assert_eq!(sweep(&RIGHT, right_effects, left_out), 2 * 28);
}

#[test]
fn a_random_choice_mixes_one_side_of_the_border_or_the_other() {
    for (edge, d1, d2) in [(&LEFT, LowerZ, HigherZ), (&RIGHT, LowerX, HigherX)] {
        let mut on_0 = Scene::new(edge, BAND_2, BAND_1, d1, d2).with_seed(seed_that_draws(0));
        assert_eq!(on_0.effects(), [(B, 0, 2), (A1, 0, 1)]);
        let mut on_1 = Scene::new(edge, BAND_2, BAND_1, d1, d2).with_seed(seed_that_draws(1));
        assert_eq!(on_1.effects(), [(A, 0, 1), (B1, 0, 2)]);

        let mut drawn_once = Random::new(seed_that_draws(1));
        drawn_once.draw();
        assert_eq!(on_1.random, drawn_once);
    }
}

#[test]
fn the_left_corner_turns_three_pieces_and_decides_who_is_lower_afterwards() {
    let corner = |a, b| {
        Scene::new(&LEFT, a, b, LowerX, HigherX)
            .with_other(A1, MIXED)
            .with_other(B1, MIXED)
    };
    assert_eq!(
        corner(BAND_2, BAND_1).effects(),
        [(B, 3, 2), (A1, -1, -1), (B1, 2, 0)]
    );
    assert_eq!(
        corner(BAND_1, BAND_2).effects(),
        [(B, 3, 1), (A1, -1, -2), (B1, 2, 0)]
    );
    assert_eq!(corner(5, 3).effects(), [(B, 3, 1), (A1, -1, -2), (B1, 2, 0)]);
    assert_eq!(corner(7, 3).effects(), [(B, 3, 2), (A1, -1, -1), (B1, 2, 0)]);
}

#[test]
fn the_right_corner_turns_three_pieces_and_decides_who_is_lower_afterwards() {
    let corner = |a, b| {
        Scene::new(&RIGHT, a, b, LowerZ, HigherZ)
            .with_other(A1, MIXED)
            .with_other(B1, MIXED)
    };
    assert_eq!(
        corner(BAND_2, BAND_1).effects(),
        [(A, 3, 1), (A1, 1, 0), (B1, -2, -2)]
    );
    assert_eq!(
        corner(BAND_1, BAND_2).effects(),
        [(A, 3, 2), (A1, 1, 0), (B1, -2, -1)]
    );
    assert_eq!(corner(2, 4).effects(), [(A, 3, 1), (A1, 1, 0), (B1, -2, -2)]);
    assert_eq!(corner(0, 4).effects(), [(A, 3, 2), (A1, 1, 0), (B1, -2, -1)]);
}

#[test]
fn the_left_check_needs_a_plain_b2_and_mixes_a_plain_a2() {
    let scene = || Scene::new(&LEFT, BAND_2, BAND_1, HigherX, LowerX);
    assert_eq!(scene().effects(), [(A, 1, 1), (B, 1, 2), (A2, 0, 1)]);
    assert_eq!(scene().with_other(A2, MIXED).effects(), [(A, 1, 1), (B, 1, 2)]);
    assert!(scene().with_other(B2, MIXED).is_untouched());
    assert!(scene().with_other(B2, MIXED).with_other(A2, MIXED).is_untouched());
    assert_eq!(scene().with_other(B2, Other::TOP_PLAIN).effects().len(), 3);
}

#[test]
fn the_right_check_needs_a_plain_a_and_mixes_a_plain_b2_beside_a_plain_a2() {
    let scene = || Scene::new(&RIGHT, BAND_2, BAND_1, HigherZ, LowerZ);
    assert_eq!(scene().effects(), [(A, 2, 1), (B, 2, 2), (B2, 0, 2)]);
    assert!(scene().with_other(A2, MIXED).is_untouched());
    assert_eq!(scene().with_other(B2, MIXED).effects(), [(A, 2, 1), (B, 2, 2)]);
    assert_eq!(
        scene().with_other(B2, MIXED).with_other(A2, MIXED).effects(),
        [(A, 2, 1), (B, 2, 2)]
    );
    assert!(scene().with_other(A, MIXED).is_untouched());
    assert!(scene().with_other(A, MIXED).with_other(B2, MIXED).is_untouched());
}

#[test]
fn the_right_rows_that_check_leave_a_mixed_b_as_it_was() {
    let kept = |d1, d2, a1, b1| {
        Scene::new(&RIGHT, BAND_2, BAND_1, d1, d2)
            .with_other(A1, a1)
            .with_other(B1, b1)
            .with_other(B, MIXED)
            .effects()
    };
    assert_eq!(
        kept(LowerZ, LowerZ, Other::PLAIN, Other::PLAIN),
        [(B1, 0, 2), (B2, 0, 2)]
    );
    assert_eq!(kept(LowerZ, LowerZ, MIXED, MIXED), [(B2, 0, 2)]);
    assert_eq!(kept(LowerX, LowerZ, MIXED, Other::PLAIN), [(B2, 0, 2)]);
    assert_eq!(
        kept(LowerX, LowerZ, Other::PLAIN, MIXED),
        [(A, 2, 1), (B, 2, 0), (B2, 0, 2)]
    );
    assert_eq!(
        kept(LowerX, LowerZ, Other::PLAIN, Other::PLAIN),
        [(A1, 0, 1), (B2, 0, 2)]
    );
    assert_eq!(
        kept(HigherZ, LowerZ, Other::PLAIN, Other::PLAIN),
        [(A, 2, 1), (B, 2, 0), (B2, 0, 2)]
    );

    assert_eq!(kept(LowerZ, HigherX, Other::PLAIN, MIXED), [(B, 0, 2)]);
    assert_eq!(kept(LowerZ, HigherZ, Other::PLAIN, MIXED), [(A, 1, 1), (B, 1, 2)]);
}

#[test]
fn an_other_number_wraps_within_4_bits() {
    let mut mixed = Scene::new(&LEFT, BAND_2, BAND_1, HigherX, HigherX).with_other(B, Other::new(15));
    assert_eq!(mixed.blend()[B.index()].other, Other::new(1));

    let mut unmixed = Scene::new(&LEFT, BAND_2, BAND_1, LowerX, HigherX)
        .with_other(A1, Other::new(0))
        .with_other(B1, MIXED);
    assert_eq!(unmixed.blend()[A1.index()].other, Other::new(15));

    let mut kept = Scene::new(&RIGHT, BAND_2, BAND_1, LowerZ, LowerZ)
        .with_other(B1, MIXED)
        .with_other(B, Other::new(1));
    assert_eq!(kept.blend()[B.index()].other, Other::new(1));
}

#[test]
fn a_terrain_value_wraps_at_8_bits_and_its_low_5_bits_are_written_back() {
    let mut below_zero = Scene::new(&LEFT, 0, BAND_1, LowerX, HigherX)
        .with_other(A1, MIXED)
        .with_other(B1, MIXED);
    let after = below_zero.blend();
    assert_eq!(after[A1.index()].terrain, 31);
    assert_eq!(after[B.index()].terrain, BAND_1 + 3);

    let mut down_two = Scene::new(&RIGHT, BAND_1, 1, LowerZ, HigherZ)
        .with_other(A1, MIXED)
        .with_other(B1, MIXED);
    assert_eq!(down_two.blend()[B1.index()].terrain, 30);
}

#[test]
fn only_neighbouring_bands_blend() {
    let blends = |a, b| !Scene::new(&LEFT, a, b, HigherX, HigherX).is_untouched();
    assert!(blends(0, 4) && blends(4, 0));
    assert!(blends(4, 8) && blends(8, 12) && blends(12 + 3, 8 + 1));
    assert!(
        blends(0, 20) && blends(20, 0),
        "the game takes bands 0 and 5 as neighbours"
    );
    assert!(!blends(4, 4) && !blends(4 + 1, 4 + 2));
    assert!(!blends(0, 8) && !blends(12, 4) && !blends(4, 20) && !blends(0, 24));
}

#[test]
fn bands_3_and_4_blend_into_the_top_band_s_mixed_set() {
    let mut scene = Scene::new(&RIGHT, 16, 12, HigherZ, HigherX).with_other(A, Other::TOP_PLAIN);
    assert_eq!(scene.blend()[A.index()].other, Other::TOP_MIXED);
}

#[test]
fn an_end_with_no_way_or_two_ways_for_the_border_is_left_alone() {
    for edge in [&LEFT, &RIGHT] {
        let [first_1, _, last_1] = edge.ends[0].map(|way| way.direction);
        let [first_2, _, last_2] = edge.ends[1].map(|way| way.direction);
        let scene = || Scene::new(edge, BAND_2, BAND_1, first_1, first_2);
        assert!(!scene().is_untouched());

        assert!(scene().with_terrain(A1, ELSEWHERE.terrain).is_untouched());
        assert!(scene().with_terrain(B1, ELSEWHERE.terrain).is_untouched());
        assert!(scene().with_terrain(A2, ELSEWHERE.terrain).is_untouched());
        assert!(scene().with_terrain(B2, ELSEWHERE.terrain).is_untouched());

        let mut two_at_end_1 = scene();
        let other_way = edge.ends[0].iter().find(|way| way.direction == last_1).unwrap();
        two_at_end_1.put(other_way.first, two_at_end_1.get(A1));
        two_at_end_1.put(other_way.second, two_at_end_1.get(B1));
        assert!(two_at_end_1.is_untouched());

        let mut two_at_end_2 = scene();
        let other_way = edge.ends[1].iter().find(|way| way.direction == last_2).unwrap();
        two_at_end_2.put(other_way.first, two_at_end_2.get(B2));
        two_at_end_2.put(other_way.second, two_at_end_2.get(A2));
        assert!(two_at_end_2.is_untouched());
    }
}

#[test]
fn a_border_that_turns_between_two_ways_is_left_alone() {
    let on = |terrain| PieceGround {
        terrain,
        other: Other::PLAIN,
    };
    for edge in [&LEFT, &RIGHT] {
        let [[first_1, middle_1, last_1], [first_2, middle_2, last_2]] = edge.ends;

        let mut scene = Scene::new(edge, BAND_2, BAND_1, last_1.direction, first_2.direction);
        scene.put(first_1.second, on(BAND_2));
        assert!(!scene.is_untouched());
        let mut scene = Scene::new(edge, BAND_2, BAND_1, last_1.direction, first_2.direction);
        scene.put(first_1.second, on(BAND_2));
        scene.put(middle_1.first, on(BAND_1));
        assert!(scene.is_untouched());

        let mut scene = Scene::new(edge, BAND_2, BAND_1, first_1.direction, first_2.direction);
        scene.put(middle_1.second, on(BAND_2));
        scene.put(last_1.first, on(BAND_1));
        assert!(scene.is_untouched());

        let mut scene = Scene::new(edge, BAND_2, BAND_1, first_1.direction, last_2.direction);
        scene.put(first_2.second, on(BAND_1));
        scene.put(middle_2.first, on(BAND_2));
        assert!(scene.is_untouched());

        let mut scene = Scene::new(edge, BAND_2, BAND_1, first_1.direction, first_2.direction);
        scene.put(middle_2.second, on(BAND_1));
        scene.put(last_2.first, on(BAND_2));
        assert!(scene.is_untouched());
    }
}

/// A grid with a hill in one corner and a hollow in the other, which crosses three bands.
fn hill(x: u8, z: u8) -> u8 {
    3 + (4 - x.min(4)).min(4 - z.min(4)) - (x.max(6) - 6).min(z.max(6) - 6)
}

/// The ground of a map as text: a line for each z and, for each x, the terrain value and the
/// `other` number of the square's four pieces.
fn ground(map: &Map) -> String {
    let mut text = String::new();
    for z in map.square_rows() {
        let row: Vec<String> = map
            .square_columns()
            .map(|x| {
                let pieces = Piece::ALL.map(|piece| map.piece(x, z, piece));
                pieces
                    .map(|piece| format!("{}.{}", piece.terrain, piece.other.get()))
                    .join(" ")
            })
            .collect();
        text.push_str(&row.join(" | "));
        text.push('\n');
    }
    text
}

fn blended_hill(seed: u32) -> (Map, Map) {
    let points = points(10, 10, hill);
    let plain = Map::plain(&Terrain::new(10, 10, &points, FLOORS).unwrap()).unwrap();
    let mut blended = plain.clone();
    blend(&mut blended, &mut Random::new(seed));
    (plain, blended)
}

#[test]
fn a_hill_and_a_hollow_blend_where_their_bands_meet() {
    let (plain, blended) = blended_hill(Random::LEVEL_SEED);
    insta::assert_snapshot!(format!(
        "plain\n{}\nblended\n{}",
        ground(&plain),
        ground(&blended)
    ));
}

#[test]
fn every_blended_piece_still_picks_a_tile() {
    let (_, blended) = blended_hill(Random::LEVEL_SEED);
    for x in blended.square_columns() {
        for z in blended.square_rows() {
            for piece in Piece::ALL {
                let record = blended.at(x, z);
                let choice = Choice::of(record.ground(piece), record.other(piece));
                assert!(choice.is_some(), "piece {piece:?} of ({x}, {z})");
            }
        }
    }
}

#[test]
fn the_outer_squares_have_no_edge_of_their_own_to_blend() {
    let stripes = |x: u8, _: u8| x.min(3);
    let points = points(3, 3, stripes);
    let plain = Map::plain(&Terrain::new(3, 3, &points, [0, 1, 2, 3, 4]).unwrap()).unwrap();
    let mut blended = plain.clone();
    let mut random = Random::new(Random::LEVEL_SEED);
    blend(&mut blended, &mut random);
    assert_ne!(blended, plain);

    let mut narrow = Map::plain(&Terrain::new(3, 2, &points[..6], [0, 1, 2, 3, 4]).unwrap()).unwrap();
    let before = narrow.clone();
    blend(&mut narrow, &mut random);
    assert_eq!(narrow, before);
}
