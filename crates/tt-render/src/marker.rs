//! The picture a marker animation shows above an instance: the second record made as the
//! instance goes on its list, after the instance's own polygons or picture.

use tt_formats::markers::MarkerPicture;
use tt_formats::pictures::Rectangle;
use tt_models::{Clip, Polygon, Surface, Vertex};

/// The row, counted from the top of the game's surface, of the row `y` counted from its
/// bottom, as the fills place it.
fn row_from_top(y: i16) -> i16 {
    (Surface::GAME_HEIGHT - 1).cast_signed().wrapping_sub(y)
}

/// The top row, counted from the top of the surface, of the box round the `polygons` a model
/// added, held to the top of `view`. `None`, and so no marker, when the model added none or
/// the box lies outside `view`.
///
/// The box is the bounds of the polygons' corners cut to `view`, and it lies outside when
/// those bounds miss `view` altogether.
pub(crate) fn top_of_model(polygons: &[Polygon], view: Clip) -> Option<i16> {
    let corners = || polygons.iter().flat_map(Polygon::vertices);
    let (lowest_x, highest_x) = (corners().map(|at| at.x).min()?, corners().map(|at| at.x).max()?);
    let (lowest_y, highest_y) = (corners().map(|at| at.y).min()?, corners().map(|at| at.y).max()?);
    let (view_top, view_bottom) = (row_from_top(view.y1), row_from_top(view.y0));
    let (left, right) = (view.x0.max(lowest_x), view.x1.min(highest_x));
    let top = view_top.max(row_from_top(highest_y));
    let bottom = view_bottom.min(row_from_top(lowest_y));
    let outside = left > view.x1 || right < view.x0 || top > view_bottom || bottom < view_top;
    (!outside).then_some(top)
}

/// The top row of a picture model that shows `rectangle` with its middle at `middle`: the
/// middle's row counted from the top of the surface less half the rectangle's height,
/// rounded down, with no part of it cut off.
pub(crate) fn top_of_picture(rectangle: Rectangle, middle: Vertex) -> i16 {
    let row = Surface::GAME_HEIGHT.cast_signed().wrapping_sub(middle.y);
    row.wrapping_sub(half(rectangle.height()))
}

fn half(side: u16) -> i16 {
    i16::try_from(side / 2).unwrap_or(i16::MAX)
}

/// The record of `marker` above an instance drawn at screen column `column` whose box has
/// its top at row `top`, or `None` for a marker of kind `FrameKind::Blend4`, whose record the
/// original leaves with the flags it held before.
///
/// With hh half the height of the marker's rectangle, rounded down, the picture's middle is
/// at row `top` − hh counted from the top of the surface. The record takes `key`, the key of
/// the last record the instance itself added, and the marker's flags alone.
pub(crate) fn record(marker: MarkerPicture, page: u16, key: i32, column: i16, top: i16) -> Option<Polygon> {
    let half_height = half(marker.rectangle.height());
    let above = top.wrapping_sub(half_height.wrapping_mul(2));
    let middle = Vertex {
        x: column,
        y: Surface::GAME_HEIGHT
            .cast_signed()
            .wrapping_sub(above)
            .wrapping_sub(half_height),
    };
    Some(Polygon::picture(
        key,
        marker.flags()?,
        page,
        middle,
        marker.rectangle,
    ))
}

#[cfg(test)]
mod tests {
    use tt_formats::frames::FrameKind;
    use tt_formats::model::FaceFlags;
    use tt_models::{Corners, Paint, Texel};

    use super::*;

    const VIEW: Clip = Clip {
        x0: 48,
        y0: 36,
        x1: 687,
        y1: 515,
    };

    fn triangle(corners: [(i16, i16); 3]) -> Polygon {
        let corner = |(x, y): (i16, i16)| (Vertex { x, y }, Texel::default());
        Polygon::textured(0, 0, FaceFlags::TEXTURED, 0, &Corners::Three(corners.map(corner)))
    }

    #[test]
    fn the_top_of_a_models_box_is_the_row_of_its_highest_corner_held_to_the_view() {
        let low = triangle([(100, 200), (140, 200), (120, 260)]);
        let high = triangle([(100, 250), (140, 250), (120, 300)]);
        assert_eq!(top_of_model(&[low, high], VIEW), Some(551 - 300));
        assert_eq!(top_of_model(&[low], VIEW), Some(551 - 260));
        assert_eq!(top_of_model(&[], VIEW), None, "a model that added no polygon");

        let over = triangle([(100, 500), (140, 500), (120, 540)]);
        assert_eq!(
            top_of_model(&[over], VIEW),
            Some(36),
            "held to the view's top row"
        );
    }

    #[test]
    fn a_box_outside_the_view_shows_no_marker() {
        let at = |x: i16, y: i16| triangle([(x, y), (x + 10, y), (x + 5, y + 10)]);
        assert_eq!(top_of_model(&[at(688, 200)], VIEW), None, "past the right");
        assert!(top_of_model(&[at(687, 200)], VIEW).is_some());
        assert_eq!(top_of_model(&[at(37, 200)], VIEW), None, "before the left");
        assert!(top_of_model(&[at(38, 200)], VIEW).is_some());
        assert_eq!(top_of_model(&[at(100, 516)], VIEW), None, "above the top");
        assert!(top_of_model(&[at(100, 515)], VIEW).is_some());
        assert_eq!(top_of_model(&[at(100, 25)], VIEW), None, "below the bottom");
        assert!(top_of_model(&[at(100, 26)], VIEW).is_some());
    }

    #[test]
    fn the_markers_bottom_row_sits_on_the_top_of_the_box() {
        let marker = MarkerPicture {
            rectangle: Rectangle {
                u0: 10,
                v0: 20,
                u1: 25,
                v1: 30,
            },
            kind: FrameKind::Blend2,
        };
        let made = record(marker, 26, -7, 300, 200).unwrap();
        assert_eq!((made.key(), made.flags().bits()), (-7, 16_410));
        assert_eq!(
            made.vertices()[0],
            Vertex {
                x: 300,
                y: 552 - 200 + 5
            },
            "11 rows: the middle is 5 above the top"
        );
        let Paint::Texture { page, texels } = made.paint() else {
            panic!("a marker is textured");
        };
        assert_eq!(page, 26);
        assert_eq!(texels[..2], [Texel { u: 10, v: 20 }, Texel { u: 25, v: 30 }]);

        let kept = MarkerPicture {
            kind: FrameKind::Blend4,
            ..marker
        };
        assert_eq!(record(kept, 26, 0, 300, 200), None);
    }

    #[test]
    fn a_pictures_top_is_half_its_height_above_its_middle() {
        let rectangle = Rectangle {
            u0: 0,
            v0: 0,
            u1: 57,
            v1: 45,
        };
        let middle = Vertex { x: 300, y: 552 - 240 };
        assert_eq!(top_of_picture(rectangle, middle), 240 - 23);
    }
}
