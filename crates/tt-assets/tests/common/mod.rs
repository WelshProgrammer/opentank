//! What the unpack tests share.

use std::path::Path;

use tt_disc::disc::{AUDIO_BITS_PER_SAMPLE, AUDIO_CHANNELS, AUDIO_SAMPLE_RATE};

/// Asserts that the FLAC file at `flac` is CD audio and decodes to exactly the signed 16-bit
/// little-endian samples in `pcm`.
pub fn assert_decodes_to(flac: &Path, pcm: &[u8]) {
    let name = flac.display();
    let mut reader = claxon::FlacReader::open(flac).unwrap_or_else(|error| panic!("{name}: {error}"));
    let info = reader.streaminfo();
    assert_eq!(info.sample_rate, AUDIO_SAMPLE_RATE, "{name}");
    assert_eq!(info.channels, u32::from(AUDIO_CHANNELS), "{name}");
    assert_eq!(info.bits_per_sample, u32::from(AUDIO_BITS_PER_SAMPLE), "{name}");
    let (expected, rest) = pcm.as_chunks::<2>();
    assert!(rest.is_empty(), "{name}");
    let frames = expected.len() as u64 / u64::from(AUDIO_CHANNELS);
    assert_eq!(info.samples, Some(frames), "{name}");
    let mut decoded = reader.samples();
    for (index, sample) in expected.iter().enumerate() {
        let sample = i32::from(i16::from_le_bytes(*sample));
        match decoded.next() {
            Some(Ok(found)) if found == sample => {}
            other => panic!("{name}: sample {index} is {other:?}, the track has {sample}"),
        }
    }
    assert!(decoded.next().is_none(), "{name} is longer than the track");
}
