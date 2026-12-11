//! Sets the chrome up for each era on the models of a player's own image of the retail CD.
//! The tests are ignored unless asked for, and take the image from `OPENTANK_IMAGE`, the
//! path of an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-world -- --ignored
//! ```
//!
//! Only counts of what was set up are asserted; no game data lives here.

mod common;

use tt_disc::testutil::real;
use tt_formats::era::EraSet;
use tt_formats::model::{FaceFlags, Model, ModelTable};
use tt_formats::objects::TypeNumber;
use tt_world::chrome::Chromed;

/// How many models are chromed for a keyboard player of each era's set, with no player of
/// the future beside it: the era's own and the bubble.
const CHROMED: [usize; EraSet::ALL.len()] = [56, 61, 46, 49, 54];

/// How many models of each era's set have a team face that the sort moves from the start
/// of the face list, so that the count taken before the sort covers other faces.
const TEAM_FACES_MOVED: [usize; EraSet::ALL.len()] = [1, 1, 0, 0, 0];

/// The colour of the faces a team colour is written over.
const TEAM_FACE_COLOUR: u8 = 102;

/// Whether the first faces of `model`, as many as it has team faces, are all team faces.
fn leads_with_its_team_faces(model: &Model) -> bool {
    let takes = |face: &tt_formats::model::Face| {
        face.colour == TEAM_FACE_COLOUR && !face.flags.contains(FaceFlags::TEXTURED)
    };
    model.faces().iter().take(model.team_faces()).all(takes)
}

fn every_model(models: &ModelTable) -> impl Iterator<Item = &Model> {
    (0..=u16::MAX).map_while(|number| TypeNumber::new(number).and_then(|number| models.model(number)))
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn each_era_chromes_its_models_and_the_sort_keeps_the_team_face_counts() {
    let models = ModelTable::read(&real::pack()).expect("the models parse");
    assert!(every_model(&models).all(leads_with_its_team_faces));
    let before: Vec<usize> = every_model(&models).map(Model::team_faces).collect();
    let (mut chromed, mut moved) = (Vec::new(), Vec::new());
    for era in EraSet::ALL {
        let mut sorted = models.clone();
        let set_up = Chromed::of_eras(&mut sorted, Some(era), false);
        chromed.push(set_up.len());
        let after: Vec<usize> = every_model(&sorted).map(Model::team_faces).collect();
        assert_eq!(after, before, "{era:?}");
        let misled = |model: &&Model| !leads_with_its_team_faces(model);
        moved.push(every_model(&sorted).filter(misled).count());
    }
    assert_eq!(chromed, CHROMED);
    assert_eq!(moved, TEAM_FACES_MOVED);
    let with_future = Chromed::of_eras(&mut models.clone(), None, true);
    assert_eq!(with_future.len(), 3, "the crane's two and the bubble");
}
