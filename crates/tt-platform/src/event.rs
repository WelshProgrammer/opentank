//! The events a caller is told about.

use sdl3_sys::events::{SDL_Event, SDL_EventType};
use sdl3_sys::keycode::SDL_Keycode;
use sdl3_sys::mouse::{SDL_BUTTON_LEFT, SDL_BUTTON_RIGHT, SDL_MOUSEWHEEL_FLIPPED};
use sdl3_sys::scancode::SDL_Scancode;

/// A key, by the keycode its place has in the keyboard's layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(pub u32);

impl Key {
    /// Escape.
    pub const ESCAPE: Self = Self(SDL_Keycode::ESCAPE.0);
    /// The left arrow.
    pub const LEFT: Self = Self(SDL_Keycode::LEFT.0);
    /// The right arrow.
    pub const RIGHT: Self = Self(SDL_Keycode::RIGHT.0);
    /// The up arrow.
    pub const UP: Self = Self(SDL_Keycode::UP.0);
    /// The down arrow.
    pub const DOWN: Self = Self(SDL_Keycode::DOWN.0);
    /// The space bar.
    pub const SPACE: Self = Self(SDL_Keycode::SPACE.0);
    /// Enter.
    pub const RETURN: Self = Self(SDL_Keycode::RETURN.0);
    /// Enter on the keypad.
    pub const KP_ENTER: Self = Self(SDL_Keycode::KP_ENTER.0);
    /// The letter C.
    pub const C: Self = Self(SDL_Keycode::C.0);
    /// The letter F.
    pub const F: Self = Self(SDL_Keycode::F.0);
    /// The letter V.
    pub const V: Self = Self(SDL_Keycode::V.0);
    /// The letter G.
    pub const G: Self = Self(SDL_Keycode::G.0);
    /// The letter O.
    pub const O: Self = Self(SDL_Keycode::O.0);
    /// The letter P.
    pub const P: Self = Self(SDL_Keycode::P.0);
    /// The letter Z.
    pub const Z: Self = Self(SDL_Keycode::Z.0);
    /// The letter S.
    pub const S: Self = Self(SDL_Keycode::S.0);
    /// The letter T.
    pub const T: Self = Self(SDL_Keycode::T.0);
    /// The letter Y.
    pub const Y: Self = Self(SDL_Keycode::Y.0);
    /// The letter N.
    pub const N: Self = Self(SDL_Keycode::N.0);
    /// Tab.
    pub const TAB: Self = Self(SDL_Keycode::TAB.0);
    /// The figures 1 to 6 of the top row.
    pub const NUM_1: Self = Self(SDL_Keycode::_1.0);
    pub const NUM_2: Self = Self(SDL_Keycode::_2.0);
    pub const NUM_3: Self = Self(SDL_Keycode::_3.0);
    pub const NUM_4: Self = Self(SDL_Keycode::_4.0);
    pub const NUM_5: Self = Self(SDL_Keycode::_5.0);
    pub const NUM_6: Self = Self(SDL_Keycode::_6.0);
    /// The comma.
    pub const COMMA: Self = Self(SDL_Keycode::COMMA.0);
    /// The full stop.
    pub const PERIOD: Self = Self(SDL_Keycode::PERIOD.0);
    /// Home.
    pub const HOME: Self = Self(SDL_Keycode::HOME.0);
    /// 7 on the keypad, which is its Home.
    pub const KP_7: Self = Self(SDL_Keycode::KP_7.0);
    /// 8 on the keypad, which is its up arrow.
    pub const KP_8: Self = Self(SDL_Keycode::KP_8.0);
    /// 4 on the keypad, which is its left arrow.
    pub const KP_4: Self = Self(SDL_Keycode::KP_4.0);
    /// 6 on the keypad, which is its right arrow.
    pub const KP_6: Self = Self(SDL_Keycode::KP_6.0);
    /// 2 on the keypad, which is its down arrow.
    pub const KP_2: Self = Self(SDL_Keycode::KP_2.0);
    /// Backspace.
    pub const BACKSPACE: Self = Self(SDL_Keycode::BACKSPACE.0);
    /// The letter X.
    pub const X: Self = Self(SDL_Keycode::X.0);
    /// F5.
    pub const F5: Self = Self(SDL_Keycode::F5.0);
    /// F8.
    pub const F8: Self = Self(SDL_Keycode::F8.0);
    /// F9.
    pub const F9: Self = Self(SDL_Keycode::F9.0);
    /// The left square bracket.
    pub const LEFT_BRACKET: Self = Self(SDL_Keycode::LEFTBRACKET.0);
    /// The right square bracket.
    pub const RIGHT_BRACKET: Self = Self(SDL_Keycode::RIGHTBRACKET.0);
    /// The left Shift.
    pub const LEFT_SHIFT: Self = Self(SDL_Keycode::LSHIFT.0);
    /// The right Shift.
    pub const RIGHT_SHIFT: Self = Self(SDL_Keycode::RSHIFT.0);
    /// The left Ctrl.
    pub const LEFT_CTRL: Self = Self(SDL_Keycode::LCTRL.0);
    /// The right Ctrl.
    pub const RIGHT_CTRL: Self = Self(SDL_Keycode::RCTRL.0);
    /// The left Alt.
    pub const LEFT_ALT: Self = Self(SDL_Keycode::LALT.0);
}

/// A key, by its place on the keyboard whatever the layout prints on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Place(pub i32);

impl Place {
    /// The scan code the original reads for the key at this place: the PC keyboard's set 1
    /// code, with 128 added for the extended keys. `None` for a key a PC keyboard does not
    /// have.
    #[must_use]
    pub fn scan_code(self) -> Option<u8> {
        const LETTERS: [u8; 26] = [
            30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45,
            21, 44,
        ];
        const ROW: [u8; 26] = [
            2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 28, 1, 14, 15, 57, 12, 13, 26, 27, 43, 43, 39, 40, 41, 51, 52,
        ];
        let usage = usize::try_from(self.0).ok()?;
        Some(match usage {
            4..=29 => LETTERS[usage - 4],
            30..=55 => ROW[usage - 30],
            56 => 53,
            57 => 58,
            58..=67 => u8::try_from(usage).ok()? + 1,
            68 => 87,
            69 => 88,
            71 => 70,
            73 => 210,
            74 => 199,
            75 => 201,
            76 => 211,
            77 => 207,
            78 => 209,
            79 => 205,
            80 => 203,
            81 => 208,
            82 => 200,
            83 => 69,
            84 => 181,
            85 => 55,
            86 => 74,
            87 => 78,
            88 => 156,
            89..=99 => [79, 80, 81, 75, 76, 77, 71, 72, 73, 82, 83][usage - 89],
            100 => 86,
            224 => 29,
            225 => 42,
            226 => 56,
            228 => 157,
            229 => 54,
            230 => 184,
            _ => return None,
        })
    }

    /// The key a European keyboard has between the left Shift and the first letter of the
    /// bottom row.
    pub const BESIDE_LEFT_SHIFT: Self = Self(SDL_Scancode::NONUSBACKSLASH.0);
}

/// A button of the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// The first button, the left of a right-handed mouse.
    First,
    /// The second button, the right of a right-handed mouse.
    Second,
    /// Any other button.
    Other,
}

impl MouseButton {
    fn from_sdl(button: u8) -> Self {
        match i32::from(button) {
            SDL_BUTTON_LEFT => Self::First,
            SDL_BUTTON_RIGHT => Self::Second,
            _ => Self::Other,
        }
    }
}

/// What happened to the window, the keyboard or the mouse. Anything this crate does not
/// translate arrives as [`Event::Other`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// The user asked to quit: the window was closed, or the system is shutting down.
    Quit,
    /// A key went down.
    KeyDown {
        /// The key.
        key: Key,
        /// Where the key is.
        place: Place,
        /// Whether the key is repeating because it is held.
        repeat: bool,
    },
    /// A key came up.
    KeyUp {
        /// The key.
        key: Key,
        /// Where the key is.
        place: Place,
    },
    /// The mouse moved by this much across and down, in the units the mouse reports, to the
    /// point (`x`, `y`) of the window.
    MouseMoved {
        /// The movement across, to the right.
        across: f32,
        /// The movement down.
        down: f32,
        /// Where the cursor is now across the window, from its left.
        x: f32,
        /// Where the cursor is now down the window, from its top.
        y: f32,
    },
    /// A button of the mouse went down.
    MouseDown(MouseButton),
    /// A button of the mouse came up.
    MouseUp(MouseButton),
    /// The mouse's wheel turned by this many notches, away from the user above 0 and toward
    /// the user below, whichever way the system flips it; a fine wheel gives parts of one.
    Wheel(f32),
    /// The window has to be drawn again: it was uncovered or resized.
    Exposed,
    /// The window is no longer the one the keyboard types into.
    FocusLost,
    /// The window is the one the keyboard types into again.
    FocusGained,
    /// An event with no translation.
    Other,
}

impl Event {
    pub(crate) fn from_sdl(raw: &SDL_Event) -> Self {
        // SAFETY: every member of the SDL_Event union starts with the 32-bit type tag.
        let kind = SDL_EventType(unsafe { raw.r#type });
        match kind {
            SDL_EventType::QUIT => Self::Quit,
            SDL_EventType::KEY_DOWN => {
                // SAFETY: the tag says this is a keyboard event.
                let key = unsafe { raw.key };
                Self::KeyDown {
                    key: Key(key.key.0),
                    place: Place(key.scancode.0),
                    repeat: key.repeat,
                }
            }
            SDL_EventType::KEY_UP => {
                // SAFETY: the tag says this is a keyboard event.
                let key = unsafe { raw.key };
                Self::KeyUp {
                    key: Key(key.key.0),
                    place: Place(key.scancode.0),
                }
            }
            SDL_EventType::MOUSE_MOTION => {
                // SAFETY: the tag says this is a mouse motion event.
                let motion = unsafe { raw.motion };
                Self::MouseMoved {
                    across: motion.xrel,
                    down: motion.yrel,
                    x: motion.x,
                    y: motion.y,
                }
            }
            SDL_EventType::MOUSE_BUTTON_DOWN | SDL_EventType::MOUSE_BUTTON_UP => {
                // SAFETY: the tag says this is a mouse button event.
                let button = MouseButton::from_sdl(unsafe { raw.button }.button);
                if kind == SDL_EventType::MOUSE_BUTTON_DOWN {
                    Self::MouseDown(button)
                } else {
                    Self::MouseUp(button)
                }
            }
            SDL_EventType::MOUSE_WHEEL => {
                // SAFETY: the tag says this is a mouse wheel event.
                let wheel = unsafe { raw.wheel };
                let flipped = wheel.direction == SDL_MOUSEWHEEL_FLIPPED;
                Self::Wheel(if flipped { -wheel.y } else { wheel.y })
            }
            SDL_EventType::WINDOW_EXPOSED => Self::Exposed,
            SDL_EventType::WINDOW_FOCUS_LOST => Self::FocusLost,
            SDL_EventType::WINDOW_FOCUS_GAINED => Self::FocusGained,
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use sdl3_sys::events::{
        SDL_KeyboardEvent, SDL_MouseButtonEvent, SDL_MouseMotionEvent, SDL_MouseWheelEvent,
    };

    use super::*;

    const PLACE: SDL_Scancode = SDL_Scancode::NONUSBACKSLASH;

    fn keyboard(kind: SDL_EventType, key: SDL_Keycode, repeat: bool) -> SDL_Event {
        SDL_Event {
            key: SDL_KeyboardEvent {
                r#type: kind,
                key,
                scancode: PLACE,
                repeat,
                ..SDL_KeyboardEvent::default()
            },
        }
    }

    #[test]
    fn a_key_going_down_and_coming_up_are_told_apart() {
        let down = keyboard(SDL_EventType::KEY_DOWN, SDL_Keycode::LEFT, false);
        assert_eq!(
            Event::from_sdl(&down),
            Event::KeyDown {
                key: Key::LEFT,
                place: Place::BESIDE_LEFT_SHIFT,
                repeat: false
            }
        );
        let held = keyboard(SDL_EventType::KEY_DOWN, SDL_Keycode::ESCAPE, true);
        assert_eq!(
            Event::from_sdl(&held),
            Event::KeyDown {
                key: Key::ESCAPE,
                place: Place::BESIDE_LEFT_SHIFT,
                repeat: true
            }
        );
        let up = keyboard(SDL_EventType::KEY_UP, SDL_Keycode::DOWN, false);
        let place = Place::BESIDE_LEFT_SHIFT;
        assert_eq!(
            Event::from_sdl(&up),
            Event::KeyUp {
                key: Key::DOWN,
                place
            }
        );
    }

    #[test]
    fn the_four_arrows_are_four_keys() {
        let arrows = [Key::LEFT, Key::RIGHT, Key::UP, Key::DOWN];
        for (at, key) in arrows.iter().enumerate() {
            assert!(!arrows[..at].contains(key));
            assert_ne!(*key, Key::ESCAPE);
        }
    }

    #[test]
    fn quitting_exposure_focus_and_anything_else_are_translated() {
        let event = |kind: SDL_EventType| SDL_Event { r#type: kind.0 };
        assert_eq!(Event::from_sdl(&event(SDL_EventType::QUIT)), Event::Quit);
        assert_eq!(
            Event::from_sdl(&event(SDL_EventType::WINDOW_FOCUS_LOST)),
            Event::FocusLost
        );
        assert_eq!(
            Event::from_sdl(&event(SDL_EventType::WINDOW_FOCUS_GAINED)),
            Event::FocusGained
        );
        assert_eq!(
            Event::from_sdl(&event(SDL_EventType::WINDOW_EXPOSED)),
            Event::Exposed
        );
        assert_eq!(
            Event::from_sdl(&event(SDL_EventType::CLIPBOARD_UPDATE)),
            Event::Other
        );
    }

    #[test]
    fn the_wheel_tells_its_notches_away_from_the_user() {
        let wheel = |y: f32, direction| SDL_Event {
            wheel: SDL_MouseWheelEvent {
                r#type: SDL_EventType::MOUSE_WHEEL,
                y,
                direction,
                ..SDL_MouseWheelEvent::default()
            },
        };
        let normal = sdl3_sys::mouse::SDL_MOUSEWHEEL_NORMAL;
        assert_eq!(Event::from_sdl(&wheel(1.0, normal)), Event::Wheel(1.0));
        assert_eq!(Event::from_sdl(&wheel(-0.5, normal)), Event::Wheel(-0.5));
        assert_eq!(
            Event::from_sdl(&wheel(2.0, SDL_MOUSEWHEEL_FLIPPED)),
            Event::Wheel(-2.0)
        );
    }

    #[test]
    fn the_mouse_tells_its_movement_and_its_first_two_buttons() {
        let moved = SDL_Event {
            motion: SDL_MouseMotionEvent {
                r#type: SDL_EventType::MOUSE_MOTION,
                xrel: 12.0,
                yrel: -3.5,
                x: 100.0,
                y: 50.5,
                ..SDL_MouseMotionEvent::default()
            },
        };
        assert_eq!(
            Event::from_sdl(&moved),
            Event::MouseMoved {
                across: 12.0,
                down: -3.5,
                x: 100.0,
                y: 50.5
            }
        );
        let button = |kind: SDL_EventType, button: u8| SDL_Event {
            button: SDL_MouseButtonEvent {
                r#type: kind,
                button,
                ..SDL_MouseButtonEvent::default()
            },
        };
        let (down, up) = (SDL_EventType::MOUSE_BUTTON_DOWN, SDL_EventType::MOUSE_BUTTON_UP);
        assert_eq!(
            Event::from_sdl(&button(down, 1)),
            Event::MouseDown(MouseButton::First)
        );
        assert_eq!(
            Event::from_sdl(&button(up, 3)),
            Event::MouseUp(MouseButton::Second)
        );
        assert_eq!(
            Event::from_sdl(&button(down, 2)),
            Event::MouseDown(MouseButton::Other)
        );
    }
}
