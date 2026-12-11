//! FLAC encoding of CD audio: lossless, so a decoded file gives back the track's samples.

use std::io::{self, Read};

use flacenc::bitsink::ByteSink;
use flacenc::component::BitRepr;
use flacenc::error::{SourceError, Verify};
use flacenc::source::{Fill, Source};
use tt_disc::disc::{
    AUDIO_BITS_PER_SAMPLE, AUDIO_CHANNELS, AUDIO_FRAME_BYTES, AUDIO_SAMPLE_BYTES, AUDIO_SAMPLE_RATE,
};

/// Why a track could not be encoded. The encoder's own errors cannot cross threads, so their
/// messages are kept in their place.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The encoder refused its own default settings.
    #[error("the encoder's settings are not valid: {0}")]
    Settings(String),
    /// The samples could not be read or the encoder failed.
    #[error("{0}")]
    Encode(String),
    /// The encoded stream could not be put together.
    #[error("the stream could not be written: {0}")]
    Write(String),
}

/// Encodes signed 16-bit little-endian stereo samples at 44,100 Hz as a FLAC file.
///
/// The stream's minimum block size is set back to its block size once the frames are in: the
/// encoder lowers it for a short last frame, and the format's minimum leaves the last block out.
///
/// # Errors
///
/// [`Error::Encode`] when `samples` fails to read; the other errors mean the encoder is broken.
pub(crate) fn encode(samples: impl Read) -> Result<Vec<u8>, Error> {
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, error)| Error::Settings(error.to_string()))?;
    let source = Pcm {
        samples,
        bytes: Vec::new(),
    };
    let mut stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|error| Error::Encode(error.to_string()))?;
    let block = stream.stream_info().max_block_size();
    stream
        .stream_info_mut()
        .set_block_sizes(block, block)
        .map_err(|error| Error::Settings(error.to_string()))?;
    let mut sink = ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|error| Error::Write(error.to_string()))?;
    Ok(sink.into_inner())
}

/// CD audio as the encoder reads it.
struct Pcm<R> {
    samples: R,
    bytes: Vec<u8>,
}

impl<R: Read> Source for Pcm<R> {
    fn channels(&self) -> usize {
        usize::from(AUDIO_CHANNELS)
    }

    fn bits_per_sample(&self) -> usize {
        usize::from(AUDIO_BITS_PER_SAMPLE)
    }

    fn sample_rate(&self) -> usize {
        usize::try_from(AUDIO_SAMPLE_RATE).unwrap_or(usize::MAX)
    }

    fn read_samples<F: Fill>(&mut self, block_size: usize, dest: &mut F) -> Result<usize, SourceError> {
        self.bytes.resize(block_size * AUDIO_FRAME_BYTES, 0);
        let mut filled = 0;
        while filled < self.bytes.len() {
            match self.samples.read(&mut self.bytes[filled..]) {
                Ok(0) => break,
                Ok(read) => filled += read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(SourceError::from_io_error(error)),
            }
        }
        let frames = filled / AUDIO_FRAME_BYTES;
        dest.fill_le_bytes(&self.bytes[..frames * AUDIO_FRAME_BYTES], AUDIO_SAMPLE_BYTES)?;
        Ok(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_starts_with_the_flac_marker_and_is_smaller_than_silence() {
        let silence = vec![0; AUDIO_FRAME_BYTES * 10_000];
        let flac = encode(silence.as_slice()).unwrap();
        assert_eq!(&flac[..4], b"fLaC");
        assert!(flac.len() < silence.len() / 10);
        assert_eq!(&encode(io::empty()).unwrap()[..4], b"fLaC");
    }

    #[test]
    fn a_source_that_fails_is_an_error() {
        struct Broken;

        impl Read for Broken {
            fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("the drive went away"))
            }
        }

        assert!(matches!(encode(Broken), Err(Error::Encode(_))));
    }
}
