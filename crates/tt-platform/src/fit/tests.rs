use super::*;

const PICTURE: (u32, u32) = (640, 480);

#[test]
fn integer_scaling_takes_the_largest_whole_factor_and_centres_the_picture() {
    let fit = Fit::of((1920, 1080), PICTURE, Scaling::Integer);
    assert_eq!(
        (fit.x, fit.y, fit.width, fit.height),
        (320.0, 60.0, 1280.0, 960.0)
    );
    let exact = Fit::of((1280, 960), PICTURE, Scaling::Integer);
    assert_eq!(
        (exact.x, exact.y, exact.width, exact.height),
        (0.0, 0.0, 1280.0, 960.0)
    );
}

#[test]
fn an_output_smaller_than_the_picture_shrinks_it_to_fit() {
    let fit = Fit::of((320, 400), PICTURE, Scaling::Integer);
    assert_eq!((fit.width, fit.height), (320.0, 240.0));
    assert_eq!((fit.x, fit.y), (0.0, 80.0));
}

#[test]
fn smooth_scaling_fills_the_most_it_can_at_the_picture_s_shape() {
    let fit = Fit::of((1920, 1080), PICTURE, Scaling::Smooth);
    assert_eq!(
        (fit.x, fit.y, fit.width, fit.height),
        (240.0, 0.0, 1440.0, 1080.0)
    );
    let tall = Fit::of((800, 1000), PICTURE, Scaling::Smooth);
    assert_eq!(
        (tall.x, tall.y, tall.width, tall.height),
        (0.0, 200.0, 800.0, 600.0)
    );
}

#[test]
fn a_point_of_the_output_maps_to_the_pixel_it_shows_through_bars_and_scale() {
    let fit = Fit::of((1920, 1080), PICTURE, Scaling::Integer);
    assert_eq!(fit.picture_point((320.0, 60.0)), (0.0, 0.0));
    assert_eq!(fit.picture_point((321.5, 61.5)), (0.75, 0.75));
    assert_eq!(fit.picture_point((1599.0, 1019.0)), (639.5, 479.5));
    let (x, y) = fit.picture_point((10.0, 10.0));
    assert!(x < 0.0 && y < 0.0, "a bar is off the picture");
    let smooth = Fit::of((1920, 1080), PICTURE, Scaling::Smooth);
    assert_eq!(
        smooth.picture_point((240.0 + 2.25 * 100.0, 2.25 * 50.0)),
        (100.0, 50.0)
    );
}

#[test]
fn a_point_of_the_picture_maps_back_to_the_output_point_that_shows_it() {
    for scaling in [Scaling::Integer, Scaling::Smooth] {
        for output in [(1920, 1080), (1280, 960), (700, 900), (320, 200)] {
            let fit = Fit::of(output, PICTURE, scaling);
            for point in [(0.0, 0.0), (320.5, 240.5), (639.0, 479.0)] {
                let (x, y) = fit.picture_point(fit.output_point(point));
                assert!(
                    (x - point.0).abs() < 1e-3 && (y - point.1).abs() < 1e-3,
                    "{scaling:?} {output:?} {point:?}"
                );
            }
        }
    }
}

#[test]
fn a_window_too_large_for_the_desktop_takes_the_largest_scale_that_fits() {
    assert_eq!(fitting_scale(2, PICTURE, (1920, 1050)), 2);
    assert_eq!(fitting_scale(3, PICTURE, (1920, 1050)), 2);
    assert_eq!(fitting_scale(2, PICTURE, (1024, 768)), 1);
    assert_eq!(fitting_scale(4, PICTURE, (600, 400)), 1);
}

#[test]
fn each_scaling_is_read_by_its_name() {
    for scaling in [Scaling::Integer, Scaling::Smooth] {
        assert_eq!(Scaling::named(scaling.name()), Some(scaling));
    }
    assert_eq!(Scaling::named("nearest"), None);
}
