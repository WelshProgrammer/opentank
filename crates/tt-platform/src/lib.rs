//! A thin safe layer over SDL3: one window that shows a picture of palette indices, the
//! events that reach it, one stream of sound, the system's message boxes and file dialog, and
//! the Windows console.
//!
//! Everything that touches SDL is in this crate, and it knows nothing about the game. SDL is
//! called from one thread only, so [`Platform`] and [`Window`] are `!Send`.

mod audio;
mod c_text;
pub mod console;
mod dialog;
mod event;
mod fit;
mod frame;
mod window;

use std::ffi::{CStr, CString};
use std::marker::PhantomData;
use std::rc::Rc;
use std::time::Duration;

use sdl3_sys::events::{SDL_Event, SDL_PollEvent, SDL_WaitEventTimeout};
use sdl3_sys::hints::{
    SDL_HINT_AUDIO_DRIVER, SDL_HINT_OVERRIDE, SDL_HINT_RENDER_DRIVER, SDL_HINT_VIDEO_DRIVER,
    SDL_SetHintWithPriority,
};
use sdl3_sys::init::{SDL_INIT_EVENTS, SDL_INIT_VIDEO, SDL_Init, SDL_Quit, SDL_SetAppMetadata};

pub use audio::{Frame, Speaker, audio_drivers};
pub use dialog::FileFilter;
pub use event::{Event, Key, MouseButton, Place};
pub use fit::{Display, Fit, Scaling, fitting_scale};
pub use frame::{COLOURS, Palette};
pub use window::{Snapshot, Window};

/// SDL's video driver that opens no window on any display.
const DUMMY_VIDEO: &CStr = c"dummy";

/// SDL's audio driver that plays to no device.
const DUMMY_AUDIO: &CStr = c"dummy";

/// SDL's renderer that draws on the CPU.
const SOFTWARE_RENDERER: &CStr = c"software";

/// Nanoseconds in a millisecond, the unit SDL waits in.
const NANOSECONDS_IN_A_MILLISECOND: u32 = 1_000_000;

/// The most bytes of SDL's error text read, its NUL included. SDL 3 grows each thread's error
/// buffer to fit the message it formats (128 bytes when that allocation fails), so no buffer
/// size bounds it. Its messages run to a line or two, and one longer than this is cut and
/// still reported.
const ERROR_LIMIT: usize = 4_096;

/// What a platform call can fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// SDL reported a failure; the message is SDL's own.
    #[error("SDL: {0}")]
    Sdl(String),
    /// A name or a title holds a NUL byte, which SDL's strings end on.
    #[error("the text {0:?} holds a NUL byte")]
    Nul(String),
    /// A window was asked for with a width, a height or a scale of 0, or a size SDL cannot
    /// count.
    #[error("a window of {width} by {height} at {scale} times its size")]
    WindowSize {
        /// The width of the picture.
        width: u32,
        /// The height of the picture.
        height: u32,
        /// How many window units a pixel of the picture takes.
        scale: u32,
    },
    /// A frame does not hold one index, or three bytes of colour, for each pixel of the
    /// window's picture.
    #[error("a frame of {actual} values for a picture that takes {expected}")]
    FrameSize {
        /// How many indices or bytes the picture takes.
        expected: usize,
        /// How many the frame holds.
        actual: usize,
    },
    /// SDL read the window back as a surface whose sizes do not fit together.
    #[error("SDL gave a surface of {width} by {height} with rows of {pitch} bytes")]
    Surface {
        /// The surface's width in pixels.
        width: i32,
        /// The surface's height in pixels.
        height: i32,
        /// The bytes from one row to the next.
        pitch: i32,
    },
    /// More frames of sound were queued in one call than SDL can count.
    #[error("{0} frames of sound in one call")]
    SoundSize(usize),
    /// The file dialog gave a path of at least this many bytes, longer than any real path.
    #[error("the file dialog gave a path of {0} bytes or more")]
    PathLength(usize),
    /// No audio driver started, or the one that did could not open the default playback
    /// device; the message is SDL's own.
    #[error("SDL: {0}")]
    NoSoundDevice(String),
}

/// The result of a platform call.
pub type Result<T> = std::result::Result<T, Error>;

/// SDL's own account of its last failure, cut at [`ERROR_LIMIT`] bytes.
fn sdl_error() -> Error {
    // SAFETY: SDL_GetError returns a NUL-terminated string of this thread's that SDL owns.
    let message = unsafe { c_text::read_c_text(sdl3_sys::error::SDL_GetError(), ERROR_LIMIT) };
    Error::Sdl(message.lossy())
}

/// Shuts SDL down once the platform and every window opened from it have been dropped.
#[derive(Debug)]
struct Context {
    /// Whether SDL runs on its dummy video driver, which has no display to wait for.
    headless: bool,
    _not_send: PhantomData<*const ()>,
}

impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: the last owner of the context is going away, so no SDL object is still in use.
        unsafe { SDL_Quit() };
    }
}

/// SDL's video and event subsystems, started.
#[derive(Debug)]
pub struct Platform {
    context: Rc<Context>,
}

impl Platform {
    /// Starts SDL's video and event subsystems. Call once, from the main thread.
    ///
    /// `app` names the program to the desktop: it is the Wayland app id and the X11 window
    /// class.
    ///
    /// # Errors
    ///
    /// [`Error::Nul`] when `app` holds a NUL byte, and SDL's error when no video driver can
    /// start.
    pub fn init(app: &str) -> Result<Self> {
        Self::start(app, false)
    }

    /// Starts SDL as [`Platform::init`] does, on the dummy video driver when `headless`.
    fn start(app: &str, headless: bool) -> Result<Self> {
        let name = CString::new(app).map_err(|_| Error::Nul(app.to_owned()))?;
        // SAFETY: both strings are valid and NUL-terminated, SDL copies them, and it allows no
        // version.
        if !unsafe { SDL_SetAppMetadata(name.as_ptr(), std::ptr::null(), name.as_ptr()) } {
            return Err(sdl_error());
        }
        // SAFETY: a plain call with valid flags.
        if !unsafe { SDL_Init(SDL_INIT_VIDEO | SDL_INIT_EVENTS) } {
            return Err(sdl_error());
        }
        Ok(Self {
            context: Rc::new(Context {
                headless,
                _not_send: PhantomData,
            }),
        })
    }

    /// Starts SDL with its dummy video and audio drivers and its software renderer, which
    /// need no display and no sound card: a window shows nothing, [`Window::snapshot`]
    /// still gives what it would show, a window's frames never wait for a refresh
    /// ([`Window::set_vsync`]), and a [`Speaker`] plays to nothing. The drivers are set over
    /// any that the environment names.
    ///
    /// # Errors
    ///
    /// As [`Platform::init`].
    pub fn headless(app: &str) -> Result<Self> {
        for (hint, value) in [
            (SDL_HINT_VIDEO_DRIVER, DUMMY_VIDEO),
            (SDL_HINT_AUDIO_DRIVER, DUMMY_AUDIO),
            (SDL_HINT_RENDER_DRIVER, SOFTWARE_RENDERER),
        ] {
            // SAFETY: both are valid NUL-terminated strings, and SDL copies the value.
            if !unsafe { SDL_SetHintWithPriority(hint, value.as_ptr(), SDL_HINT_OVERRIDE) } {
                return Err(sdl_error());
            }
        }
        Self::start(app, true)
    }

    /// Opens a resizable window that shows a picture of `width` by `height` pixels, as
    /// `display` says: each pixel `display.scale` window units across and down to begin
    /// with, or fewer when the window would not fit the desktop, and filling the screen
    /// without a border at the desktop's resolution when `display.full_screen` is set.
    ///
    /// However the window is resized, the picture keeps its shape, centred with black bars
    /// beside or above and below it, and scaled by `display.scaling`.
    ///
    /// # Errors
    ///
    /// [`Error::Nul`] when `title` holds a NUL byte, [`Error::WindowSize`] for a size of 0 or
    /// one too large for SDL, and SDL's error when it cannot make the window, its renderer or
    /// its texture.
    pub fn open_window(&self, title: &str, width: u32, height: u32, display: Display) -> Result<Window> {
        Window::new(self.context.clone(), title, (width, height), display)
    }

    /// Opens the default playback device, which starts playing what is queued on it at
    /// once.
    ///
    /// # Errors
    ///
    /// [`Error::NoSoundDevice`] when no audio driver starts or the device does not open, and
    /// SDL's error when the device does not start playing. [`audio_drivers`] says what SDL
    /// had to try.
    pub fn open_speaker(&self) -> Result<Speaker> {
        Speaker::open(self.context.clone())
    }

    /// The next pending event, or `None` when the queue is empty.
    pub fn poll_event(&mut self) -> Option<Event> {
        let mut raw = SDL_Event::default();
        // SAFETY: `raw` is a valid, writable SDL_Event.
        if unsafe { SDL_PollEvent(&raw mut raw) } {
            Some(Event::from_sdl(&raw))
        } else {
            None
        }
    }

    /// Waits until an event is pending or `timeout` has passed, whichever comes first. The
    /// event stays in the queue for [`Platform::poll_event`]. A part of a millisecond counts
    /// as a whole one.
    pub fn wait(&mut self, timeout: Duration) {
        let part = !timeout
            .subsec_nanos()
            .is_multiple_of(NANOSECONDS_IN_A_MILLISECOND);
        let whole = timeout.as_millis() + u128::from(part);
        let milliseconds = i32::try_from(whole).unwrap_or(i32::MAX);
        // SAFETY: SDL allows a null event, which leaves the event it waited for in the queue.
        unsafe { SDL_WaitEventTimeout(std::ptr::null_mut(), milliseconds) };
    }
}
