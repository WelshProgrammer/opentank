//! The window: SDL's own renderer and one texture that every frame is copied to.

use std::ffi::CString;
use std::ptr::{self, NonNull};
use std::rc::Rc;

use sdl3_sys::keyboard::SDL_GetModState;
use sdl3_sys::keycode::SDL_KMOD_ALT;
use sdl3_sys::mouse::{
    SDL_CursorVisible, SDL_HideCursor, SDL_SetWindowRelativeMouseMode, SDL_ShowCursor, SDL_WarpMouseInWindow,
};
use sdl3_sys::pixels::{
    SDL_ALPHA_OPAQUE, SDL_PIXELFORMAT_RGB24, SDL_PIXELFORMAT_RGBA32, SDL_PIXELFORMAT_RGBX32,
};
use sdl3_sys::rect::{SDL_FRect, SDL_Rect};
use sdl3_sys::render::{
    SDL_CreateRenderer, SDL_CreateTexture, SDL_DestroyRenderer, SDL_DestroyTexture,
    SDL_GetCurrentRenderOutputSize, SDL_RenderClear, SDL_RenderPresent, SDL_RenderReadPixels,
    SDL_RenderTexture, SDL_Renderer, SDL_SetRenderDrawColor, SDL_SetRenderVSync, SDL_SetTextureScaleMode,
    SDL_TEXTUREACCESS_STREAMING, SDL_Texture, SDL_UpdateTexture,
};
use sdl3_sys::surface::{
    SDL_ConvertSurface, SDL_CreateSurfaceFrom, SDL_DestroySurface, SDL_SCALEMODE_LINEAR,
    SDL_SCALEMODE_NEAREST, SDL_ScaleMode, SDL_Surface,
};
use sdl3_sys::video::{
    SDL_CreateWindow, SDL_DestroyWindow, SDL_GetDisplayUsableBounds, SDL_GetPrimaryDisplay,
    SDL_GetWindowSize, SDL_SetWindowFullscreen, SDL_SetWindowIcon, SDL_SetWindowSize, SDL_SetWindowTitle,
    SDL_WINDOW_FULLSCREEN, SDL_WINDOW_HIGH_PIXEL_DENSITY, SDL_WINDOW_RESIZABLE, SDL_Window,
};

use crate::fit::{Display, Fit, Scaling, fitting_scale};
use crate::frame::{self, PIXEL_BYTES, Palette};
use crate::{Context, Error, Result, sdl_error};

/// Bytes a pixel of a [`Snapshot`] takes: red, green and blue.
const SNAPSHOT_BYTES: usize = 3;

/// Bytes a pixel of an icon takes: red, green, blue and opacity.
const ICON_BYTES: usize = 4;

/// An SDL window, destroyed when dropped.
#[derive(Debug)]
struct WindowHandle(NonNull<SDL_Window>);

impl Drop for WindowHandle {
    fn drop(&mut self) {
        // SAFETY: this handle owns the window, and its renderer has been destroyed before it.
        unsafe { SDL_DestroyWindow(self.0.as_ptr()) };
    }
}

/// An SDL renderer, destroyed when dropped.
#[derive(Debug)]
struct RendererHandle(NonNull<SDL_Renderer>);

impl Drop for RendererHandle {
    fn drop(&mut self) {
        // SAFETY: this handle owns the renderer, and its texture has been destroyed before it.
        unsafe { SDL_DestroyRenderer(self.0.as_ptr()) };
    }
}

/// An SDL texture, destroyed when dropped.
#[derive(Debug)]
struct TextureHandle(NonNull<SDL_Texture>);

impl Drop for TextureHandle {
    fn drop(&mut self) {
        // SAFETY: this handle owns the texture, and its renderer is still alive.
        unsafe { SDL_DestroyTexture(self.0.as_ptr()) };
    }
}

/// An SDL surface, destroyed when dropped.
struct SurfaceHandle(NonNull<SDL_Surface>);

impl Drop for SurfaceHandle {
    fn drop(&mut self) {
        // SAFETY: this handle owns the surface.
        unsafe { SDL_DestroySurface(self.0.as_ptr()) };
    }
}

/// What a window shows, bars included: rows of red, green and blue bytes from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Pixels in a row.
    pub width: usize,
    /// Rows.
    pub height: usize,
    /// Three bytes a pixel.
    pub rgb: Vec<u8>,
}

/// A window that shows one picture of palette indices at a time, placed in its output as
/// [`Fit`] says. Its size is its scale times the size it opened with; the picture it shows
/// may change size ([`Window::set_picture_size`]).
///
/// The fields are dropped in the order they are declared, which is the order SDL wants its
/// objects destroyed in.
#[derive(Debug)]
pub struct Window {
    texture: TextureHandle,
    renderer: RendererHandle,
    handle: WindowHandle,
    pixels: Vec<u8>,
    pitch: i32,
    picture: (u32, u32),
    base: (u32, u32),
    scale: u32,
    scaling: Scaling,
    full_screen: bool,
    context: Rc<Context>,
}

/// The size of the primary display's area that windows may take, in window units, or `None`
/// when SDL cannot say.
fn desktop_room() -> Option<(u32, u32)> {
    let mut bounds = SDL_Rect::default();
    // SAFETY: SDL is started, and `bounds` is a valid output.
    let found = unsafe { SDL_GetDisplayUsableBounds(SDL_GetPrimaryDisplay(), &raw mut bounds) };
    found
        .then(|| Some((u32::try_from(bounds.w).ok()?, u32::try_from(bounds.h).ok()?)))
        .flatten()
}

/// The texture's filtering for `scaling`.
fn scale_mode(scaling: Scaling) -> SDL_ScaleMode {
    match scaling {
        Scaling::Integer => SDL_SCALEMODE_NEAREST,
        Scaling::Smooth => SDL_SCALEMODE_LINEAR,
    }
}

impl Window {
    pub(crate) fn new(
        context: Rc<Context>,
        title: &str,
        (width, height): (u32, u32),
        display: Display,
    ) -> Result<Self> {
        let scale = match desktop_room() {
            Some(room) if display.scale > 0 => fitting_scale(display.scale, (width, height), room),
            _ => display.scale,
        };
        let bad_size = || Error::WindowSize { width, height, scale };
        let side = |pixels: u32| {
            let units = i32::try_from(pixels.checked_mul(scale)?).ok()?;
            let sides = (units, i32::try_from(pixels).ok()?, usize::try_from(pixels).ok()?);
            (units > 0).then_some(sides)
        };
        let (window_width, picture_width, columns) = side(width).ok_or_else(bad_size)?;
        let (window_height, picture_height, rows) = side(height).ok_or_else(bad_size)?;
        let row_bytes = columns.checked_mul(PIXEL_BYTES).ok_or_else(bad_size)?;
        let bytes = row_bytes.checked_mul(rows).ok_or_else(bad_size)?;
        let pitch = i32::try_from(row_bytes).map_err(|_| bad_size())?;
        let title = CString::new(title).map_err(|_| Error::Nul(title.to_owned()))?;

        let mut flags = SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY;
        if display.full_screen {
            flags |= SDL_WINDOW_FULLSCREEN;
        }
        // SAFETY: the title is a valid NUL-terminated string, and SDL is started while `context`
        // lives.
        let window = unsafe { SDL_CreateWindow(title.as_ptr(), window_width, window_height, flags) };
        let window = WindowHandle(NonNull::new(window).ok_or_else(sdl_error)?);
        // SAFETY: `window` is a live window, and a null name lets SDL pick the renderer.
        let renderer = unsafe { SDL_CreateRenderer(window.0.as_ptr(), ptr::null()) };
        let renderer = RendererHandle(NonNull::new(renderer).ok_or_else(sdl_error)?);
        // SAFETY: `renderer` is a live renderer and the size is positive.
        let texture = unsafe {
            SDL_CreateTexture(
                renderer.0.as_ptr(),
                SDL_PIXELFORMAT_RGBX32,
                SDL_TEXTUREACCESS_STREAMING,
                picture_width,
                picture_height,
            )
        };
        let texture = TextureHandle(NonNull::new(texture).ok_or_else(sdl_error)?);
        // SAFETY: `texture` is a live texture.
        if !unsafe { SDL_SetTextureScaleMode(texture.0.as_ptr(), scale_mode(display.scaling)) } {
            return Err(sdl_error());
        }
        Ok(Self {
            texture,
            renderer,
            handle: window,
            pixels: vec![0; bytes],
            pitch,
            picture: (width, height),
            base: (width, height),
            scale,
            scaling: display.scaling,
            full_screen: display.full_screen,
            context,
        })
    }

    /// How many window units a pixel of the size the window opened with takes across and
    /// down: the scale asked for, or the largest below it at which the window fits the
    /// desktop.
    #[must_use]
    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// Gives the window the title `title`.
    ///
    /// # Errors
    ///
    /// [`Error::Nul`] when `title` holds a NUL byte, and SDL's error when it cannot.
    pub fn set_title(&mut self, title: &str) -> Result<()> {
        let title = CString::new(title).map_err(|_| Error::Nul(title.to_owned()))?;
        // SAFETY: `handle` is a live window, and SDL copies the title.
        if unsafe { SDL_SetWindowTitle(self.handle.0.as_ptr(), title.as_ptr()) } {
            Ok(())
        } else {
            Err(sdl_error())
        }
    }

    /// Gives the window the icon `rgba`, `width` by `height` pixels of four bytes each, red,
    /// green, blue and opacity, in rows from the top. The desktop shows it in the window's
    /// frame and its task bar, where the system lets a program set one.
    ///
    /// # Errors
    ///
    /// [`Error::FrameSize`] when `rgba` is not four bytes for each pixel,
    /// [`Error::WindowSize`] for a size SDL cannot count, and SDL's error when the video
    /// driver takes no icons, as Wayland's does without the icon protocol and the dummy
    /// driver always.
    pub fn set_icon(&mut self, width: u32, height: u32, rgba: &[u8]) -> Result<()> {
        let bad_size = || Error::WindowSize {
            width,
            height,
            scale: 1,
        };
        let row_bytes = usize::try_from(width)
            .ok()
            .and_then(|width| width.checked_mul(ICON_BYTES))
            .ok_or_else(bad_size)?;
        let expected = usize::try_from(height)
            .ok()
            .and_then(|height| row_bytes.checked_mul(height))
            .ok_or_else(bad_size)?;
        if rgba.len() != expected {
            return Err(Error::FrameSize {
                expected,
                actual: rgba.len(),
            });
        }
        let (Ok(across), Ok(down), Ok(pitch)) = (
            i32::try_from(width),
            i32::try_from(height),
            i32::try_from(row_bytes),
        ) else {
            return Err(bad_size());
        };
        let mut pixels = rgba.to_vec();
        // SAFETY: `pixels` holds `down` rows of `pitch` bytes and outlives the surface, which is
        // destroyed below.
        let surface = unsafe {
            SDL_CreateSurfaceFrom(
                across,
                down,
                SDL_PIXELFORMAT_RGBA32,
                pixels.as_mut_ptr().cast(),
                pitch,
            )
        };
        let surface = SurfaceHandle(NonNull::new(surface).ok_or_else(sdl_error)?);
        // SAFETY: `handle` is a live window and `surface` a live surface, which SDL copies.
        let set = unsafe { SDL_SetWindowIcon(self.handle.0.as_ptr(), surface.0.as_ptr()) };
        drop(surface);
        if set { Ok(()) } else { Err(sdl_error()) }
    }

    /// Whether the window fills the screen.
    #[must_use]
    pub fn is_full_screen(&self) -> bool {
        self.full_screen
    }

    /// Makes the window fill the screen without a border at the desktop's resolution, or
    /// gives it back its size in a window.
    ///
    /// # Errors
    ///
    /// SDL's error when it cannot.
    pub fn set_full_screen(&mut self, on: bool) -> Result<()> {
        // SAFETY: `handle` is a live window.
        if !unsafe { SDL_SetWindowFullscreen(self.handle.0.as_ptr(), on) } {
            return Err(sdl_error());
        }
        self.full_screen = on;
        if on { Ok(()) } else { self.resize() }
    }

    /// The largest scale at which the window fits the desktop, or `None` when SDL cannot
    /// say how large the desktop is.
    #[must_use]
    pub fn largest_scale(&self) -> Option<u32> {
        desktop_room().map(|room| fitting_scale(u32::MAX, self.base, room))
    }

    /// Makes the window `scale` times the size it opened with across and down, or the largest
    /// scale below it at which it fits the desktop, and gives the scale taken. Filling the
    /// screen, the window keeps the scale for when it leaves the full screen.
    ///
    /// # Errors
    ///
    /// [`Error::WindowSize`] for a scale of 0 or a size SDL cannot count, and SDL's error
    /// when it cannot resize the window.
    pub fn set_scale(&mut self, scale: u32) -> Result<u32> {
        let (width, height) = self.base;
        if scale == 0 {
            return Err(Error::WindowSize { width, height, scale });
        }
        self.scale = desktop_room().map_or(scale, |room| fitting_scale(scale, self.base, room));
        if self.full_screen {
            Ok(self.scale)
        } else {
            self.resize().map(|()| self.scale)
        }
    }

    /// Asks for the window's size at its scale.
    fn resize(&mut self) -> Result<()> {
        let (width, height) = self.base;
        let side = |pixels: u32| i32::try_from(pixels.checked_mul(self.scale)?).ok();
        let (Some(across), Some(down)) = (side(width), side(height)) else {
            return Err(Error::WindowSize {
                width,
                height,
                scale: self.scale,
            });
        };
        // SAFETY: `handle` is a live window and both sides are positive.
        if unsafe { SDL_SetWindowSize(self.handle.0.as_ptr(), across, down) } {
            Ok(())
        } else {
            Err(sdl_error())
        }
    }

    /// How the picture is scaled to the window.
    #[must_use]
    pub fn scaling(&self) -> Scaling {
        self.scaling
    }

    /// Scales the picture by `scaling` from the next time it is drawn.
    ///
    /// # Errors
    ///
    /// SDL's error when it cannot change the texture's filtering.
    pub fn set_scaling(&mut self, scaling: Scaling) -> Result<()> {
        // SAFETY: `texture` is a live texture.
        if unsafe { SDL_SetTextureScaleMode(self.texture.0.as_ptr(), scale_mode(scaling)) } {
            self.scaling = scaling;
            Ok(())
        } else {
            Err(sdl_error())
        }
    }

    /// Whether either Alt key is held, as the keyboard's state stands.
    #[must_use]
    pub fn alt_held(&self) -> bool {
        // SAFETY: SDL is started while a window lives.
        let held = unsafe { SDL_GetModState() };
        held.0 & SDL_KMOD_ALT.0 != 0
    }

    /// The size of the picture the window shows, in its own pixels.
    #[must_use]
    pub fn picture_size(&self) -> (u32, u32) {
        self.picture
    }

    /// Makes the picture `width` by `height` pixels from the next one shown, with the
    /// window's size, scaling and fit kept. The picture held is cleared to index 0.
    ///
    /// # Errors
    ///
    /// [`Error::WindowSize`] for a size of 0 or one SDL cannot count, and SDL's error when
    /// it cannot make the texture.
    pub fn set_picture_size(&mut self, width: u32, height: u32) -> Result<()> {
        if (width, height) == self.picture {
            return Ok(());
        }
        let bad_size = || Error::WindowSize {
            width,
            height,
            scale: 1,
        };
        let side = |pixels: u32| {
            let sides = (i32::try_from(pixels).ok()?, usize::try_from(pixels).ok()?);
            (pixels > 0).then_some(sides)
        };
        let (texture_width, columns) = side(width).ok_or_else(bad_size)?;
        let (texture_height, rows) = side(height).ok_or_else(bad_size)?;
        let row_bytes = columns.checked_mul(PIXEL_BYTES).ok_or_else(bad_size)?;
        let bytes = row_bytes.checked_mul(rows).ok_or_else(bad_size)?;
        let pitch = i32::try_from(row_bytes).map_err(|_| bad_size())?;
        // SAFETY: `renderer` is a live renderer and the size is positive.
        let texture = unsafe {
            SDL_CreateTexture(
                self.renderer.0.as_ptr(),
                SDL_PIXELFORMAT_RGBX32,
                SDL_TEXTUREACCESS_STREAMING,
                texture_width,
                texture_height,
            )
        };
        let texture = TextureHandle(NonNull::new(texture).ok_or_else(sdl_error)?);
        // SAFETY: `texture` is a live texture.
        if !unsafe { SDL_SetTextureScaleMode(texture.0.as_ptr(), scale_mode(self.scaling)) } {
            return Err(sdl_error());
        }
        self.texture = texture;
        self.pixels.clear();
        self.pixels.resize(bytes, 0);
        self.pitch = pitch;
        self.picture = (width, height);
        Ok(())
    }

    /// The size of the window's output in its own pixels, which the window's size times
    /// the display's density gives, or `None` when SDL cannot say.
    #[must_use]
    pub fn output_size(&self) -> Option<(u32, u32)> {
        let (mut width, mut height) = (0, 0);
        // SAFETY: `renderer` is a live renderer and both outputs are valid.
        let found = unsafe {
            SDL_GetCurrentRenderOutputSize(self.renderer.0.as_ptr(), &raw mut width, &raw mut height)
        };
        found
            .then(|| Some((u32::try_from(width).ok()?, u32::try_from(height).ok()?)))
            .flatten()
    }

    /// The place of the picture in the window's output as it is now, or `None` when SDL
    /// cannot give the output's size.
    #[must_use]
    pub fn fit(&self) -> Option<Fit> {
        self.output_size()
            .map(|output| Fit::of(output, self.picture, self.scaling))
    }

    /// Output pixels to a window unit, across and down, or `None` when SDL cannot say.
    #[expect(
        clippy::cast_precision_loss,
        reason = "window sizes are far below 2 to the 24"
    )]
    fn density(&self) -> Option<(f32, f32)> {
        let (mut width, mut height) = (0, 0);
        // SAFETY: `handle` is a live window and both outputs are valid.
        let found = unsafe { SDL_GetWindowSize(self.handle.0.as_ptr(), &raw mut width, &raw mut height) };
        let (mut pixels_across, mut pixels_down) = (0, 0);
        // SAFETY: `renderer` is a live renderer and both outputs are valid.
        let measured = unsafe {
            SDL_GetCurrentRenderOutputSize(
                self.renderer.0.as_ptr(),
                &raw mut pixels_across,
                &raw mut pixels_down,
            )
        };
        (found && measured && width > 0 && height > 0).then(|| {
            (
                pixels_across as f32 / width as f32,
                pixels_down as f32 / height as f32,
            )
        })
    }

    /// Asks for each frame to wait for the display's refresh, or stops waiting for it. On a
    /// window of a [`Platform::headless`](crate::Platform::headless) platform it does
    /// nothing and frames never wait, since SDL would sleep through each one to imitate a
    /// display that is not there.
    ///
    /// # Errors
    ///
    /// SDL's error when the renderer cannot do so.
    pub fn set_vsync(&mut self, on: bool) -> Result<()> {
        if self.context.headless {
            return Ok(());
        }
        // SAFETY: `renderer` is a live renderer.
        if unsafe { SDL_SetRenderVSync(self.renderer.0.as_ptr(), i32::from(on)) } {
            Ok(())
        } else {
            Err(sdl_error())
        }
    }

    /// Takes the mouse for the window, or gives it back. While the window has it and is the
    /// one typed into, the cursor is hidden and held inside the window, and the mouse's
    /// movement arrives as [`Event::MouseMoved`](crate::Event::MouseMoved) however far it
    /// goes.
    ///
    /// # Errors
    ///
    /// SDL's error when the mouse cannot be taken, as with no mouse at all.
    pub fn grab_mouse(&mut self, on: bool) -> Result<()> {
        // SAFETY: `handle` is a live window.
        if unsafe { SDL_SetWindowRelativeMouseMode(self.handle.0.as_ptr(), on) } {
            Ok(())
        } else {
            Err(sdl_error())
        }
    }

    /// Shows the system's cursor over the window, or hides it.
    ///
    /// # Errors
    ///
    /// SDL's error when it cannot.
    pub fn show_cursor(&mut self, on: bool) -> Result<()> {
        // SAFETY: SDL is initialised while a window lives.
        let done = unsafe { if on { SDL_ShowCursor() } else { SDL_HideCursor() } };
        if done { Ok(()) } else { Err(sdl_error()) }
    }

    /// Whether the system's cursor is shown.
    #[must_use]
    pub fn is_cursor_shown(&self) -> bool {
        // SAFETY: SDL is initialised while a window lives.
        unsafe { SDL_CursorVisible() }
    }

    /// The point of the picture, in its own pixels, that the point (`x`, `y`) of the window
    /// shows, through the bars and the scale, or `None` when SDL cannot say.
    #[must_use]
    pub fn picture_point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (across, down) = self.density()?;
        Some(self.fit()?.picture_point((x * across, y * down)))
    }

    /// Puts the cursor on the point (`x`, `y`) of the picture, in its own pixels.
    ///
    /// # Errors
    ///
    /// SDL's error when it cannot find the point in the window.
    pub fn warp_mouse(&mut self, x: f32, y: f32) -> Result<()> {
        let ((across, down), fit) = self.density().zip(self.fit()).ok_or_else(sdl_error)?;
        let (output_x, output_y) = fit.output_point((x, y));
        // SAFETY: `handle` is a live window.
        unsafe { SDL_WarpMouseInWindow(self.handle.0.as_ptr(), output_x / across, output_y / down) };
        Ok(())
    }

    /// Makes `indices` the picture, each index drawn in its colour of `palette`, and shows it.
    /// The indices are in rows from the top.
    ///
    /// # Errors
    ///
    /// [`Error::FrameSize`] when `indices` is not one index for each pixel of the picture,
    /// and SDL's error when it cannot take the frame or show it.
    pub fn show(&mut self, indices: &[u8], palette: &Palette) -> Result<()> {
        let expected = self.pixels.len() / PIXEL_BYTES;
        if indices.len() != expected {
            return Err(Error::FrameSize {
                expected,
                actual: indices.len(),
            });
        }
        frame::convert(indices, palette, &mut self.pixels);
        self.upload()
    }

    /// Makes `rgb` the picture, three bytes of red, green and blue a pixel in rows from the
    /// top, and shows it.
    ///
    /// # Errors
    ///
    /// [`Error::FrameSize`] when `rgb` is not three bytes for each pixel of the picture, and
    /// SDL's error when it cannot take the frame or show it.
    pub fn show_rgb(&mut self, rgb: &[u8]) -> Result<()> {
        let expected = self.pixels.len() / PIXEL_BYTES * 3;
        if rgb.len() != expected {
            return Err(Error::FrameSize {
                expected,
                actual: rgb.len(),
            });
        }
        frame::copy_rgb(rgb, &mut self.pixels);
        self.upload()
    }

    /// Copies the pixels to the texture and shows the picture.
    fn upload(&mut self) -> Result<()> {
        let (texture, pixels) = (self.texture.0.as_ptr(), self.pixels.as_ptr());
        // SAFETY: `texture` is live, and `pixels` holds every row of it at `pitch` bytes a row.
        // SDL copies the bytes before it returns.
        if !unsafe { SDL_UpdateTexture(texture, ptr::null(), pixels.cast(), self.pitch) } {
            return Err(sdl_error());
        }
        self.present()
    }

    /// Shows the picture again, as it has to be after [`crate::Event::Exposed`].
    ///
    /// # Errors
    ///
    /// SDL's error when it cannot draw or show the picture.
    pub fn present(&mut self) -> Result<()> {
        self.draw()?;
        // SAFETY: `renderer` is a live renderer.
        if unsafe { SDL_RenderPresent(self.renderer.0.as_ptr()) } {
            Ok(())
        } else {
            Err(sdl_error())
        }
    }

    /// What the window shows at the size it has now, in output pixels.
    ///
    /// # Errors
    ///
    /// SDL's error when it cannot draw the picture or read it back, and [`Error::Surface`] when
    /// what it read back has sizes that do not fit together.
    pub fn snapshot(&mut self) -> Result<Snapshot> {
        self.draw()?;
        // SAFETY: `renderer` is a live renderer, and a null rectangle reads all of its output.
        let read = unsafe { SDL_RenderReadPixels(self.renderer.0.as_ptr(), ptr::null()) };
        let read = SurfaceHandle(NonNull::new(read).ok_or_else(sdl_error)?);
        // SAFETY: `read` is a live surface, and SDL makes a new one from it.
        let rgb = unsafe { SDL_ConvertSurface(read.0.as_ptr(), SDL_PIXELFORMAT_RGB24) };
        let rgb = SurfaceHandle(NonNull::new(rgb).ok_or_else(sdl_error)?);
        // SAFETY: `rgb` is a live surface that nothing else writes to.
        let surface = unsafe { rgb.0.as_ref() };
        let odd = Error::Surface {
            width: surface.w,
            height: surface.h,
            pitch: surface.pitch,
        };
        let sizes = [surface.w, surface.h, surface.pitch].map(usize::try_from);
        let [Ok(width), Ok(height), Ok(pitch)] = sizes else {
            return Err(odd);
        };
        let row_bytes = width * SNAPSHOT_BYTES;
        if pitch < row_bytes || (surface.pixels.is_null() && row_bytes * height > 0) {
            return Err(odd);
        }
        let mut snapshot = Snapshot {
            width,
            height,
            rgb: Vec::with_capacity(row_bytes * height),
        };
        if row_bytes * height > 0 {
            // SAFETY: a surface of this format holds `height` rows of `pitch` bytes at `pixels`,
            // which is not null, and `rgb` keeps them alive until this function returns.
            let rows = unsafe { std::slice::from_raw_parts(surface.pixels.cast::<u8>(), pitch * height) };
            for row in rows.chunks_exact(pitch) {
                snapshot.rgb.extend_from_slice(&row[..row_bytes]);
            }
        }
        Ok(snapshot)
    }

    /// Draws black bars and the picture between them, ready to be shown or read back.
    fn draw(&mut self) -> Result<()> {
        let fit = self.fit().ok_or_else(sdl_error)?;
        let place = SDL_FRect {
            x: fit.x,
            y: fit.y,
            w: fit.width,
            h: fit.height,
        };
        let renderer = self.renderer.0.as_ptr();
        // SAFETY: `renderer` and `texture` are live, a null source means all of the texture,
        // and `place` is a valid rectangle.
        let drawn = unsafe {
            SDL_SetRenderDrawColor(renderer, 0, 0, 0, SDL_ALPHA_OPAQUE)
                && SDL_RenderClear(renderer)
                && SDL_RenderTexture(renderer, self.texture.0.as_ptr(), ptr::null(), &raw const place)
        };
        if drawn { Ok(()) } else { Err(sdl_error()) }
    }
}

#[cfg(test)]
mod tests {
    use sdl3_sys::render::{SDL_GetRenderVSync, SDL_RENDERER_VSYNC_DISABLED};

    use crate::{Display, Platform};

    #[test]
    fn a_window_of_a_headless_platform_never_waits_for_a_refresh() {
        let platform = Platform::headless("tt-platform-test").expect("SDL starts with no display");
        let mut window = platform
            .open_window("a test", 4, 3, Display::default())
            .expect("the dummy driver opens a window");
        assert_eq!(window.set_vsync(true), Ok(()));
        let mut interval = 1;
        // SAFETY: `renderer` is a live renderer and `interval` is a valid output.
        let read = unsafe { SDL_GetRenderVSync(window.renderer.0.as_ptr(), &raw mut interval) };
        assert!(read, "SDL gives the renderer's vsync");
        assert_eq!(interval, SDL_RENDERER_VSYNC_DISABLED);
    }
}
