//! The chrome of a level: which models can be re-textured and the normals they are
//! re-textured from, and the animations that say how many of an instance's faces the
//! re-texturing covers.

mod animation;
#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::collections::BTreeMap;

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::level;
use tt_formats::model::{Face, Model, ModelTable, Point};
use tt_formats::objects::TypeNumber;
use tt_maths::{length, over, rounded, unit};

pub use animation::{ChromeAnimation, Retexture, faces_covered};

use crate::world::LOCAL_PLAYER;

/// The models the chrome set-up chromes for one era.
struct EraChrome {
    /// The runs of models whose face lists it sorts, each by its first and last model.
    sorted: &'static [(u16, u16)],
    /// The one model it chromes as it stands.
    unsorted: Option<u16>,
}

/// What the set-up chromes for the era of the player at the keyboard, by the era's set.
const BY_ERA: [EraChrome; EraSet::ALL.len()] = [
    EraChrome {
        sorted: &[(0, 53)],
        unsorted: Some(60),
    },
    EraChrome {
        sorted: &[(134, 192)],
        unsorted: Some(199),
    },
    EraChrome {
        sorted: &[(283, 326)],
        unsorted: Some(337),
    },
    EraChrome {
        sorted: &[(422, 468)],
        unsorted: Some(475),
    },
    EraChrome {
        sorted: &[(559, 565), (834, 879)],
        unsorted: None,
    },
];

/// The models chromed when any player is of the future.
const FUTURE_CRANE: [u16; 2] = [486, 487];

/// The bubble, which is chromed on every level.
const BUBBLE: u16 = 680;

/// The float at the heart of [`normals`]: what a normal longer than 1 is scaled by.
const LONG_NORMAL: f32 = 0.849_990_84;

/// The low 16 bits of a value, as a signed number.
fn low(value: i32) -> i16 {
    let [a, b, ..] = value.to_le_bytes();
    i16::from_le_bytes([a, b])
}

/// The key a face is sorted by on the y axis: 512 times the mean y of its corners, whose
/// sum wraps at 16 bits.
fn height_key(face: &Face, vertices: &[Point]) -> i32 {
    let corners = face.corners();
    let sum = corners.iter().fold(0_i16, |sum, corner| {
        sum.wrapping_add(vertices[usize::from(corner.vertex)].y)
    });
    let count = if corners.len() == 3 { 3.0 } else { 4.0 };
    rounded(f64::from(sum) * 512.0 / (count * f64::from(Fixed::ONE.0)) * f64::from(Fixed::ONE.0))
}

/// Sorts the faces of `model` as the original does: highest mean y first, faces of the same
/// key in the order they had. The drawing takes the faces from the last, so the faces a
/// re-texturing covers first are the lowest.
pub fn sort_faces(model: &mut Model) {
    model.sort_faces_by_key(|face, vertices| Reverse(height_key(face, vertices)));
}

/// The table of normals made for `model`, one for each vertex.
///
/// A vertex's normal is the sum of twice the normal of every face, once for each corner of
/// the face that uses the vertex. A vertex one corner uses also gains the unit vector of
/// twice its position, so it leans out from the model's origin. The sum is brought to a
/// length of 65,536 unless its length is 0, scaled by 0.84999084 when that length was
/// above 65,536, and each axis is halved and kept to 16 bits.
#[must_use]
pub fn normals(model: &Model) -> Vec<[i16; 3]> {
    let vertices = model.vertices();
    let mut sums = vec![([0_i32; 3], 0_u8); vertices.len()];
    for face in model.faces() {
        let normal = [face.normal.x, face.normal.y, face.normal.z].map(|axis| 2 * i32::from(axis));
        for corner in face.corners() {
            let (sum, corners) = &mut sums[usize::from(corner.vertex)];
            *sum = [0, 1, 2].map(|axis| sum[axis].wrapping_add(normal[axis]));
            *corners = corners.wrapping_add(1);
        }
    }
    let entry = |(vertex, (mut sum, corners)): (&Point, ([i32; 3], u8))| {
        if corners == 1 {
            let out = [vertex.x, vertex.y, vertex.z].map(|axis| 2 * i32::from(axis));
            let (unit, _) = unit(out);
            sum = [0, 1, 2].map(|axis| sum[axis].wrapping_add(unit[axis]));
        }
        let length = length(sum);
        let mut unit = if length == 0 { sum } else { over(sum, length) };
        if length > Fixed::ONE.0 {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the axis is made a single-precision float"
            )]
            let scaled = |axis: i32| rounded(f64::from(axis as f32) * f64::from(LONG_NORMAL));
            unit = unit.map(scaled);
        }
        unit.map(|axis| low(axis.div_euclid(2)))
    };
    vertices.iter().zip(sums).map(entry).collect()
}

/// The chromed models of a level, each with its table of normals, one a vertex. The
/// original could also build a table a face, but never does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Chromed {
    normals: BTreeMap<u16, Vec<[i16; 3]>>,
}

impl Chromed {
    /// No chromed model.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// The chrome set-up of a level with these players.
    ///
    /// The models of the era of the player at the keyboard are chromed, and all but the
    /// last of them have their faces sorted in `models`. Models 486 and 487 are chromed
    /// when any player is of the future, and model 680, the bubble, always.
    #[must_use]
    pub fn set_up(models: &mut ModelTable, players: &[level::Player]) -> Self {
        let era = |player: &level::Player| player.era_set().ok();
        let keyboard = players.get(LOCAL_PLAYER.index()).and_then(|player| {
            player
                .era_set()
                .inspect_err(|unknown| {
                    tt_formats::unknown_id!(
                        tt_formats::report::Scope::Level,
                        wanted "era",
                        unknown.value,
                        key = (),
                        stage = "chrome set-up",
                        player = LOCAL_PLAYER.raw()
                    );
                })
                .ok()
        });
        let future = players.iter().any(|player| era(player) == Some(EraSet::Future));
        Self::of_eras(models, keyboard, future)
    }

    /// The set-up for a keyboard player of `keyboard`, with or without a player of the
    /// future.
    #[must_use]
    pub fn of_eras(models: &mut ModelTable, keyboard: Option<EraSet>, future: bool) -> Self {
        let mut chromed = Vec::new();
        if let Some(era) = keyboard {
            let EraChrome { sorted, unsorted } = &BY_ERA[era.index()];
            for number in sorted.iter().flat_map(|(first, last)| *first..=*last) {
                if let Some(model) = TypeNumber::new(number).and_then(|number| models.model_mut(number)) {
                    sort_faces(model);
                }
                chromed.push(number);
            }
            chromed.extend(*unsorted);
        }
        if future {
            chromed.extend(FUTURE_CRANE);
        }
        chromed.push(BUBBLE);
        let table = |number: u16| {
            let model = models.model(TypeNumber::new(number)?)?;
            Some((number, normals(model)))
        };
        Self {
            normals: chromed.into_iter().filter_map(table).collect(),
        }
    }

    /// The normals of model `number`, one for each vertex, or `None` for a model that is
    /// not chromed. The original would read the normals of such a model from no table.
    #[must_use]
    pub fn normals(&self, number: TypeNumber) -> Option<&[[i16; 3]]> {
        self.normals.get(&number.get()).map(Vec::as_slice)
    }

    /// How many models are chromed.
    #[must_use]
    pub fn len(&self) -> usize {
        self.normals.len()
    }

    /// Whether no model is chromed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.normals.is_empty()
    }
}
