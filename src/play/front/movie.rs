//! A movie played from its transcode: Motion JPEG frames shown in step with the movie's sound
//! at its place on the screen.

use std::error::Error;
use std::path::Path;
use std::time::{Duration, Instant};

use tt_disc::avi::{Movie, SoundFormat};
use tt_disc::bmp::Bitmap;
use tt_platform::Event;
use tt_sound::Frame;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use super::{ENDS_MOVIE, PASS, Session, is_alt_enter, screen_size, switch_full_screen};

/// The picture's size.
const WIDTH: usize = tt_front::WIDTH;
const HEIGHT: usize = tt_front::HEIGHT;

/// Where the video's top left corner goes on the picture.
const LEFT: usize = 160;
const TOP: usize = 120;

/// Bytes a pixel takes: red, green and blue.
const RGB: usize = 3;

/// How far the movie's sound may fall behind the time since the start before the time is
/// followed in its place, as when the speaker stops taking frames.
const STALL: Duration = Duration::from_millis(500);

/// A width and a height in pixels.
type Size = (usize, usize);

/// The least time waited between two looks at the clock.
const LEAST_WAIT: Duration = Duration::from_millis(1);

/// How a movie that was played ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ended {
    /// It ran to its end, a key ended it or the limit passed.
    Over,
    /// The window was closed.
    Closed,
}

/// Plays the transcoded movie at `path` with the picture at `frame` round it when `framed`,
/// black round it when not or when the frame cannot be read. Each 20 ms counts against
/// `limit` in `run`. `None`, before anything is shown, when the transcode cannot be read.
///
/// # Errors
///
/// When the window cannot show the picture.
pub(super) fn play(
    session: &mut Session<'_, '_>,
    (path, frame): (&Path, Option<&Path>),
    (run, limit): (&mut u64, Option<u64>),
) -> Result<Option<Ended>, Box<dyn Error>> {
    let Some(bytes) = std::fs::read(path).ok() else {
        return Ok(None);
    };
    let movie = match Movie::parse(&bytes) {
        Ok(movie) if movie.frame_microseconds > 0 && !movie.frames.is_empty() => movie,
        Ok(_) => return Ok(None),
        Err(error) => {
            tracing::warn!(path = %path.display(), "{error}");
            return Ok(None);
        }
    };
    tracing::info!(
        path = %path.display(),
        frames = movie.frames.len(),
        frame_microseconds = movie.frame_microseconds,
        "a movie plays"
    );
    let round = frame.map_or_else(|| vec![0; WIDTH * HEIGHT * RGB], read_frame);
    if let Some((frames, rate)) = sound(&movie) {
        session.audio.start_movie(frames, rate);
    }
    let ended = show(session, &movie, &round, (run, limit));
    session.audio.stop_movie();
    ended
}

/// Shows each frame of `movie` over `round` when its time comes. The clock is the movie's
/// sound as the speaker plays it, kept no more than half a second behind the time since the
/// start, or that time itself for a movie with no sound.
fn show(
    session: &mut Session<'_, '_>,
    movie: &Movie<'_>,
    round: &[u8],
    (run, limit): (&mut u64, Option<u64>),
) -> Result<Option<Ended>, Box<dyn Error>> {
    let frame_length = u128::from(movie.frame_microseconds);
    let start = Instant::now();
    let mut picture = round.to_vec();
    let (mut shown, mut decoded, mut passes) = (None, None, 0);
    loop {
        while let Some(event) = session.platform.poll_event() {
            match event {
                Event::Quit => return Ok(Some(Ended::Closed)),
                Event::KeyDown { key, repeat, .. } if is_alt_enter(session.window, key) => {
                    if !repeat {
                        switch_full_screen(session.window, &mut session.options.display);
                    }
                }
                Event::KeyDown { key, .. } if ENDS_MOVIE.contains(&key) => return Ok(Some(Ended::Over)),
                _ => {}
            }
        }
        let driven = session
            .driver
            .as_deref_mut()
            .and_then(|driver| driver.movie_key(start.elapsed()));
        if driven.is_some_and(|key| ENDS_MOVIE.contains(&key)) {
            return Ok(Some(Ended::Over));
        }
        session.audio.feed();
        let elapsed = start.elapsed();
        let clock = session
            .audio
            .movie_clock()
            .map_or(elapsed, |clock| clock.max(elapsed.saturating_sub(STALL)));
        let Some(index) = usize::try_from(clock.as_micros() / frame_length)
            .ok()
            .filter(|index| *index < movie.frames.len())
        else {
            return Ok(Some(Ended::Over));
        };
        if shown != Some(index) {
            let chunk = movie.frames[..=index].iter().rposition(|chunk| !chunk.is_empty());
            if chunk.is_some() && chunk != decoded {
                decoded = chunk;
                match chunk.map(|chunk| decode(movie.frames[chunk])) {
                    Some(Ok((video, size))) => place(&mut picture, round, &video, size),
                    Some(Err(error)) => tracing::warn!("frame {index} of the movie: {error}"),
                    None => {}
                }
            }
            screen_size(session.window)?;
            session.window.show_rgb(&picture)?;
            shown = Some(index);
        }
        let elapsed = u64::try_from(elapsed.as_millis() / PASS.as_millis()).unwrap_or(u64::MAX);
        *run += elapsed - passes;
        passes = elapsed;
        if limit.is_some_and(|limit| *run >= limit) {
            return Ok(Some(Ended::Over));
        }
        let next = Duration::from_micros(u64::try_from(frame_length).unwrap_or(u64::MAX))
            .saturating_mul(u32::try_from(index + 1).unwrap_or(u32::MAX))
            .saturating_sub(clock);
        session.platform.wait(next.clamp(LEAST_WAIT, PASS));
    }
}

/// Puts `video`, of `size`, at its place on `picture`, which shows `round` elsewhere. What
/// falls outside the picture is not shown.
fn place(picture: &mut [u8], round: &[u8], video: &[u8], (width, height): Size) {
    picture.copy_from_slice(round);
    let columns = width.min(WIDTH.saturating_sub(LEFT));
    for (row, line) in video
        .chunks_exact(width * RGB)
        .take(height.min(HEIGHT - TOP))
        .enumerate()
    {
        let at = ((TOP + row) * WIDTH + LEFT) * RGB;
        picture[at..at + columns * RGB].copy_from_slice(&line[..columns * RGB]);
    }
}

/// The picture round a framed movie, from the bitmap file at `path`: its colours at full size,
/// or black when it cannot be read or is not the size of the picture.
fn read_frame(path: &Path) -> Vec<u8> {
    let bitmap = std::fs::read(path)
        .map_err(|error| error.to_string())
        .and_then(|bytes| Bitmap::parse(&bytes).map_err(|error| error.to_string()))
        .and_then(|bitmap| {
            if (bitmap.width, bitmap.height) == (WIDTH, HEIGHT) {
                Ok(bitmap)
            } else {
                Err(format!("a frame of {} by {}", bitmap.width, bitmap.height))
            }
        });
    match bitmap {
        Ok(bitmap) => bitmap
            .pixels
            .iter()
            .flat_map(|index| {
                bitmap
                    .colours
                    .get(usize::from(*index))
                    .copied()
                    .unwrap_or_default()
            })
            .collect(),
        Err(error) => {
            tracing::warn!("the movie is shown on black: {}: {error}", path.display());
            vec![0; WIDTH * HEIGHT * RGB]
        }
    }
}

/// The colours of the JPEG `chunk`, with its width and height.
fn decode(chunk: &[u8]) -> Result<(Vec<u8>, Size), Box<dyn Error>> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(chunk), options);
    let pixels = decoder.decode()?;
    let info = decoder.info().ok_or("a frame with no header")?;
    let size = (usize::from(info.width), usize::from(info.height));
    if pixels.len() != size.0 * size.1 * RGB {
        return Err(format!("a frame of {} bytes for {} by {}", pixels.len(), size.0, size.1).into());
    }
    Ok((pixels, size))
}

/// The movie's sound as frames for the speaker, with their rate. It takes 8-bit unsigned or
/// 16-bit PCM, mono or stereo. `None` for a movie with no sound or sound of another kind.
fn sound(movie: &Movie<'_>) -> Option<(Vec<Frame>, u32)> {
    let format = movie.sound?;
    let SoundFormat {
        tag: SoundFormat::PCM,
        channels: channels @ (1 | 2),
        rate: rate @ 1..,
        bits: bits @ (8 | 16),
    } = format
    else {
        tracing::warn!("the movie plays without sound: its sound is {format:?}");
        return None;
    };
    let bytes: Vec<u8> = movie.sound_chunks.concat();
    let samples: Vec<i16> = if bits == 8 {
        bytes.iter().map(|byte| (i16::from(*byte) - 128) << 8).collect()
    } else {
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect()
    };
    let frames = if channels == 1 {
        samples.iter().map(|sample| [*sample; 2]).collect()
    } else {
        samples.as_chunks::<2>().0.to_vec()
    };
    Some((frames, rate))
}

#[cfg(test)]
mod tests;
