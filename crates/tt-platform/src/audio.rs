//! Sound: one stream of stereo frames to the default playback device.

use std::ffi::c_int;
use std::ptr::{self, NonNull};
use std::rc::Rc;

use sdl3_sys::audio::{
    SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, SDL_AUDIO_S16, SDL_AudioSpec, SDL_AudioStream, SDL_ClearAudioStream,
    SDL_DestroyAudioStream, SDL_GetAudioDriver, SDL_GetAudioStreamQueued, SDL_GetCurrentAudioDriver,
    SDL_GetNumAudioDrivers, SDL_OpenAudioDeviceStream, SDL_PutAudioStreamData, SDL_ResumeAudioStreamDevice,
};
use sdl3_sys::init::{SDL_INIT_AUDIO, SDL_InitSubSystem, SDL_QuitSubSystem};

use crate::c_text::read_c_text;
use crate::{Context, Error, Result, sdl_error};

/// The most bytes of an audio driver's name read, its NUL included. SDL's names are a word,
/// as `pipewire`; one with no NUL in this many bytes is left out.
const DRIVER_NAME_LIMIT: usize = 64;

/// One frame of sound: a left and a right sample.
pub type Frame = [i16; Speaker::CHANNELS];

/// The audio drivers this build of SDL has, by name, in the order SDL tries them: `pipewire`,
/// `alsa` or `wasapi`, say. `dummy` and `disk` play to no device and are used only when named
/// in `SDL_AUDIODRIVER`. The list is fixed when SDL is built, so SDL need not be started.
#[must_use]
pub fn audio_drivers() -> Vec<String> {
    // SAFETY: a plain call that counts a table built into SDL.
    let count = unsafe { SDL_GetNumAudioDrivers() };
    (0..count)
        .filter_map(|index| {
            // SAFETY: a plain call; an index out of range gives null.
            let name = unsafe { SDL_GetAudioDriver(index) };
            // SAFETY: a name SDL gives is null or a NUL-terminated string in its static table.
            unsafe { read_c_text(name, DRIVER_NAME_LIMIT) }.whole()
        })
        .collect()
}

/// SDL's last failure, as the playback device not opening.
fn no_device() -> Error {
    match sdl_error() {
        Error::Sdl(message) => Error::NoSoundDevice(message),
        other => other,
    }
}

/// SDL's audio subsystem, shut down when dropped.
#[derive(Debug)]
struct Subsystem;

impl Drop for Subsystem {
    fn drop(&mut self) {
        // SAFETY: the subsystem was started by the matching SDL_InitSubSystem, and the
        // stream that used it has been destroyed before it.
        unsafe { SDL_QuitSubSystem(SDL_INIT_AUDIO) };
    }
}

/// An SDL audio stream bound to a playback device, destroyed and unbound when dropped.
#[derive(Debug)]
struct StreamHandle(NonNull<SDL_AudioStream>);

impl Drop for StreamHandle {
    fn drop(&mut self) {
        // SAFETY: this handle owns the stream, which also closes the device opened with it.
        unsafe { SDL_DestroyAudioStream(self.0.as_ptr()) };
    }
}

/// The default playback device, which plays the frames queued on it at
/// [`Speaker::RATE`] frames a second.
///
/// The fields drop in order: the stream, then the audio subsystem, then SDL itself once
/// nothing else holds it.
#[derive(Debug)]
pub struct Speaker {
    stream: StreamHandle,
    _subsystem: Subsystem,
    _context: Rc<Context>,
}

impl Speaker {
    /// Frames played a second.
    pub const RATE: u32 = 44_100;

    /// Samples in a frame: left, then right.
    pub const CHANNELS: usize = 2;

    /// Bytes in a frame.
    const FRAME_BYTES: usize = Self::CHANNELS * size_of::<i16>();

    pub(crate) fn open(context: Rc<Context>) -> Result<Self> {
        // SAFETY: a plain call with a valid flag.
        if !unsafe { SDL_InitSubSystem(SDL_INIT_AUDIO) } {
            return Err(no_device());
        }
        let subsystem = Subsystem;
        let spec = SDL_AudioSpec {
            format: SDL_AUDIO_S16,
            channels: c_int::try_from(Self::CHANNELS).unwrap_or(c_int::MAX),
            freq: c_int::try_from(Self::RATE).unwrap_or(c_int::MAX),
        };
        // SAFETY: `spec` is valid for the call, and with no callback SDL keeps no pointer
        // of this crate's.
        let raw = unsafe {
            SDL_OpenAudioDeviceStream(
                SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK,
                &raw const spec,
                None,
                ptr::null_mut(),
            )
        };
        let stream = StreamHandle(NonNull::new(raw).ok_or_else(no_device)?);
        // SAFETY: the stream is alive and bound to the device opened with it.
        if !unsafe { SDL_ResumeAudioStreamDevice(stream.0.as_ptr()) } {
            return Err(sdl_error());
        }
        Ok(Self {
            stream,
            _subsystem: subsystem,
            _context: context,
        })
    }

    /// The name of the audio driver playing to the device, as [`audio_drivers`] gives it, or
    /// `None` when SDL names none.
    #[must_use]
    pub fn driver(&self) -> Option<String> {
        // SAFETY: a plain call; the subsystem this speaker holds is up.
        let name = unsafe { SDL_GetCurrentAudioDriver() };
        // SAFETY: a name SDL gives is null or a NUL-terminated string in its static table.
        unsafe { read_c_text(name, DRIVER_NAME_LIMIT) }.whole()
    }

    /// How many frames are queued and not yet played.
    ///
    /// # Errors
    ///
    /// SDL's error when it cannot say.
    pub fn queued(&self) -> Result<usize> {
        // SAFETY: the stream is alive.
        let bytes = unsafe { SDL_GetAudioStreamQueued(self.stream.0.as_ptr()) };
        let bytes = usize::try_from(bytes).map_err(|_| sdl_error())?;
        Ok(bytes / Self::FRAME_BYTES)
    }

    /// Queues `frames` to be played after those already queued. SDL copies them.
    ///
    /// # Errors
    ///
    /// [`Error::SoundSize`] for more frames than SDL can count in one call, and SDL's
    /// error when it cannot take them.
    pub fn queue(&mut self, frames: &[Frame]) -> Result<()> {
        let samples = frames.as_flattened();
        let bytes = c_int::try_from(size_of_val(samples)).map_err(|_| Error::SoundSize(frames.len()))?;
        // SAFETY: the pointer and the length describe `samples`, which outlives the call,
        // and SDL copies the bytes before it returns.
        if unsafe { SDL_PutAudioStreamData(self.stream.0.as_ptr(), samples.as_ptr().cast(), bytes) } {
            Ok(())
        } else {
            Err(sdl_error())
        }
    }

    /// Drops every frame queued and not yet played.
    ///
    /// # Errors
    ///
    /// SDL's error when it cannot.
    pub fn clear(&mut self) -> Result<()> {
        // SAFETY: the stream is alive.
        if unsafe { SDL_ClearAudioStream(self.stream.0.as_ptr()) } {
            Ok(())
        } else {
            Err(sdl_error())
        }
    }
}
