//! The lists polygons wait on until they are sorted and drawn.

#[cfg(test)]
mod tests;

use tt_formats::frames::Frame;
use tt_formats::model::Model;
use tt_formats::pictures::Picture;

use crate::build::{self, Placement, Scene, Square};
use crate::chrome::Chrome;
use crate::clip::Clip;
use crate::error::Unsupported;
use crate::flat::{self, Shown};
use crate::polygon::{Polygon, Vertex};

tt_formats::raw_enum! {
    /// One of the four polygon lists of `tanktics.exe`, by the number a model's drawing
    /// parameters name it with, in the order they are drawn.
    pub enum ListNumber(u8) as "polygon list" {
        /// List 1, of 1,024 polygons, drawn first and unsorted: the liquids, the
        /// part-o-matic's rings and the switches.
        Under = 1,
        /// List 2, of 512 polygons: the shadows on dry ground. Shadows on liquid go on
        /// [`Sorted`](Self::Sorted).
        Shadows = 2,
        /// List 3, of 6,144 polygons, sorted by depth: every other model, the bolts and the
        /// shadows on liquid.
        Sorted = 3,
        /// List 4, of 128 polygons, drawn last: the marker pictures only.
        Markers = 4,
    }
}

impl ListNumber {
    /// How many polygons the list holds.
    #[must_use]
    pub const fn capacity(self) -> usize {
        match self {
            Self::Under => 1_024,
            Self::Shadows => 512,
            Self::Sorted => 6_144,
            Self::Markers => 128,
        }
    }
}

/// A list of polygons with a fixed capacity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolygonList {
    capacity: usize,
    polygons: Vec<Polygon>,
}

impl PolygonList {
    /// An empty list with the capacity of list `number`.
    #[must_use]
    pub fn new(number: ListNumber) -> Self {
        Self {
            capacity: number.capacity(),
            polygons: Vec::new(),
        }
    }

    /// A list of the largest capacity that holds `polygons`.
    #[cfg(test)]
    pub(crate) fn holding(polygons: Vec<Polygon>) -> Self {
        Self {
            polygons,
            ..Self::new(ListNumber::Sorted)
        }
    }

    /// The polygons, in the order they were added or, after [`PolygonList::sort`], the order
    /// they are drawn in.
    #[must_use]
    pub fn polygons(&self) -> &[Polygon] {
        &self.polygons
    }

    /// Whether the list has no room left.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.polygons.len() >= self.capacity
    }

    /// Empties the list.
    pub fn clear(&mut self) {
        self.polygons.clear();
    }

    /// Adds the polygons of `model` as the original does.
    ///
    /// The model's vertices go through the view and the placement's matrix. Its faces are taken
    /// from the last to the first; a face whose first three corners do not turn the right way
    /// on the surface is left out, and each of the others becomes a polygon with a shade row
    /// from the light and a depth key from its vertices. When the list fills, the faces not yet
    /// reached are dropped, as they are in the original.
    ///
    /// A placement with a cut gives the triangles of each face's part at or above the height.
    /// A face is cut into at most three, and the list takes them while it has room.
    ///
    /// # Errors
    ///
    /// [`Unsupported`] when the model is a flat picture. The list is left as it was.
    pub fn add(&mut self, scene: &Scene, placement: &Placement, model: &Model) -> Result<(), Unsupported> {
        self.extend(scene, placement, model, None)
    }

    /// Adds the polygons of `model` as [`PolygonList::add`] does, for a chrome instance: the
    /// faces `chrome` covers are re-textured.
    ///
    /// Faces are taken from the last to the first, and the first ones taken, as many as
    /// `chrome` covers, are re-textured. A re-textured polygon takes the chrome's page,
    /// coordinates from the normals of its vertices ([`chrome_texel`](crate::chrome_texel)),
    /// [`COLOURED`](tt_formats::model::FaceFlags::COLOURED) and
    /// [`NO_LIGHT`](tt_formats::model::FaceFlags::NO_LIGHT), and the shade row 24 past the
    /// placement's first.
    ///
    /// # Errors
    ///
    /// [`Unsupported`] when the model is a flat picture, or the chrome's table has fewer
    /// normals than the model has vertices. The list is left as it was.
    pub fn add_chromed(
        &mut self,
        scene: &Scene,
        placement: &Placement,
        model: &Model,
        chrome: Chrome<'_>,
    ) -> Result<(), Unsupported> {
        self.extend(scene, placement, model, Some(chrome))
    }

    fn extend(
        &mut self,
        scene: &Scene,
        placement: &Placement,
        model: &Model,
        chrome: Option<Chrome<'_>>,
    ) -> Result<(), Unsupported> {
        let room = self.capacity.saturating_sub(self.polygons.len());
        self.polygons
            .extend(build::polygons(scene, placement, model, chrome)?.take(room));
        Ok(())
    }

    /// Adds `picture` with its middle at `at` on the surface, as the original
    /// does for a picture model, and says whether the picture reaches `view`. A picture that
    /// lies wholly outside the columns and rows of `view` is dropped, and one that reaches
    /// them is one record, which a full list has no room for.
    ///
    /// The record's flags are the picture's joined with the placement's and its page is
    /// counted from the placement's first page. Its key is [`Scene::point_key`] of the
    /// placement's position, so a picture sorts as one point.
    ///
    /// # Errors
    ///
    /// [`Unsupported`] when the placement asks for a cut. The list is left as it was.
    pub fn add_picture(
        &mut self,
        scene: &Scene,
        placement: &Placement,
        picture: &Picture,
        at: Vertex,
        view: Clip,
    ) -> Result<bool, Unsupported> {
        if placement.cut.is_some() {
            return Err(Unsupported::CutAtHeight);
        }
        Ok(self.add_shown(scene, placement, Shown::whole(picture), at, view))
    }

    /// Adds `picture` as [`PolygonList::add_picture`] does while it shows `frame` of a
    /// picture animation: the record has the frame's rectangle and the flags of
    /// its kind, on the picture's own page. The original never cuts a picture model, and
    /// neither does this.
    pub fn add_frame(
        &mut self,
        scene: &Scene,
        placement: &Placement,
        (picture, frame): (&Picture, Frame),
        at: Vertex,
        view: Clip,
    ) -> bool {
        self.add_shown(scene, placement, Shown::frame(picture, frame), at, view)
    }

    fn add_shown(
        &mut self,
        scene: &Scene,
        placement: &Placement,
        shown: Shown,
        at: Vertex,
        view: Clip,
    ) -> bool {
        if !flat::in_view(shown.rectangle, at, view) {
            return false;
        }
        self.push(flat::record_of(scene, placement, shown, at));
        true
    }

    /// Adds the one face of `square` as the original does, and says whether a
    /// polygon went on: none does when the face is turned away or the list is full.
    ///
    /// The shade row is the placement's first, which is right for a face whose fill reads no
    /// shade row, as a shadow's does.
    pub fn add_square(&mut self, scene: &Scene, placement: &Placement, square: &Square) -> bool {
        build::square(scene, placement, square).is_some_and(|polygon| self.push(polygon))
    }

    /// Adds one polygon made outside a model, as the routines that put a record on a list
    /// directly do, and says whether the list had room for it.
    pub fn push(&mut self, polygon: Polygon) -> bool {
        let room = !self.is_full();
        if room {
            self.polygons.push(polygon);
        }
        room
    }

    /// Sorts the list by key, lowest first, which is the order the polygons are drawn in: the
    /// furthest from the viewer first.
    ///
    /// Polygons with equal keys come out in the order the original's quicksort leaves them.
    /// That sort shares its rising index between its recursive calls, so after sorting the
    /// lower part of a range it carries on from where the inner call stopped.
    pub fn sort(&mut self) {
        let count = self.polygons.len();
        if count > 1 {
            Sorter { rising: 0 }.sort(&mut self.polygons, 0, count);
        }
    }
}

/// The original's quicksort and the one index it shares between its calls.
struct Sorter {
    rising: usize,
}

impl Sorter {
    /// Sorts the entries from `first` up to one short of `end`. The falling index is held as
    /// one past the entry it stands on, so that it can step below entry 0.
    fn sort(&mut self, polygons: &mut [Polygon], mut first: usize, end: usize) {
        loop {
            let pivot = polygons[usize::midpoint(first, end - 1)].key;
            let mut falling = end;
            self.rising = first;
            while self.rising < falling {
                while polygons[self.rising].key < pivot {
                    self.rising += 1;
                }
                while polygons[falling - 1].key > pivot {
                    falling -= 1;
                }
                if self.rising >= falling {
                    break;
                }
                polygons.swap(self.rising, falling - 1);
                self.rising += 1;
                falling -= 1;
            }
            if first + 1 < falling {
                self.sort(polygons, first, falling);
            }
            if self.rising + 1 >= end {
                return;
            }
            first = self.rising;
        }
    }
}
