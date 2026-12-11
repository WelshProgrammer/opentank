//! What the player asks of the game in a step, gathered from the keys and the mouse between
//! steps.

use tt_platform::{Key, MouseButton, Place};
use tt_world::local::input::{Buttons, Input};
use tt_world::local::keys::{KeyCode, ModifierKeys, Modifiers, scan};
pub use tt_world::local::steer::Keys;

/// The keys and the mouse between two steps: what is held now, what went down since the last
/// step, and how far the mouse has moved. A key tapped and let go between two steps still
/// counts.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Held {
    down: Keys,
    pressed: Keys,
    /// The two buttons as the mouse holds them and as F and G hold them.
    mouse: Buttons,
    letters: Buttons,
    clicked: Buttons,
    /// The mouse's movement that no step has read yet, across and down.
    moved: [f32; 2],
}

impl Held {
    /// A key went down.
    pub fn press(&mut self, key: Keys) {
        self.down |= key;
        self.pressed |= key;
    }

    /// A key came up.
    pub fn release(&mut self, key: Keys) {
        self.down -= key;
    }

    /// A button of the mouse went down.
    pub fn press_mouse(&mut self, button: Buttons) {
        self.mouse |= button;
        self.clicked |= button;
    }

    /// A button of the mouse came up.
    pub fn release_mouse(&mut self, button: Buttons) {
        self.mouse -= button;
    }

    /// A key that stands for a button went down.
    pub fn press_letter(&mut self, button: Buttons) {
        self.letters |= button;
        self.clicked |= button;
    }

    /// A key that stands for a button came up.
    pub fn release_letter(&mut self, button: Buttons) {
        self.letters -= button;
    }

    /// The mouse moved.
    pub fn move_mouse(&mut self, across: f32, down: f32) {
        self.moved[0] += across;
        self.moved[1] += down;
    }

    /// What the steps now due are given: every key held now or pressed since the last call.
    pub fn take(&mut self) -> Keys {
        let keys = self.down | self.pressed;
        self.pressed = Keys::empty();
        keys
    }

    /// What one step reads of the mouse, with `modifiers` the target and add buttons the
    /// keyboard holds. The counts are the whole counts moved since the last call, and a part
    /// count left over waits for the next. The buttons are those held now or pressed since the
    /// last call. The caller makes the edge bits.
    pub fn take_input(&mut self, modifiers: Buttons) -> Input {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the value is held within 16 bits first"
        )]
        let counts = self
            .moved
            .map(|moved| moved.trunc().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16);
        for (moved, count) in self.moved.iter_mut().zip(counts) {
            *moved -= f32::from(count);
        }
        let buttons = self.mouse | self.letters | self.clicked | modifiers;
        self.clicked = Buttons::empty();
        Input { counts, buttons }
    }
}

/// The code the key queue holds for `key` at `place`. The keypad's 7, 8, 4, 6 and 2 count as
/// Home and the arrows.
///
/// Cheat mode's two keys go by their place on the keyboard, whatever its layout prints on
/// them: the key right of the semicolon, and the key left of Enter on a European keyboard
/// (above it on an American one).
pub(super) fn key_code(key: Key, place: Place) -> KeyCode {
    match place.scan_code() {
        Some(scan::APOSTROPHE) => return KeyCode::NextCheat,
        Some(scan::BACKSLASH) => return KeyCode::Cheat,
        _ => {}
    }
    match key {
        Key::HOME | Key::KP_7 => KeyCode::Home,
        Key::LEFT | Key::KP_4 => KeyCode::Arrow(Keys::LEFT),
        Key::RIGHT | Key::KP_6 => KeyCode::Arrow(Keys::RIGHT),
        Key::UP | Key::KP_8 => KeyCode::Arrow(Keys::UP),
        Key::DOWN | Key::KP_2 => KeyCode::Arrow(Keys::DOWN),
        Key::BACKSPACE => KeyCode::Backspace,
        Key::LEFT_BRACKET => KeyCode::Previous,
        Key::RIGHT_BRACKET => KeyCode::Next,
        Key::F5 => KeyCode::Quicksave,
        Key::F8 => KeyCode::Quickload,
        Key::F9 => KeyCode::MouseMode,
        Key::P => KeyCode::Pause,
        Key::ESCAPE => KeyCode::Escape,
        Key::Y => KeyCode::Yes,
        Key::N => KeyCode::No,
        Key::SPACE => KeyCode::Space,
        Key::S => KeyCode::Stop,
        Key::T => KeyCode::Panel,
        Key::TAB => KeyCode::Tab,
        Key::NUM_1 => KeyCode::Group(0),
        Key::NUM_2 => KeyCode::Group(1),
        Key::NUM_3 => KeyCode::Group(2),
        Key::NUM_4 => KeyCode::Group(3),
        Key::NUM_5 => KeyCode::Group(4),
        Key::NUM_6 => KeyCode::Group(5),
        Key::COMMA => KeyCode::ZoomOut,
        Key::PERIOD => KeyCode::ZoomIn,
        _ => KeyCode::Other,
    }
}

/// The modifier key the original reads `key` at `place` as, which is none for most keys.
pub(super) fn modifier_key(key: Key, place: Place) -> ModifierKeys {
    match key {
        _ if place == Place::BESIDE_LEFT_SHIFT => ModifierKeys::EXTRA,
        Key::LEFT_SHIFT => ModifierKeys::LEFT_SHIFT,
        Key::RIGHT_SHIFT => ModifierKeys::RIGHT_SHIFT,
        Key::LEFT_CTRL => ModifierKeys::LEFT_CTRL,
        Key::RIGHT_CTRL => ModifierKeys::RIGHT_CTRL,
        Key::LEFT_ALT => ModifierKeys::LEFT_ALT,
        _ => ModifierKeys::empty(),
    }
}

/// The key of the game that `key` is, which is none at all for most keys.
pub(super) fn game_key(key: Key) -> Keys {
    match key {
        Key::LEFT => Keys::LEFT,
        Key::RIGHT => Keys::RIGHT,
        Key::UP => Keys::UP,
        Key::DOWN => Keys::DOWN,
        _ => Keys::empty(),
    }
}

/// The button of the input record that `key` holds down: F the first and G the second.
pub(super) fn button_key(key: Key) -> Buttons {
    match key {
        Key::F => Buttons::ACT,
        Key::G => Buttons::MAGNET,
        _ => Buttons::empty(),
    }
}

/// The button of the input record that a button of the mouse holds down.
pub(super) fn mouse_button(button: MouseButton) -> Buttons {
    match button {
        MouseButton::First => Buttons::ACT,
        MouseButton::Second => Buttons::MAGNET,
        MouseButton::Other => Buttons::empty(),
    }
}

/// The target and add buttons as the modifier keys hold them: Ctrl and Shift.
pub(super) fn modifier_buttons(keys: ModifierKeys) -> Buttons {
    let modifiers = keys.modifiers();
    let mut buttons = Buttons::empty();
    buttons.set(Buttons::TARGET, modifiers.contains(Modifiers::CTRL));
    buttons.set(Buttons::ADD, modifiers.contains(Modifiers::SHIFT));
    buttons
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_counts_for_every_step_until_it_comes_up() {
        let mut keys = Held::default();
        assert_eq!(keys.take(), Keys::empty());
        keys.press(Keys::LEFT);
        keys.press(Keys::DOWN);
        assert_eq!(keys.take(), Keys::LEFT | Keys::DOWN);
        assert_eq!(keys.take(), Keys::LEFT | Keys::DOWN);
        keys.release(Keys::LEFT);
        assert_eq!(keys.take(), Keys::DOWN);
        keys.release(Keys::DOWN);
        assert_eq!(keys.take(), Keys::empty());
    }

    #[test]
    fn a_key_tapped_between_two_steps_counts_for_one() {
        let mut keys = Held::default();
        keys.press(Keys::UP);
        keys.release(Keys::UP);
        keys.press(Keys::RIGHT);
        assert_eq!(keys.take(), Keys::UP | Keys::RIGHT);
        assert_eq!(keys.take(), Keys::RIGHT);
        keys.release(Keys::LEFT);
        assert_eq!(keys.take(), Keys::RIGHT);
    }

    #[test]
    fn the_mouses_movement_goes_to_one_step_in_whole_counts() {
        let mut held = Held::default();
        held.move_mouse(3.0, -2.0);
        held.move_mouse(6.5, -7.25);
        assert_eq!(held.take_input(Buttons::empty()).counts, [9, -9]);
        assert_eq!(held.take_input(Buttons::empty()).counts, [0, 0]);
        held.move_mouse(0.5, -0.75);
        assert_eq!(
            held.take_input(Buttons::empty()).counts,
            [1, -1],
            "with what was left over"
        );
        held.move_mouse(1.0e9, -1.0e9);
        assert_eq!(held.take_input(Buttons::empty()).counts, [i16::MAX, i16::MIN]);
    }

    #[test]
    fn a_button_is_held_by_the_mouse_or_by_its_letter_and_a_tap_counts_for_one_step() {
        let mut held = Held::default();
        let buttons = |held: &mut Held| held.take_input(Buttons::ADD).buttons;
        held.press_mouse(Buttons::ACT);
        held.release_mouse(Buttons::ACT);
        assert_eq!(buttons(&mut held), Buttons::ACT | Buttons::ADD);
        assert_eq!(buttons(&mut held), Buttons::ADD);

        held.press_mouse(Buttons::MAGNET);
        held.press_letter(Buttons::MAGNET);
        held.release_mouse(Buttons::MAGNET);
        buttons(&mut held);
        assert_eq!(
            buttons(&mut held),
            Buttons::MAGNET | Buttons::ADD,
            "G still holds it"
        );
        held.release_letter(Buttons::MAGNET);
        assert_eq!(buttons(&mut held), Buttons::ADD);
    }

    #[test]
    fn cheat_modes_keys_go_by_their_place_whatever_key_the_layout_gives() {
        const APOSTROPHE: Place = Place(52);
        const BACKSLASH: Place = Place(49);
        const HASH_LEFT_OF_ENTER: Place = Place(50);
        assert_eq!(key_code(Key::Y, APOSTROPHE), KeyCode::NextCheat);
        assert_eq!(key_code(Key::N, BACKSLASH), KeyCode::Cheat);
        assert_eq!(key_code(Key::Y, HASH_LEFT_OF_ENTER), KeyCode::Cheat);
        assert_eq!(key_code(Key::Y, Place(28)), KeyCode::Yes, "the Y key's own place");
    }
}
