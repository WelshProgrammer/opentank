//! Shows a frame with SDL's dummy video driver and its software renderer, which need no
//! display, reads back what the window would show, and queues sound on the dummy audio
//! driver. SDL starts once for the whole process, so everything that needs it is in the one
//! test.

use std::time::Duration;

use tt_platform::{Display, Error, Fit, Palette, Platform, Scaling, Speaker};

/// The picture: 4 pixels by 3.
const WIDTH: u32 = 4;
const HEIGHT: u32 = 3;

/// A window at twice the picture's size.
const SCALE: Display = Display {
    scale: 2,
    full_screen: false,
    scaling: Scaling::Integer,
};

/// A palette whose index `i` is red `i`, green 255 − `i` and blue 3 × `i`, cut to a byte.
fn palette() -> Palette {
    std::array::from_fn(|index| {
        let index = u8::try_from(index).unwrap();
        [index, u8::MAX - index, index.wrapping_mul(3)]
    })
}

#[test]
fn a_frame_is_shown_with_each_pixel_a_sharp_square_and_sound_is_queued() {
    let mut platform = Platform::headless("tt-platform-test").expect("SDL starts with no display");
    let mut window = platform
        .open_window("a test", WIDTH, HEIGHT, SCALE)
        .expect("the dummy driver opens a window");
    assert_eq!(window.set_title("another test 50%"), Ok(()));
    assert!(matches!(window.set_title("a\0b"), Err(Error::Nul(_))));
    assert_eq!(
        window.set_icon(2, 2, &[0; 15]),
        Err(Error::FrameSize {
            expected: 16,
            actual: 15
        })
    );
    assert!(
        matches!(window.set_icon(2, 2, &[255; 16]), Err(Error::Sdl(_)) | Ok(())),
        "the dummy driver takes no icon, and says so"
    );
    let palette = palette();
    let frame: [u8; 12] = [0, 1, 2, 3, 40, 50, 60, 70, 252, 253, 254, 255];

    window.show(&frame, &palette).expect("the frame is shown");
    let snapshot = window.snapshot().expect("the window reads back");
    assert_eq!((snapshot.width, snapshot.height), (8, 6));
    for (at, pixel) in snapshot.rgb.as_chunks::<3>().0.iter().enumerate() {
        let (x, y) = (at % snapshot.width, at / snapshot.width);
        let index = frame[y / 2 * 4 + x / 2];
        assert_eq!(*pixel, palette[usize::from(index)], "column {x} of row {y}");
    }

    let mut other = frame;
    other.reverse();
    window.show(&other, &palette).expect("a second frame is shown");
    window.present().expect("the picture is shown again");
    let again = window.snapshot().expect("the window reads back");
    assert_eq!(again.rgb[..3], palette[255]);
    assert_ne!(again, snapshot);

    assert_eq!(
        window.show(&frame[..11], &palette),
        Err(Error::FrameSize {
            expected: 12,
            actual: 11
        })
    );
    assert_eq!(window.snapshot().expect("the window reads back"), again);

    assert!(window.largest_scale().is_some_and(|largest| largest >= 3));
    assert_eq!(window.set_scale(3), Ok(3));
    assert_eq!(window.scale(), 3);
    window.show(&frame, &palette).expect("the frame is shown");
    let larger = window.snapshot().expect("the window reads back");
    assert_eq!(
        (larger.width, larger.height),
        (12, 9),
        "the window takes the new scale"
    );
    assert_eq!(window.set_scale(u32::MAX), Ok(window.largest_scale().unwrap()));
    assert!(matches!(
        window.set_scale(0),
        Err(Error::WindowSize { scale: 0, .. })
    ));
    window
        .set_scaling(Scaling::Smooth)
        .expect("the filtering changes");
    assert_eq!(window.scaling(), Scaling::Smooth);

    platform.wait(Duration::from_micros(200));
    while platform.poll_event().is_some() {}
    assert_eq!(platform.poll_event(), None);

    assert!(matches!(
        platform.open_window("no size", 0, HEIGHT, SCALE),
        Err(Error::WindowSize { width: 0, .. })
    ));
    assert!(matches!(
        platform.open_window("too large", u32::MAX, HEIGHT, SCALE),
        Err(Error::WindowSize { .. })
    ));
    let no_scale = Display { scale: 0, ..SCALE };
    assert!(matches!(
        platform.open_window("no scale", WIDTH, HEIGHT, no_scale),
        Err(Error::WindowSize { scale: 0, .. })
    ));
    assert_eq!(
        platform.open_window("a\0b", WIDTH, HEIGHT, SCALE).err(),
        Some(Error::Nul("a\0b".to_owned()))
    );

    fills_the_screen(&platform, &palette);
    queues_sound(&platform);
}

/// The dummy audio driver, which every build lists, opens a device that takes frames, and
/// opens it again once it is dropped.
fn queues_sound(platform: &Platform) {
    let drivers = tt_platform::audio_drivers();
    assert!(
        drivers.iter().any(|driver| driver == "dummy"),
        "the build lists its dummy driver: {drivers:?}"
    );
    let mut speaker = platform.open_speaker().expect("the dummy driver opens a device");
    assert_eq!(speaker.driver().as_deref(), Some("dummy"));
    assert_eq!(speaker.queued(), Ok(0));
    let second: Vec<[i16; 2]> = (0..Speaker::RATE).map(|_| [1_000, -1_000]).collect();
    speaker.queue(&second).expect("the frames are taken");
    let waiting = speaker.queued().expect("the stream says what it holds");
    assert!(
        waiting > 0 && waiting <= second.len(),
        "{waiting} of {} frames wait",
        second.len()
    );
    speaker.clear().expect("the stream is emptied");
    assert_eq!(speaker.queued(), Ok(0));
    drop(speaker);
    platform.open_speaker().expect("the device opens again");
}

/// A window that fills the dummy driver's screen shows the picture by a whole factor in the
/// middle, maps the screen's points through the bars, and leaves the full screen. A smooth
/// one fills the most of the screen it can.
fn fills_the_screen(platform: &Platform, palette: &Palette) {
    let full_screen = Display {
        scale: 1,
        full_screen: true,
        scaling: Scaling::Integer,
    };
    let mut full = platform
        .open_window("full screen", WIDTH + 1, HEIGHT, full_screen)
        .expect("the dummy driver fills its screen");
    assert!(full.is_full_screen());
    let wide: Vec<u8> = (1..=15).collect();
    full.show(&wide, palette).expect("the frame is shown");
    let shown = full.snapshot().expect("the screen reads back");
    let output = (
        u32::try_from(shown.width).unwrap(),
        u32::try_from(shown.height).unwrap(),
    );
    let fit = Fit::of(output, (WIDTH + 1, HEIGHT), Scaling::Integer);
    assert_eq!(full.fit(), Some(fit));
    assert!(
        fit.width > 5.0 && fit.width.fract() == 0.0,
        "a whole factor: {fit:?}"
    );
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small place on the screen"
    )]
    let pixel = |x: f32, y: f32| {
        let (x, y) = fit.output_point((x, y));
        let at = (y as usize * shown.width + x as usize) * 3;
        [shown.rgb[at], shown.rgb[at + 1], shown.rgb[at + 2]]
    };
    assert_eq!(pixel(0.5, 0.5), palette[1]);
    assert_eq!(pixel(4.5, 2.5), palette[15]);
    assert_eq!(shown.rgb[..3], [0, 0, 0], "the corner is a bar");
    let (x, y) = full.picture_point(0.0, 0.0).expect("the corner maps");
    assert!(
        x < 0.0 && y < 0.0,
        "the screen's corner is in the border: {x}, {y}"
    );
    full.set_full_screen(false)
        .expect("the window leaves the full screen");
    assert!(!full.is_full_screen());
    drop(full);

    let smooth = Display {
        scaling: Scaling::Smooth,
        ..full_screen
    };
    let mut filled = platform
        .open_window("smooth", WIDTH + 1, HEIGHT, smooth)
        .expect("the dummy driver fills its screen");
    filled.show(&wide, palette).expect("the frame is shown");
    let fit = filled.fit().expect("the screen has a size");
    assert_eq!(fit, Fit::of(output, (WIDTH + 1, HEIGHT), Scaling::Smooth));
    let (x, y) = filled
        .picture_point(fit.x + fit.width / 2.0, fit.y + fit.height / 2.0)
        .expect("the middle maps");
    assert!(
        (x - 2.5).abs() < 1e-3 && (y - 1.5).abs() < 1e-3,
        "the screen's middle is the picture's: {x}, {y}"
    );
}
