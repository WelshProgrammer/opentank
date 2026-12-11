//! The view of the map: where it is, where it is going and how a step moves it.

use tt_formats::Fixed;
use tt_map::ScreenPoint;
use tt_render::{map_pixel, picture};
use tt_world::World;

use super::input::Keys;

/// How far the target moves in a step for each arrow held, in pixels. A stand-in for the
/// game's own scrolling.
const SCROLL_STEP: i16 = 24;

/// The share of the distance to its target the view covers in a step: a quarter, rounded
/// down.
const SHARE: i16 = 4;

/// Where the view's target may be: a stand-in for the game's own limits, which keeps the
/// picture inside the plane the map is drawn on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Limits {
    first: ScreenPoint,
    last: ScreenPoint,
}

impl Limits {
    /// The limits for a map `size` pixels wide and high. Along each axis the view runs from 0
    /// to the map's size less the picture's. A map smaller than the picture stays in the
    /// middle of it.
    pub fn of(size: (i16, i16)) -> Self {
        let axis = |map: i16, picture: u16| {
            let room = map.saturating_sub(i16::try_from(picture).unwrap_or(i16::MAX));
            if room < 0 { (room / 2, room / 2) } else { (0, room) }
        };
        let (x, y) = (axis(size.0, picture::WIDTH), axis(size.1, picture::HEIGHT));
        Self {
            first: ScreenPoint { x: x.0, y: y.0 },
            last: ScreenPoint { x: x.1, y: y.1 },
        }
    }

    /// The middle of the limits, where the original starts the view: half the
    /// distance it can move along each axis.
    pub fn middle(self) -> ScreenPoint {
        ScreenPoint {
            x: self.first.x.midpoint(self.last.x),
            y: self.first.y.midpoint(self.last.y),
        }
    }

    fn hold(self, point: ScreenPoint) -> ScreenPoint {
        ScreenPoint {
            x: point.x.clamp(self.first.x, self.last.x),
            y: point.y.clamp(self.first.y, self.last.y),
        }
    }
}

/// What a shake of 1 moves the place the view looks at by, along x and along z.
const SHAKE_STEP: i32 = 1_024;

/// Which way a shake moves the place the view looks at. It changes over on every step, starts
/// toward x and is never reset, so a level played again goes on from where the last one left
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Sway {
    /// The shake is added to x and taken from z (1 in the original).
    #[default]
    TowardX,
    /// The shake is taken from x and added to z.
    TowardZ,
}

impl Sway {
    /// The way of the next step.
    pub fn other(self) -> Self {
        match self {
            Self::TowardX => Self::TowardZ,
            Self::TowardZ => Self::TowardX,
        }
    }

    /// The world x and z of a place moved by a shake of `shake`: 1,024 times the shake is
    /// added to one and taken from the other.
    fn shaken(self, (x, z): (i32, i32), shake: u8) -> (i32, i32) {
        let by = i32::from(shake) * SHAKE_STEP;
        match self {
            Self::TowardX => (x.wrapping_add(by), z.wrapping_sub(by)),
            Self::TowardZ => (x.wrapping_sub(by), z.wrapping_add(by)),
        }
    }
}

/// The view that puts the place the camera looks at ([`World::camera_place`]) in the middle of
/// the map view, with the panel shown or not, or `None` when there is no such place. The shake
/// at the place's map point first moves it along x one way and along z the other, as `sway`
/// says. Halving the map view's size rounds toward 0.
pub fn on_camera(world: &World, sway: Sway, panel: bool) -> Option<ScreenPoint> {
    let [x, y, z] = world.camera_place()?;
    let point = |along: i32| along / Fixed::ONE.0;
    let (x, z) = sway.shaken((x, z), world.shakes().at(point(x), point(z)));
    let pixel = map_pixel([x, y, z].map(Fixed), world.map().height());
    let view = picture::map_view(pixel, panel);
    let less = |size: u16, first: u16| i16::try_from(size / 2 + first).unwrap_or(i16::MAX);
    Some(ScreenPoint {
        x: pixel.x.saturating_sub(less(view.width(), view.left())),
        y: pixel.y.saturating_sub(less(view.height(), view.top())),
    })
}

/// The view of the map. Its position is the place on the map's plane that the first pixel of
/// the picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct View {
    position: ScreenPoint,
    step_move: ScreenPoint,
    target: ScreenPoint,
    limits: Limits,
}

impl View {
    /// A view at rest in the middle of `limits`.
    pub fn new(limits: Limits) -> Self {
        Self::at(limits, limits.middle())
    }

    /// A view at rest at `position`, or at the place within `limits` nearest to it.
    pub fn at(limits: Limits, position: ScreenPoint) -> Self {
        let position = limits.hold(position);
        Self {
            position,
            step_move: ScreenPoint::default(),
            target: position,
            limits,
        }
    }

    /// Where the view is.
    pub fn position(&self) -> ScreenPoint {
        self.position
    }

    /// Advances the view by one step of the game with the arrows moving its target.
    ///
    /// The view first makes the move worked out the step before, which the original makes
    /// once that step's frame is drawn. The target then moves within the limits, and the
    /// next move becomes a quarter of the distance to it on each axis, rounded down. So the
    /// view reaches a target to its left or above it, and stops up to 3 pixels short of one to
    /// its right or below, as in the original.
    pub fn step(&mut self, scroll: Keys) {
        let along = |back: Keys, on: Keys| {
            SCROLL_STEP * (i16::from(scroll.contains(on)) - i16::from(scroll.contains(back)))
        };
        self.follow(ScreenPoint {
            x: self.target.x.saturating_add(along(Keys::LEFT, Keys::RIGHT)),
            y: self.target.y.saturating_add(along(Keys::UP, Keys::DOWN)),
        });
    }

    /// Advances the view by one step of the game toward `target`, held within the limits,
    /// as [`View::step`] does toward the target the arrows move.
    pub fn follow(&mut self, target: ScreenPoint) {
        self.position.x = self.position.x.saturating_add(self.step_move.x);
        self.position.y = self.position.y.saturating_add(self.step_move.y);
        self.target = self.limits.hold(target);
        let share = |target: i16, position: i16| target.saturating_sub(position).div_euclid(SHARE);
        self.step_move = ScreenPoint {
            x: share(self.target.x, self.position.x),
            y: share(self.target.y, self.position.y),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(x: i16, y: i16) -> ScreenPoint {
        ScreenPoint { x, y }
    }

    /// The limits of a map of 127 points a side.
    fn limits() -> Limits {
        Limits::of((6_048, 3_210))
    }

    fn positions(view: &mut View, scrolls: &[Keys]) -> Vec<ScreenPoint> {
        scrolls
            .iter()
            .map(|scroll| {
                view.step(*scroll);
                view.position()
            })
            .collect()
    }

    #[test]
    fn a_shake_moves_the_place_looked_at_one_way_and_then_the_other() {
        let place = (5 * 65_536, 3 * 65_536);
        let sway = Sway::default();
        assert_eq!(sway.shaken(place, 16), (5 * 65_536 + 16_384, 3 * 65_536 - 16_384));
        assert_eq!(
            sway.other().shaken(place, 16),
            (5 * 65_536 - 16_384, 3 * 65_536 + 16_384)
        );
        assert_eq!(sway.other().other(), sway);
        assert_eq!(sway.shaken(place, 0), place);
    }

    #[test]
    fn a_view_that_follows_covers_a_quarter_of_the_way_a_step_and_stays_in_the_limits() {
        let mut view = View::at(limits(), at(1_000, 1_000));
        view.follow(at(1_400, 900));
        assert_eq!(view.position(), at(1_000, 1_000), "the move is made a step later");
        view.follow(at(1_400, 900));
        assert_eq!(view.position(), at(1_100, 975));
        view.follow(at(-500, 900));
        view.follow(at(-500, 900));
        assert_eq!(view.position(), at(1_175 - 294, 956 - 14));
    }

    #[test]
    fn the_view_starts_at_rest_in_the_middle_of_the_map() {
        let mut view = View::new(limits());
        assert_eq!(view.position(), at(2_704, 1_365));
        assert_eq!(positions(&mut view, &[Keys::empty(); 3]), [at(2_704, 1_365); 3]);
    }

    #[test]
    fn a_view_can_start_at_rest_anywhere_within_the_limits() {
        let mut view = View::at(limits(), at(100, 2_000));
        assert_eq!(view.position(), at(100, 2_000));
        assert_eq!(positions(&mut view, &[Keys::empty(); 3]), [at(100, 2_000); 3]);
        assert_eq!(View::at(limits(), at(-5, 9_000)).position(), at(0, 2_730));
        assert_eq!(View::at(limits(), at(9_000, -5)).position(), at(5_408, 0));
        assert_eq!(View::at(limits(), limits().middle()), View::new(limits()));
    }

    #[test]
    fn a_step_covers_a_quarter_of_the_distance_left_one_step_after_it_is_worked_out() {
        let mut view = View::new(limits());
        let mut scrolls = vec![Keys::RIGHT | Keys::DOWN];
        scrolls.resize(8, Keys::empty());
        assert_eq!(
            positions(&mut view, &scrolls),
            [
                at(2_704, 1_365),
                at(2_710, 1_371),
                at(2_714, 1_375),
                at(2_717, 1_378),
                at(2_719, 1_380),
                at(2_721, 1_382),
                at(2_722, 1_383),
                at(2_723, 1_384),
            ]
        );
    }

    #[test]
    fn the_view_reaches_a_target_to_its_left_and_stops_short_of_one_to_its_right() {
        let mut left = View::new(limits());
        left.step(Keys::LEFT | Keys::UP);
        let mut right = View::new(limits());
        right.step(Keys::RIGHT | Keys::DOWN);
        for _ in 0..40 {
            left.step(Keys::empty());
            right.step(Keys::empty());
        }
        assert_eq!(left.position(), at(2_704 - 24, 1_365 - 24));
        assert_eq!(right.position(), at(2_704 + 21, 1_365 + 21));
    }

    #[test]
    fn opposite_arrows_cancel_and_a_held_arrow_moves_the_target_every_step() {
        let mut still = View::new(limits());
        let all = Keys::all();
        assert_eq!(positions(&mut still, &[all; 4]), [at(2_704, 1_365); 4]);

        let mut held = View::new(limits());
        let steps = positions(&mut held, &[Keys::RIGHT; 60]);
        assert_eq!(steps[1], at(2_710, 1_365));
        assert_eq!(steps[59].x - steps[58].x, 24);
        assert_eq!(steps[59].y, 1_365);
    }

    #[test]
    fn the_target_stays_within_the_limits() {
        let mut view = View::new(limits());
        for _ in 0..600 {
            view.step(Keys::LEFT | Keys::UP);
        }
        assert_eq!(view.position(), at(0, 0));
        for _ in 0..600 {
            view.step(Keys::RIGHT | Keys::DOWN);
        }
        assert_eq!(view.position(), at(5_408 - 3, 2_730 - 3));
    }

    #[test]
    fn a_map_smaller_than_the_picture_stays_in_the_middle_of_it() {
        let small = Limits::of((192, 282));
        assert_eq!(small.middle(), at(-224, -99));
        let mut view = View::new(small);
        for _ in 0..20 {
            view.step(Keys::RIGHT | Keys::DOWN);
        }
        assert_eq!(view.position(), at(-224, -99));
        let wide = Limits::of((1_000, 282));
        assert_eq!(wide.middle(), at(180, -99));
    }
}
