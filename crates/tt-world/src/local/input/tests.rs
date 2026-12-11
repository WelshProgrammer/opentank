use super::*;

#[test]
fn a_push_is_a_map_point_for_each_8_counts_rounded_down() {
    let pushes = |counts: [i16; 2]| {
        Input {
            counts,
            buttons: Buttons::empty(),
        }
        .pushes()
    };
    assert_eq!(pushes([0, 7]), [0, 0]);
    assert_eq!(pushes([8, 15]), [65_536, 65_536]);
    assert_eq!(pushes([16, 100]), [131_072, 786_432]);
    assert_eq!(pushes([-1, -8]), [-65_536, -65_536], "towards minus infinity");
    assert_eq!(pushes([-9, i16::MIN]), [-131_072, -268_435_456]);
    assert_eq!(pushes([i16::MAX, 0]), [268_369_920, 0]);
}

#[test]
fn the_edge_bits_say_which_button_changed_since_the_step_before() {
    let mut edges = Edges::default();
    let first = Buttons::ACT;
    let second = Buttons::MAGNET;
    let steps = [
        (first, first | Buttons::ACT_CHANGED),
        (first, first),
        (
            first | second | Buttons::ADD,
            first | second | Buttons::ADD | Buttons::UNUSED_6,
        ),
        (
            second | Buttons::TARGET,
            second | Buttons::TARGET | Buttons::ACT_CHANGED,
        ),
        (Buttons::empty(), Buttons::UNUSED_6),
        (Buttons::empty(), Buttons::empty()),
    ];
    for (held, expected) in steps {
        assert_eq!(edges.step(held), expected, "with {held:?} held");
    }
}

#[test]
fn act_is_the_first_button_going_down() {
    let mut edges = Edges::default();
    let acts: Vec<bool> = [true, true, false, false, true]
        .into_iter()
        .map(|down| {
            let held = if down { Buttons::ACT } else { Buttons::empty() };
            edges.step(held).acts()
        })
        .collect();
    assert_eq!(
        acts,
        [true, false, false, false, true],
        "coming up changes the bit and is no act"
    );
    assert!(
        !edges.step(Buttons::ACT_CHANGED | Buttons::MAGNET).acts(),
        "the edge bits are made afresh"
    );
}
