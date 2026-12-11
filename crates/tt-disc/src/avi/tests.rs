use super::build::TestMovie;
use super::*;

const PCM_8: SoundFormat = SoundFormat {
    tag: SoundFormat::PCM,
    channels: 1,
    rate: 22_050,
    bits: 8,
};

#[test]
fn a_movie_gives_its_header_and_each_streams_chunks_in_order() {
    let test = TestMovie {
        frame_microseconds: 66_666,
        size: (320, 240),
        compression: *b"MJPG",
        frames: vec![b"one", b"", b"three"],
        sound: Some((PCM_8, vec![b"ab", b"cde"])),
    };
    let bytes = test.bytes();
    let movie = Movie::parse(&bytes).unwrap();
    assert_eq!(
        (
            movie.frame_microseconds,
            movie.frame_count,
            movie.width,
            movie.height
        ),
        (66_666, 3, 320, 240)
    );
    assert_eq!(movie.compression, Some(*b"MJPG"));
    assert_eq!(movie.frames, [&b"one"[..], b"", b"three"]);
    assert_eq!(movie.sound, Some(PCM_8));
    assert_eq!(movie.sound_chunks, [&b"ab"[..], b"cde"]);
}

#[test]
fn a_movie_with_no_sound_or_cut_short_reads_as_far_as_it_can() {
    let test = TestMovie {
        frame_microseconds: 40_000,
        size: (8, 8),
        compression: *b"MJPG",
        frames: vec![b"frame"],
        sound: None,
    };
    let bytes = test.bytes();
    let movie = Movie::parse(&bytes).unwrap();
    assert_eq!((movie.sound, movie.sound_chunks.len()), (None, 0));
    assert_eq!(Movie::parse(b"RIFF\0\0\0\0WAVE"), Err(Error::NotAvi));
    let cut = &bytes[..bytes.len() - 20];
    assert!(matches!(Movie::parse(cut), Err(Error::Truncated(_))));
    let movi = bytes.windows(4).position(|name| name == b"movi").unwrap();
    assert_eq!(Movie::parse(&bytes[..movi - 8]), Err(Error::Missing("movi list")));
}
