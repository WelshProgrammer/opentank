use super::*;
use crate::object::{Flags, Side};

const ONE: i32 = Fixed::ONE.0;

#[test]
fn a_number_sets_and_clears_flags_and_gives_a_side() {
    let setup = |projectile| Facts::of(projectile).setup;
    let rock = setup(Projectile::StalagBlaster);
    assert_eq!(
        (rock.set, rock.clear),
        (Flags::empty(), Flags::LIMITED | Flags::DRAGGED)
    );
    assert!(rock.aloft);
    assert_eq!(rock.side, Side::Nobody);
    assert_eq!(setup(Projectile::GrenadeLauncher).side, Side::Anyone);
    assert_eq!(setup(Projectile::StoneAgeFlamethrower).set, Flags::NO_GRAVITY);
    let empty = setup(Projectile::Projectile24);
    assert_eq!(
        (empty.set, empty.clear, empty.aloft),
        (Flags::empty(), Flags::empty(), false)
    );
    assert_eq!(empty.side, Side::Player(Player::new(0)));
    assert_eq!(
        [rock.side, empty.side, Side::Player(Player::new(3)), Side::Anyone].map(Side::raw),
        [4, 0, 3, 5]
    );
    let abc = setup(Projectile::AbcCannon);
    let flags = (Flags::NEW | abc.set) - abc.clear;
    assert!(!flags.contains(Flags::TUMBLES), "set first and then cleared");
}

#[test]
fn a_throw_starts_at_a_point_of_the_throwers_own_frame() {
    let quarter_turn = Matrix::new([[0, 0, ONE, 5 * ONE], [0, ONE, 0, 2 * ONE], [-ONE, 0, 0, 3 * ONE]]);
    assert_eq!(
        start(&quarter_turn, Some([ONE / 2, ONE / 4, ONE]), 9 * ONE),
        [6 * ONE, 2 * ONE + ONE / 4, 3 * ONE - ONE / 2]
    );
    assert_eq!(
        start(&quarter_turn, None, ONE / 2),
        [5 * ONE + ONE / 2, 2 * ONE, 3 * ONE],
        "with no point, the third column times the reach"
    );
}

#[test]
fn a_lob_comes_down_on_its_target_when_it_loses_8_192_a_step() {
    let thrown = lob([0, ONE, 0], [8 * ONE, ONE, 0], Fixed(ONE));
    assert_eq!(thrown.position, [0, ONE, 0]);
    assert_eq!(
        thrown.velocity,
        [ONE, 8 * 4_096, 0],
        "8 steps: half the fall of each, times 8"
    );
    assert_eq!(thrown.flight, 11, "8 steps and 3.5, cut down");
    let mut y = ONE;
    let mut speed = thrown.velocity[1];
    for _ in 0..8 {
        speed -= 8_192;
        y += speed;
    }
    assert_eq!(
        y,
        ONE - 8 * 4_096,
        "level with the target half a step's fall early"
    );

    let up = lob([0, 0, 0], [0, 4 * ONE, 4 * ONE], Fixed(2 * ONE));
    assert_eq!(
        up.velocity,
        [0, 2 * 4_096 + 2 * ONE, 2 * ONE],
        "2 steps, and 4 points to climb"
    );
    assert_eq!(up.flight, 5);

    let near = lob([0, 0, 0], [ONE / 2, 0, 0], Fixed(ONE));
    assert_eq!(near.velocity, [ONE / 2, 4_096, 0], "no faster than the distance");
    assert_eq!(near.flight, 4);

    let still = lob([ONE, 0, ONE], [ONE, 9 * ONE, ONE], Fixed(ONE));
    assert_eq!((still.velocity, still.flight), ([0; 3], 1));
}

#[test]
fn a_straight_shot_starts_behind_the_muzzle_and_lives_for_its_range() {
    let range = Fixed(6 * ONE);
    let thrown = straight(
        [ONE, ONE, ONE],
        [ONE, ONE, 9 * ONE],
        Fixed(2 * ONE),
        range,
        -ONE / 2,
    );
    assert_eq!(thrown.velocity, [0, 0, 2 * ONE]);
    assert_eq!(
        thrown.position,
        [ONE, ONE, ONE + ONE / 2 - 2 * ONE],
        "the lowest z of its box ahead, and a step back"
    );
    assert_eq!(thrown.flight, 4, "3 steps of range and 1.5, cut down");

    let slant = straight([0, 0, 0], [3 * ONE, 4 * ONE, 0], Fixed(10 * ONE), range, 0);
    assert_eq!(
        slant.velocity,
        [3 * ONE, 4 * ONE, 0],
        "no faster than the distance"
    );
    assert_eq!(slant.flight, 2, "6 over 5, and 1.5");

    let still = straight([ONE, 0, 0], [ONE, 0, 0], Fixed(ONE), range, -ONE);
    assert_eq!(
        (still.position, still.velocity, still.flight),
        ([ONE, 0, 0], [0; 3], 1)
    );
}
