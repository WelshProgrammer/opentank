use tt_formats::tiles::GroundFlags;

use super::*;

fn ground(terrain: u8, other: u8) -> PieceGround {
    PieceGround {
        terrain,
        other: Other::new(other),
    }
}

#[test]
fn each_piece_has_a_ground_byte_and_half_of_an_other_byte() {
    let mut record = PointRecord::default();
    record.set_piece(Piece::UpperLeft, ground(1, 2));
    record.set_piece(Piece::UpperRight, ground(6, 3));
    record.set_piece(Piece::LowerRight, ground(11, 4));
    record.set_piece(Piece::LowerLeft, ground(16, 5));
    assert_eq!(record.bytes()[10..], [1, 6, 11, 16, 3 * 16 + 2, 5 * 16 + 4]);
    assert_eq!(record.bytes()[..10], [0; 10]);
    assert_eq!(record.piece(Piece::UpperRight), ground(6, 3));
    assert_eq!(record.piece(Piece::LowerLeft), ground(16, 5));
    assert_eq!(record.other(Piece::LowerRight), Other::new(4));
    assert_eq!(record.ground(Piece::LowerRight).variant(), 3);
    assert_eq!(
        [1, 6, 11, 16, 31].map(|terrain| ground(terrain, 0).band()),
        [0, 1, 2, 4, 7]
    );
}

#[test]
fn a_piece_written_back_keeps_the_top_3_bits_of_its_ground_byte() {
    let mut bytes = [0; 16];
    bytes[11] = 128 + 32 + 9;
    bytes[14] = 7 * 16 + 6;
    let mut record = PointRecord(bytes);
    assert_eq!(record.piece(Piece::UpperRight), ground(9, 7));
    assert_eq!(
        record.ground(Piece::UpperRight).flags(),
        GroundFlags::NO_TILE | GroundFlags::from_bits_retain(128)
    );

    record.set_piece(Piece::UpperRight, ground(255, 16 + 1));
    assert_eq!(record.bytes()[11], 128 + 32 + 31);
    assert_eq!(record.bytes()[14], 16 + 6);
}

#[test]
fn the_shape_is_the_low_6_bits_of_byte_6() {
    let mut bytes = [0; 16];
    bytes[6] = 128 + 64 + 3;
    let mut record = PointRecord(bytes);
    assert_eq!(record.shape().get(), 3);
    record.set_shape(SquareShape::new(46).unwrap());
    assert_eq!(record.bytes()[6], 128 + 64 + 46);
    assert_eq!(record.shape().get(), 46);
}

#[test]
fn a_stored_point_keeps_its_ground() {
    let mut record = PointRecord::default();
    record.set_piece(Piece::UpperLeft, ground(13, 4));
    record.store(MapPoint::new(31).unwrap());
    assert_eq!(record.height(), 31);
    assert_eq!(
        record.bytes(),
        [0, 0, 0, 0, 31, 31, 0, 0, 255, 0, 13, 0, 0, 0, 4, 0]
    );
}

#[test]
fn a_part_o_matic_mark_takes_the_top_2_bits_of_the_height_byte() {
    let mut record = PointRecord::default();
    record.store(MapPoint::new(31).unwrap());
    record.set_machine_mark(3);
    assert_eq!((record.height(), record.machine_mark()), (31, 3));
    assert_eq!(record.bytes()[5], 3 * 64 + 31);
    record.set_machine_mark(4);
    assert_eq!((record.height(), record.machine_mark()), (31, 0));
}
