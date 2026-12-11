//! The flags a level's set-up adds to the faces of some models once the sets are loaded, in
//! place of the flags on the disc.

use tt_formats::model::{FaceFlags, ModelTable};
use tt_formats::objects::TypeNumber;
use tt_formats::pictures::PictureTable;

/// The model the set-up gives a colour of its own, and that colour.
const TINTED: u16 = 576;
const TINT: u8 = 100;

/// The models whose faces the set-up makes blended, as they are on the disc.
const BLENDED: [u16; 6] = [576, 640, 647, 676, 677, 678];

/// The models of a list in the executable, whose faces take no light: 48 in all.
const UNLIT: [(u16, u16); 9] = [
    (72, 84),
    (201, 213),
    (266, 266),
    (349, 356),
    (487, 487),
    (549, 551),
    (676, 678),
    (680, 684),
    (892, 892),
];

/// The models the set-up gives a second light table, with the table.
const TABLES: [(u16, u8); 8] = [
    (576, 1),
    (676, 1),
    (677, 1),
    (678, 1),
    (640, 3),
    (647, 3),
    (978, 2),
    (979, 2),
];

/// The runs of models the last two steps go through: each set's run less its last model.
const RUNS: [(u16, u16); 5] = [(0, 132), (134, 281), (283, 420), (422, 557), (559, 978)];

/// The models whose team faces keep their light.
const TEAM_LIT: [(u16, u16); 8] = [
    (60, 60),
    (72, 84),
    (199, 199),
    (201, 213),
    (337, 337),
    (349, 356),
    (475, 475),
    (676, 678),
];

/// Whether `number` lies in one of `runs`, both ends included.
fn within(runs: &[(u16, u16)], number: u16) -> bool {
    runs.iter()
        .any(|(first, last)| (*first..=*last).contains(&number))
}

/// Changes the faces of `models` and the picture models of `pictures` as a level's set-up does:
///
/// 1. every face of model 576 takes colour 100, and every face of models 576, 640, 647 and
///    676 to 678 is blended; every face of the 48 models of `UNLIT` takes no light;
/// 2. every face of models 576 and 676 to 678 takes light table 1 as its second, of models
///    640 and 647 table 3, and of model 978 table 2. For a model drawn as a flat picture the
///    picture's face takes the table and the model is left as it is. Model 979, the last of
///    its set's run, takes nothing;
/// 3. the team faces of every model of the runs take no light, except those of models 60,
///    72 to 84, 199, 201 to 213, 337, 349 to 356, 475 and 676 to 678.
///
/// No drawing sees the flags of models 640 and 647, water's splash and drop: each of their
/// makers starts a picture animation, and every frame of those sets the face's flags to
/// [`FaceFlags::PICTURE`] alone, a solid copy.
pub fn set_up(models: &mut ModelTable, pictures: &mut PictureTable) {
    let in_runs = |number: u16| within(&RUNS, number);
    let mut add = |number: u16, flags: FaceFlags, colour: Option<u8>| {
        if let Some(model) = TypeNumber::new(number).and_then(|number| models.model_mut(number)) {
            for face in model.faces_mut() {
                face.flags |= flags;
                face.colour = colour.unwrap_or(face.colour);
            }
        }
    };
    add(TINTED, FaceFlags::BLENDED, Some(TINT));
    for number in BLENDED {
        add(number, FaceFlags::BLENDED, None);
    }
    for number in UNLIT.iter().flat_map(|(first, last)| *first..=*last) {
        add(number, FaceFlags::NO_LIGHT, None);
    }
    let tabled = TABLES.iter().filter(|(number, _)| in_runs(*number));
    for (number, flags) in tabled.filter_map(|(number, table)| {
        Some((TypeNumber::new(*number)?, FaceFlags::empty().with_table_b(*table)))
    }) {
        if let Some(picture) = pictures.of_type_mut(number) {
            picture.add_flags(flags);
        } else {
            add(number.get(), flags, None);
        }
    }
    for number in RUNS.iter().flat_map(|(first, last)| *first..=*last) {
        if within(&TEAM_LIT, number) {
            continue;
        }
        if let Some(model) = TypeNumber::new(number).and_then(|number| models.model_mut(number)) {
            let team = model.team_faces();
            for face in model.faces_mut().iter_mut().take(team) {
                face.flags |= FaceFlags::NO_LIGHT;
            }
        }
    }
}
