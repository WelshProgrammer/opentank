//! The system's message boxes and its dialog for choosing a file.

use std::ffi::{CString, c_char, c_int, c_void};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use sdl3_sys::dialog::{SDL_DialogFileFilter, SDL_ShowOpenFileDialog};
use sdl3_sys::events::SDL_PumpEvents;
use sdl3_sys::messagebox::{
    SDL_MESSAGEBOX_BUTTON_ESCAPEKEY_DEFAULT, SDL_MESSAGEBOX_BUTTON_RETURNKEY_DEFAULT,
    SDL_MESSAGEBOX_BUTTONS_LEFT_TO_RIGHT, SDL_MESSAGEBOX_ERROR, SDL_MESSAGEBOX_INFORMATION,
    SDL_MessageBoxButtonData, SDL_MessageBoxButtonFlags, SDL_MessageBoxData, SDL_ShowMessageBox,
    SDL_ShowSimpleMessageBox,
};

use crate::c_text::{CText, read_c_text};
use crate::{Error, Platform, Result, sdl_error};

/// How long the wait for a file dialog sleeps between looks at its answer.
const DIALOG_POLL: Duration = Duration::from_millis(20);

/// The most bytes of a chosen path read, its NUL included: three times the 32,768 UTF-16
/// units of a Windows long path, as SDL hands paths over in UTF-8, and far above Linux's
/// 4,096. A path with no NUL in this many bytes is [`Error::PathLength`].
const PATH_LIMIT: usize = 98_304;

/// A kind of file a file dialog offers: its name and its extensions without dots, separated
/// by `;`, or `*` for every file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileFilter<'a> {
    /// What the kind is called.
    pub name: &'a str,
    /// The extensions, as `mds;cue`.
    pub pattern: &'a str,
}

/// What a file dialog's callback hands back: the path chosen, none, or an error.
type Chosen = Option<Result<Option<PathBuf>>>;

/// `text` as a C string.
fn c_string(text: &str) -> Result<CString> {
    CString::new(text).map_err(|_| Error::Nul(text.to_owned()))
}

impl Platform {
    /// Shows a message box with `title`, `message` and a button for each of `buttons`, left
    /// to right, and waits for one to be pressed. Return presses the first and Escape the
    /// last. Gives the index of the button pressed, or `None` when the box was closed
    /// without one.
    ///
    /// # Errors
    ///
    /// [`Error::Nul`] when a text holds a NUL byte, and SDL's error when the box cannot be
    /// shown.
    pub fn ask(&self, title: &str, message: &str, buttons: &[&str]) -> Result<Option<usize>> {
        let title = c_string(title)?;
        let message = c_string(message)?;
        let labels = buttons
            .iter()
            .map(|label| c_string(label))
            .collect::<Result<Vec<_>>>()?;
        let last = labels.len().saturating_sub(1);
        let data = labels
            .iter()
            .enumerate()
            .map(|(index, label)| {
                let mut flags = SDL_MessageBoxButtonFlags::default();
                if index == 0 {
                    flags |= SDL_MESSAGEBOX_BUTTON_RETURNKEY_DEFAULT;
                }
                if index == last {
                    flags |= SDL_MESSAGEBOX_BUTTON_ESCAPEKEY_DEFAULT;
                }
                let id = c_int::try_from(index).map_err(|_| Error::Sdl("too many buttons".to_owned()))?;
                Ok(SDL_MessageBoxButtonData {
                    flags,
                    buttonID: id,
                    text: label.as_ptr(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let count = c_int::try_from(data.len()).map_err(|_| Error::Sdl("too many buttons".to_owned()))?;
        let box_data = SDL_MessageBoxData {
            flags: SDL_MESSAGEBOX_INFORMATION | SDL_MESSAGEBOX_BUTTONS_LEFT_TO_RIGHT,
            window: std::ptr::null_mut(),
            title: title.as_ptr(),
            message: message.as_ptr(),
            numbuttons: count,
            buttons: data.as_ptr(),
            colorScheme: std::ptr::null(),
        };
        let mut pressed: c_int = -1;
        // SAFETY: every pointer in `box_data` points into a string or a slice that outlives
        // the call, and `pressed` is a valid output.
        if !unsafe { SDL_ShowMessageBox(&raw const box_data, &raw mut pressed) } {
            return Err(sdl_error());
        }
        Ok(usize::try_from(pressed).ok())
    }

    /// Shows a message box with an error's `title` and `message` and an OK button, and
    /// waits for it to be closed.
    ///
    /// # Errors
    ///
    /// [`Error::Nul`] when a text holds a NUL byte, and SDL's error when the box cannot be
    /// shown.
    pub fn show_error(&self, title: &str, message: &str) -> Result<()> {
        let title = c_string(title)?;
        let message = c_string(message)?;
        // SAFETY: both strings are valid and NUL-terminated, and no window is named.
        let shown = unsafe {
            SDL_ShowSimpleMessageBox(
                SDL_MESSAGEBOX_ERROR,
                title.as_ptr(),
                message.as_ptr(),
                std::ptr::null_mut(),
            )
        };
        if shown { Ok(()) } else { Err(sdl_error()) }
    }

    /// Shows the system's dialog for choosing one file to open, offering the kinds in
    /// `filters`, and waits for the player to choose or cancel. `None` when they cancel.
    ///
    /// # Errors
    ///
    /// [`Error::Nul`] when a filter holds a NUL byte, SDL's error when no dialog can be
    /// shown, as on a Linux desktop with neither the desktop portal nor `zenity`, and
    /// [`Error::PathLength`] when the path chosen is longer than any real path.
    pub fn choose_file(&mut self, filters: &[FileFilter<'_>]) -> Result<Option<PathBuf>> {
        let texts = filters
            .iter()
            .map(|filter| Ok((c_string(filter.name)?, c_string(filter.pattern)?)))
            .collect::<Result<Vec<_>>>()?;
        let raw: Vec<SDL_DialogFileFilter> = texts
            .iter()
            .map(|(name, pattern)| SDL_DialogFileFilter {
                name: name.as_ptr(),
                pattern: pattern.as_ptr(),
            })
            .collect();
        let count = c_int::try_from(raw.len()).map_err(|_| Error::Sdl("too many file filters".to_owned()))?;
        let chosen: Arc<Mutex<Chosen>> = Arc::new(Mutex::new(None));
        let userdata = Arc::into_raw(Arc::clone(&chosen)).cast_mut().cast::<c_void>();
        // SAFETY: the filters and their strings live until the callback has run, as the loop
        // below waits for it, and `userdata` is one count of `chosen`, which the callback takes
        // back exactly once.
        unsafe {
            SDL_ShowOpenFileDialog(
                Some(on_chosen),
                userdata,
                std::ptr::null_mut(),
                raw.as_ptr(),
                count,
                std::ptr::null(),
                false,
            );
        }
        loop {
            let answer = chosen.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(answer) = answer {
                return answer;
            }
            // SAFETY: SDL is started while the platform lives, and this is its thread.
            unsafe { SDL_PumpEvents() };
            std::thread::sleep(DIALOG_POLL);
        }
    }
}

/// The file dialog's callback: stores what was chosen where [`Platform::choose_file`] waits
/// for it.
///
/// # Safety
///
/// `userdata` is a count of an `Arc<Mutex<Chosen>>` made by `Arc::into_raw`, and `files` is
/// null, or a list of C strings that ends in a null.
unsafe extern "C" fn on_chosen(userdata: *mut c_void, files: *const *const c_char, _filter: c_int) {
    // SAFETY: the caller hands back the count `choose_file` gave away.
    let chosen = unsafe { Arc::from_raw(userdata.cast_const().cast::<Mutex<Chosen>>()) };
    let answer = if files.is_null() {
        Err(sdl_error())
    } else {
        // SAFETY: `files` is a valid list, so its first entry can be read.
        let first = unsafe { *files };
        // SAFETY: an entry is null or a NUL-terminated string until the callback returns,
        // and the read copies it.
        match unsafe { read_c_text(first, PATH_LIMIT) } {
            CText::Null => Ok(None),
            path @ CText::Whole(_) => Ok(Some(PathBuf::from(path.lossy()))),
            CText::Cut(_) => Err(Error::PathLength(PATH_LIMIT)),
        }
    };
    *chosen.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
}
