use super::*;

const HOME: u32 = 7;
const OTHER: u32 = 9;

fn taken(queue: &mut KeyQueue) -> Vec<KeyCode> {
    std::iter::from_fn(|| queue.take(ModifierKeys::empty()))
        .map(|taken| taken.code)
        .collect()
}

#[test]
fn a_held_key_gives_a_code_at_once_then_after_250_ms_and_every_125_ms() {
    let mut queue = KeyQueue::default();
    queue.press(HOME, KeyCode::Home, 1_000);
    queue.poll(1_249);
    assert_eq!(taken(&mut queue), [KeyCode::Home]);
    queue.poll(1_250);
    assert_eq!(taken(&mut queue), [KeyCode::Home]);
    queue.poll(1_374);
    assert_eq!(taken(&mut queue), []);
    queue.poll(1_625);
    assert_eq!(
        taken(&mut queue),
        [KeyCode::Home; 3],
        "one for each 125 ms that has passed"
    );
    queue.release(HOME);
    queue.poll(5_000);
    assert_eq!(taken(&mut queue), []);
}

#[test]
fn only_the_key_pressed_last_repeats_and_only_its_own_release_stops_it() {
    let mut queue = KeyQueue::default();
    queue.press(HOME, KeyCode::Home, 0);
    queue.press(OTHER, KeyCode::Other, 10);
    queue.release(HOME);
    queue.poll(260);
    assert_eq!(
        taken(&mut queue),
        [KeyCode::Home, KeyCode::Other, KeyCode::Other],
        "the codes come off in the order they went on, one a step"
    );
    queue.release(OTHER);
    queue.poll(1_000);
    assert_eq!(queue.take(ModifierKeys::empty()), None);
}

#[test]
fn the_ring_drops_what_it_has_no_room_for_and_clearing_empties_it() {
    let mut queue = KeyQueue::default();
    for now in 0..40 {
        queue.press(OTHER, KeyCode::Other, now);
    }
    queue.press(HOME, KeyCode::Home, 40);
    assert_eq!(taken(&mut queue), [KeyCode::Other; KeyQueue::ROOM]);

    queue.press(HOME, KeyCode::Home, 50);
    queue.clear();
    queue.poll(10_000);
    assert_eq!(
        queue.take(ModifierKeys::empty()),
        None,
        "the repeating key is forgotten too"
    );
}

#[test]
fn a_code_takes_the_modifier_bits_of_the_keys_held_as_it_comes_off() {
    let bits = |held: ModifierKeys| {
        let mut queue = KeyQueue::default();
        queue.press(HOME, KeyCode::Home, 0);
        queue.take(held).map(|taken| (taken.code, taken.modifiers.bits()))
    };
    assert_eq!(bits(ModifierKeys::empty()), Some((KeyCode::Home, 0)));
    assert_eq!(bits(ModifierKeys::LEFT_SHIFT), Some((KeyCode::Home, 1)));
    assert_eq!(bits(ModifierKeys::RIGHT_SHIFT), Some((KeyCode::Home, 1)));
    assert_eq!(bits(ModifierKeys::LEFT_CTRL), Some((KeyCode::Home, 4)));
    assert_eq!(bits(ModifierKeys::RIGHT_CTRL), Some((KeyCode::Home, 4)));
    assert_eq!(bits(ModifierKeys::LEFT_ALT), Some((KeyCode::Home, 8)));
    assert_eq!(bits(ModifierKeys::all()), Some((KeyCode::Home, 13)));
    assert_eq!(
        bits(ModifierKeys::EXTRA),
        Some((KeyCode::Home, 0)),
        "bit 32 is cleared again"
    );
}

#[test]
fn the_extra_key_gives_its_own_code_on_every_step_that_finds_the_ring_empty() {
    let mut queue = KeyQueue::default();
    let held = ModifierKeys::EXTRA | ModifierKeys::LEFT_SHIFT;
    assert_eq!(queue.take(ModifierKeys::LEFT_SHIFT), None, "no key, no code");
    queue.press(HOME, KeyCode::Home, 0);
    let codes: Vec<_> = (0..3).map(|_| queue.take(held).map(|taken| taken.code)).collect();
    assert_eq!(
        codes,
        [
            Some(KeyCode::Home),
            Some(KeyCode::Scan(86)),
            Some(KeyCode::Scan(86))
        ],
        "what waits on the ring comes first"
    );
}

#[test]
fn a_scan_code_is_its_own_code_but_home_and_the_arrows_take_the_keypads() {
    assert_eq!(KeyCode::of_scan(30).number(), Some(30));
    assert_eq!(KeyCode::of_scan(199).number(), Some(71));
    assert_eq!(KeyCode::of_scan(205).number(), Some(77));
    let taken = Taken {
        code: KeyCode::of_scan(30),
        modifiers: Modifiers::SHIFT,
    };
    assert_eq!(taken.whole(), Some(286));
}
