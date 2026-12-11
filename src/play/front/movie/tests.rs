use jpeg_encoder::{ColorType, Encoder};
use tt_disc::avi::build::TestMovie;

use super::*;

/// A JPEG of `width` by `height` in the one colour `rgb`.
fn jpeg(width: u16, height: u16, rgb: [u8; 3]) -> Vec<u8> {
    let pixels = rgb.repeat(usize::from(width) * usize::from(height));
    let mut bytes = Vec::new();
    Encoder::new(&mut bytes, 100)
        .encode(&pixels, width, height, ColorType::Rgb)
        .unwrap();
    bytes
}

fn near(colour: &[u8], wanted: [u8; 3]) -> bool {
    colour
        .iter()
        .zip(wanted)
        .all(|(got, wanted)| got.abs_diff(wanted) <= 3)
}

const PCM_8: SoundFormat = SoundFormat {
    tag: SoundFormat::PCM,
    channels: 1,
    rate: 22_050,
    bits: 8,
};

#[test]
fn a_tiny_motion_jpeg_movie_gives_its_frames_and_its_sound() {
    let (red, blue) = (jpeg(16, 8, [200, 0, 0]), jpeg(16, 8, [0, 0, 200]));
    let test = TestMovie {
        frame_microseconds: 66_667,
        size: (16, 8),
        compression: *b"MJPG",
        frames: vec![&red, b"", &blue],
        sound: Some((PCM_8, vec![&[128, 255], &[0, 64, 192]])),
    };
    let bytes = test.bytes();
    let movie = Movie::parse(&bytes).unwrap();
    assert_eq!((movie.frames.len(), movie.compression), (3, Some(*b"MJPG")));
    let (pixels, size) = decode(movie.frames[0]).unwrap();
    assert_eq!(size, (16, 8));
    assert!(
        pixels
            .as_chunks::<RGB>()
            .0
            .iter()
            .all(|colour| near(colour, [200, 0, 0]))
    );
    let (pixels, _) = decode(movie.frames[2]).unwrap();
    assert!(near(&pixels[..RGB], [0, 0, 200]));
    assert!(decode(movie.frames[1]).is_err());
    let (frames, rate) = sound(&movie).unwrap();
    assert_eq!(rate, 22_050);
    assert_eq!(
        frames,
        [
            [0, 0],
            [32_512, 32_512],
            [-32_768, -32_768],
            [-16_384, -16_384],
            [16_384, 16_384]
        ]
    );
}

#[test]
fn sound_of_16_bits_in_two_channels_is_kept_and_other_sound_is_not_played() {
    let samples: Vec<u8> = [1_i16, -2, 300, -400]
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let stereo = SoundFormat {
        channels: 2,
        bits: 16,
        rate: 44_100,
        ..PCM_8
    };
    let test = TestMovie {
        frame_microseconds: 40_000,
        size: (8, 8),
        compression: *b"MJPG",
        frames: vec![b"x"],
        sound: Some((stereo, vec![&samples])),
    };
    let bytes = test.bytes();
    let movie = Movie::parse(&bytes).unwrap();
    assert_eq!(sound(&movie), Some((vec![[1, -2], [300, -400]], 44_100)));
    let compressed = TestMovie {
        sound: Some((SoundFormat { tag: 2, ..PCM_8 }, vec![b"ab"])),
        ..test.clone()
    };
    assert_eq!(sound(&Movie::parse(&compressed.bytes()).unwrap()), None);
    let silent = TestMovie { sound: None, ..test };
    assert_eq!(sound(&Movie::parse(&silent.bytes()).unwrap()), None);
}

#[test]
fn the_video_sits_at_160_120_on_the_picture_at_its_own_size() {
    let round: Vec<u8> = (0..WIDTH * HEIGHT).flat_map(|_| [1, 2, 3]).collect();
    let mut picture = vec![0; round.len()];
    let video = vec![9; 320 * 240 * RGB];
    place(&mut picture, &round, &video, (320, 240));
    let at = |picture: &[u8], x: usize, y: usize| picture[(y * WIDTH + x) * RGB..][..RGB].to_vec();
    assert_eq!(at(&picture, 159, 120), [1, 2, 3]);
    assert_eq!(at(&picture, 160, 119), [1, 2, 3]);
    assert_eq!(at(&picture, 160, 120), [9, 9, 9]);
    assert_eq!(at(&picture, 479, 359), [9, 9, 9]);
    assert_eq!(at(&picture, 480, 359), [1, 2, 3]);
    assert_eq!(at(&picture, 479, 360), [1, 2, 3]);
    let large = vec![7; 600 * 400 * RGB];
    place(&mut picture, &round, &large, (600, 400));
    assert_eq!(at(&picture, 639, 479), [7, 7, 7]);
    assert_eq!(at(&picture, 159, 479), [1, 2, 3]);
}

#[test]
fn a_frame_that_cannot_be_read_or_is_the_wrong_size_leaves_black() {
    let dir = tt_formats::testutil::TempDir::new();
    let black = vec![0; WIDTH * HEIGHT * RGB];
    assert_eq!(read_frame(&dir.path().join("missing.bmp")), black);
    let mut dib = Vec::new();
    for value in [40_u32, 2, 1] {
        dib.extend(value.to_le_bytes());
    }
    dib.extend([1, 0, 8, 0]);
    for value in [0_u32, 0, 0, 0, 1, 0] {
        dib.extend(value.to_le_bytes());
    }
    dib.extend([10, 20, 30, 0, 5, 0, 0, 0]);
    let small = dir.write("small.bmp", &tt_disc::bmp::file_of_dib(&dib).unwrap());
    assert_eq!(read_frame(&small), black);
}

#[test]
fn a_frame_of_the_pictures_size_gives_its_colours() {
    let dir = tt_formats::testutil::TempDir::new();
    let mut dib = Vec::new();
    let height = i32::try_from(HEIGHT).unwrap();
    dib.extend(40_u32.to_le_bytes());
    dib.extend(u32::try_from(WIDTH).unwrap().to_le_bytes());
    dib.extend((-height).to_le_bytes());
    dib.extend([1, 0, 8, 0]);
    dib.extend([0; 16]);
    dib.extend(2_u32.to_le_bytes());
    dib.extend([0; 4]);
    dib.extend([30, 20, 10, 0, 3, 2, 1, 0]);
    dib.extend((0..WIDTH * HEIGHT).map(|at| u8::from(at == 0)));
    let path = dir.write("frame.bmp", &tt_disc::bmp::file_of_dib(&dib).unwrap());
    let round = read_frame(&path);
    assert_eq!(&round[..6], [1, 2, 3, 10, 20, 30]);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE and an ffmpeg on the path"]
fn a_movie_of_the_disc_transcodes_to_frames_the_engine_decodes() {
    use tt_assets::ffmpeg::{self, Ffmpeg, ORIGINALS};
    let (_files, data) = crate::play::unpacked::shared();
    let Some(found) = Ffmpeg::on_path() else {
        eprintln!("no ffmpeg on the path; nothing is transcoded");
        return;
    };
    let out = tt_formats::testutil::TempDir::new();
    let (original, transcode) = (
        data.folder().join(ORIGINALS).join("inter.avi"),
        out.path().join("inter.avi"),
    );
    found
        .transcode(&original, &transcode)
        .expect("ffmpeg transcodes the movie");
    let (original, transcode) = (
        std::fs::read(original).unwrap(),
        std::fs::read(transcode).unwrap(),
    );
    let (original, movie) = (
        Movie::parse(&original).unwrap(),
        Movie::parse(&transcode).unwrap(),
    );
    assert_eq!(movie.compression, Some(*b"MJPG"));
    assert_eq!((movie.width, movie.height), (original.width, original.height));
    assert_eq!((movie.width, movie.height), (320, 240));
    assert_eq!(movie.frame_count, original.frame_count);
    assert_eq!(movie.frames.len(), original.frames.len());
    assert!(movie.frame_microseconds.abs_diff(original.frame_microseconds) <= 1);
    assert_eq!(movie.sound, original.sound);
    assert_eq!(movie.sound, Some(SoundFormat { channels: 2, ..PCM_8 }));
    for (index, chunk) in movie
        .frames
        .iter()
        .enumerate()
        .filter(|(_, chunk)| !chunk.is_empty())
    {
        let (_, size) = decode(chunk).unwrap_or_else(|error| panic!("frame {index}: {error}"));
        assert_eq!(size, (320, 240));
    }
    let (frames, rate) = sound(&movie).expect("the movie has sound");
    assert_eq!(frames.len(), sound(&original).unwrap().0.len());
    assert_eq!(rate, 22_050);
    assert!(ffmpeg::this_build().is_ok());
}

/// The version, the third word of `ffmpeg -version`, of the ffmpeg that made [`KNOWN_GOOD`].
const KNOWN_GOOD_FFMPEG: &str = "6.1.1-3ubuntu5";

/// A transcode of a movie of the disc that has been watched and plays correctly.
struct KnownGood {
    movie: tt_front::Movie,
    /// The SHA-256 of the file, which holds only for [`KNOWN_GOOD_FFMPEG`].
    sha256: &'static str,
    frames: usize,
    size: (u32, u32),
    /// The frames' length in all, in milliseconds, to within one: encoders round a frame's
    /// length to the microsecond differently.
    milliseconds: u64,
}

/// Every movie the game plays, in the order of their numbers.
const KNOWN_GOOD: [KnownGood; 6] = [
    KnownGood {
        movie: tt_front::Movie::Intro,
        sha256: "3e6295d785da728ab114b04be09abdd123887f12b1d1371bc73cac41d4676565",
        frames: 1_250,
        size: (320, 240),
        milliseconds: 50_000,
    },
    KnownGood {
        movie: tt_front::Movie::Dragon,
        sha256: "081f35e414561a26ad4c01a6ec5fdcaf76d5d3ac7830ed30a8045bab9f3142fa",
        frames: 653,
        size: (320, 240),
        milliseconds: 26_120,
    },
    KnownGood {
        movie: tt_front::Movie::Heli,
        sha256: "7f0b5911725579e03ffb3e96dc6c9b86d1f7118fa86a97c29ff9695b5c5e51cd",
        frames: 334,
        size: (320, 240),
        milliseconds: 13_360,
    },
    KnownGood {
        movie: tt_front::Movie::Saucer,
        sha256: "0915def9c6649aa965e173091081b9cadb324f174814db7d34b64c4f71dc5239",
        frames: 604,
        size: (320, 240),
        milliseconds: 24_160,
    },
    KnownGood {
        movie: tt_front::Movie::DmaMan,
        sha256: "de7402d00ff395780a9a1cc064e6152c80912f99d90d713ec83fb649925db3d9",
        frames: 238,
        size: (320, 240),
        milliseconds: 9_520,
    },
    KnownGood {
        movie: tt_front::Movie::Inter,
        sha256: "a3249a56ee10d911a5126f44e6f43a4ba8f582781f1935819ae225ad076d1836",
        frames: 230,
        size: (320, 240),
        milliseconds: 15_333,
    },
];

/// The version of the ffmpeg at `path`: the third word of what `-version` prints.
fn ffmpeg_version(path: &Path) -> String {
    let output = std::process::Command::new(path)
        .arg("-version")
        .output()
        .expect("ffmpeg answers -version");
    let text = String::from_utf8_lossy(&output.stdout);
    text.split_whitespace().nth(2).unwrap_or_default().to_owned()
}

#[test]
#[ignore = "needs OPENTANK_IMAGE and an ffmpeg on the path"]
fn every_movie_the_game_plays_transcodes_as_the_known_good_set() {
    use sha2::{Digest as _, Sha256};
    use tt_assets::ffmpeg::Ffmpeg;
    let (_files, data) = crate::play::unpacked::shared();
    let Some(found) = Ffmpeg::on_path() else {
        eprintln!("no ffmpeg on the path; nothing is transcoded");
        return;
    };
    let version = ffmpeg_version(found.path());
    let same_ffmpeg = version == KNOWN_GOOD_FFMPEG;
    if !same_ffmpeg {
        tracing::info!(
            "ffmpeg {version} is not {KNOWN_GOOD_FFMPEG}, which made the known-good set, so the transcodes' bytes are not compared"
        );
    }
    let file = |movie: tt_front::Movie| format!("{}.avi", movie.name());
    let on_disc: Vec<tt_front::Movie> = tt_front::Movie::ALL
        .into_iter()
        .filter(|movie| data.movie_folder().join(file(*movie)).is_file())
        .collect();
    assert_eq!(on_disc, KNOWN_GOOD.map(|known| known.movie));
    let out = tt_formats::testutil::TempDir::new();
    let made = tt_formats::parallel::try_map(&KNOWN_GOOD, |_, known| {
        let to = out.path().join(file(known.movie));
        found
            .transcode(&data.movie_folder().join(file(known.movie)), &to)
            .map(|()| to)
    })
    .unwrap_or_else(|(index, error)| panic!("{}: {error}", KNOWN_GOOD[index].movie.name()));
    let made: Vec<_> = KNOWN_GOOD
        .iter()
        .zip(made)
        .map(|(known, path)| {
            let name = known.movie.name();
            let bytes = std::fs::read(path).unwrap();
            let sha256 = tt_formats::hash::hex(&Sha256::digest(&bytes));
            let movie = Movie::parse(&bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
            let milliseconds =
                u64::try_from(movie.frames.len()).unwrap() * u64::from(movie.frame_microseconds) / 1_000;
            (
                sha256,
                movie.frames.len(),
                (movie.width, movie.height),
                milliseconds,
            )
        })
        .collect();
    for (known, (sha256, frames, size, milliseconds)) in KNOWN_GOOD.iter().zip(made) {
        let name = known.movie.name();
        if same_ffmpeg {
            assert_eq!(sha256, known.sha256, "{name}");
        }
        assert_eq!(frames, known.frames, "{name}");
        assert_eq!(size, known.size, "{name}");
        assert!(
            milliseconds.abs_diff(known.milliseconds) <= 1,
            "{name}: {milliseconds} ms"
        );
    }
}
