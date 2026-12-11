use super::*;
use crate::testutil::{TestFace, TestModel, model_item};

const HEADER: usize = 8;
const OFFSET: usize = 4;
const RECORD: usize = 14;
const POINT: usize = 6;
const FACE: usize = 25;

fn face(flags: u16, normal: [i16; 3], corners: &[(u16, u8, u8)]) -> TestFace {
    TestFace {
        colour: 9,
        flags,
        page: u16::from(flags == 2),
        normal,
        corners: corners.to_vec(),
    }
}

/// A square of two triangles and one four-sided face, and a second model of one triangle.
fn models() -> Vec<TestModel> {
    let square = TestModel {
        flag_mask: u16::MAX,
        vertices: vec![[0, 0, 0], [10, 0, 0], [10, 0, 10], [0, 0, 10]],
        faces: vec![
            face(0, [0, 1, 0], &[(0, 0, 0), (1, 0, 0), (2, 0, 0)]),
            face(2, [0, 2, 0], &[(0, 1, 2), (2, 3, 4), (3, 5, 6)]),
            face(2, [0, 3, 0], &[(0, 1, 2), (1, 3, 4), (2, 5, 6), (3, 7, 8)]),
        ],
    };
    let wedge = TestModel {
        flag_mask: 2,
        vertices: vec![[-1, -2, -3], [4, 5, 6], [7, 8, 9]],
        faces: vec![face(0, [0, 0, 32_767], &[(2, 0, 0), (1, 0, 0), (0, 0, 0)])],
    };
    vec![square, wedge]
}

/// Where the parts of [`models`] start in its item.
struct Places {
    records: usize,
    points: usize,
    lists: usize,
    faces: usize,
}

const PLACES: Places = {
    let records = HEADER + 2 * OFFSET;
    let points = records + 2 * RECORD;
    let lists = points + (7 + 4) * POINT;
    Places {
        records,
        points,
        lists,
        faces: lists + 4 * OFFSET,
    }
};

fn patched(at: usize, bytes: &[u8]) -> Result<ModelSet, Error> {
    let mut item = model_item(&models());
    item[at..at + bytes.len()].copy_from_slice(bytes);
    ModelSet::parse(&item)
}

fn face_fault(model: usize, face: usize, fault: FaceFault) -> Result<ModelSet, Error> {
    Err(Error::Face { model, face, fault })
}

#[test]
fn an_item_parses_to_its_models() {
    let item = model_item(&models());
    assert_eq!(item.len(), PLACES.faces + 4 * FACE);
    let set = ModelSet::parse(&item).unwrap();
    let [square, wedge] = set.models() else {
        panic!("two models")
    };
    assert_eq!(square.flag_mask(), FaceFlags::all());
    assert_eq!(square.vertices().len(), 4);
    assert_eq!(square.vertices()[2], Point { x: 10, y: 0, z: 10 });
    let [flat, triangle, four] = square.faces() else {
        panic!("three faces")
    };
    assert_eq!((flat.colour, flat.flags, flat.page), (9, FaceFlags::empty(), 0));
    assert_eq!(flat.normal, Point { x: 0, y: 1, z: 0 });
    assert_eq!((flat.sides(), flat.corners().len()), (Sides::Three, 3));
    assert_eq!((triangle.flags, triangle.page), (FaceFlags::TEXTURED, 1));
    assert_eq!(
        triangle.corners()[2],
        Corner {
            vertex: 3,
            u: 5,
            v: 6
        }
    );
    assert_eq!(four.sides(), Sides::Four);
    assert_eq!(
        four.corners()[3],
        Corner {
            vertex: 3,
            u: 7,
            v: 8
        }
    );
    assert_eq!(four.normal, Point { x: 0, y: 3, z: 0 });

    assert_eq!(wedge.flag_mask(), FaceFlags::TEXTURED);
    assert_eq!(wedge.vertices()[0], Point { x: -1, y: -2, z: -3 });
    assert_eq!(
        wedge.faces()[0].normal,
        Point {
            x: 0,
            y: 0,
            z: 32_767
        }
    );
    assert_eq!(wedge.faces()[0].corners()[0].vertex, 2);
}

#[test]
fn an_item_with_no_models_is_its_header() {
    let item = model_item(&[]);
    assert_eq!(item, b"3DE0\0\0\0\0");
    assert_eq!(ModelSet::parse(&item).unwrap().models(), []);
}

#[test]
fn the_sets_take_the_five_items() {
    let items: Vec<usize> = EraSet::ALL.into_iter().map(ModelSet::item).collect();
    assert_eq!(items, [1, 2, 3, 4, 0]);
}

#[test]
fn a_table_finds_a_types_model_in_its_set() {
    let marked = |x: i16, count: usize| {
        let model = TestModel {
            vertices: vec![[x, 0, 0]],
            ..TestModel::default()
        };
        ModelSet::parse(&model_item(&vec![model; count])).unwrap()
    };
    let table = ModelTable::new([
        marked(1, 2),
        marked(2, 1),
        marked(3, 0),
        marked(4, 1),
        marked(5, 3),
    ]);
    let x_of = |number: u16| {
        let number = TypeNumber::try_from(number).unwrap();
        table.model(number).map(|model| model.vertices()[0].x)
    };
    assert_eq!(x_of(1), Some(1));
    assert_eq!(x_of(2), None);
    assert_eq!(x_of(134), Some(2));
    assert_eq!(x_of(283), None);
    assert_eq!(x_of(422), Some(4));
    assert_eq!(x_of(561), Some(5));
    assert_eq!(x_of(562), None);
    assert_eq!(x_of(980), None);
    assert_eq!(table.set(EraSet::Shared).models().len(), 3);
}

#[test]
fn a_table_reads_the_five_sets_from_a_pack() {
    use crate::kali::Pack;
    use crate::testutil::kali;

    let item = |count: usize| model_item(&vec![TestModel::default(); count]);
    let items = [item(5), item(1), item(2), item(3), item(4)];
    let items: Vec<&[u8]> = items.iter().map(Vec::as_slice).collect();
    let mut chunks: Vec<&[&[u8]]> = vec![&[]; usize::from(Chunk::Models.raw())];
    chunks.push(&items);
    let bytes = kali(&chunks, &[]);
    let table = ModelTable::read(&Pack::parse(&bytes).unwrap()).unwrap();
    let counts = EraSet::ALL.map(|set| table.set(set).models().len());
    assert_eq!(counts, [1, 2, 3, 4, 5]);

    let empty = kali(&[], &[]);
    assert!(ModelTable::read(&Pack::parse(&empty).unwrap()).is_err());
}

#[test]
fn normals_come_in_any_order() {
    let normal_at = |face: usize| PLACES.faces + face * FACE + 7;
    let mut item = model_item(&models());
    item[normal_at(0)] = 6;
    item[normal_at(2)] = 4;
    let set = ModelSet::parse(&item).unwrap();
    let normals: Vec<i16> = set.models()[0].faces().iter().map(|face| face.normal.y).collect();
    assert_eq!(normals, [3, 2, 1]);
}

#[test]
fn a_triangle_drops_what_its_fourth_slot_holds() {
    let face = PLACES.faces + FACE;
    let mut item = model_item(&models());
    item[face + 9 + 6] = 200;
    item[face + 17 + 6] = 77;
    assert_eq!(ModelSet::parse(&item), ModelSet::parse(&model_item(&models())));
}

#[test]
fn the_start_of_an_item_is_checked() {
    assert_eq!(patched(0, b"3DE1"), Err(Error::Magic(*b"3DE1")));
    let item = model_item(&models());
    assert!(matches!(ModelSet::parse(&item[..6]), Err(Error::Truncated(_))));
    assert!(matches!(ModelSet::parse(&item[..12]), Err(Error::Truncated(_))));
    assert!(matches!(
        patched(4, &[255, 255, 255, 255]),
        Err(Error::Truncated(_))
    ));
}

#[test]
fn every_part_must_start_where_the_one_before_ends() {
    let offset = |model, part, found, expected| {
        Err(Error::Offset {
            model,
            part,
            found,
            expected,
        })
    };
    let le = |value: usize| u32::try_from(value).unwrap().to_le_bytes();
    let Places {
        records,
        points,
        lists,
        faces,
    } = PLACES;
    assert_eq!(
        patched(HEADER + OFFSET, &le(records)),
        offset(1, Part::Record, records, records + RECORD)
    );
    assert_eq!(
        patched(records + 6, &le(points + 1)),
        offset(0, Part::Points, points + 1, points)
    );
    assert_eq!(
        patched(records + RECORD + 6, &le(points)),
        offset(1, Part::Points, points, points + 7 * POINT)
    );
    assert_eq!(
        patched(records + 10, &le(lists + OFFSET)),
        offset(0, Part::FaceList, lists + OFFSET, lists)
    );
    assert_eq!(
        patched(lists + OFFSET, &le(faces + 2 * FACE)),
        offset(0, Part::Face(1), faces + 2 * FACE, faces + FACE)
    );
    assert_eq!(
        patched(lists + 3 * OFFSET, &le(faces)),
        offset(1, Part::Face(0), faces, faces + 3 * FACE)
    );
}

#[test]
fn the_item_ends_on_its_last_face() {
    let mut item = model_item(&models());
    let whole = item.len();
    assert_eq!(
        ModelSet::parse(&item[..whole - 1]),
        Err(Error::Truncated(Truncated {
            offset: whole - FACE,
            needed: FACE
        }))
    );
    item.extend([0, 0]);
    assert_eq!(ModelSet::parse(&item), Err(Error::Trailing(2)));
}

#[test]
fn a_model_needs_a_normal_for_every_face() {
    assert_eq!(
        patched(PLACES.records + 2, &[8, 0]),
        Err(Error::PointCount {
            model: 0,
            points: 7,
            faces: 8
        })
    );
}

#[test]
fn a_face_is_checked_against_its_model() {
    let face = |number: usize| PLACES.faces + number * FACE;
    assert_eq!(
        patched(face(1) + 3, &[5, 0]),
        face_fault(0, 1, FaceFault::VertexCount(5))
    );
    assert_eq!(
        patched(face(1) + 3, &[2, 0]),
        face_fault(0, 1, FaceFault::VertexCount(2))
    );
    let normal = |normal| FaceFault::Normal {
        normal,
        vertices: 4,
        last: 6,
    };
    assert_eq!(patched(face(0) + 7, &[3, 0]), face_fault(0, 0, normal(3)));
    assert_eq!(patched(face(2) + 7, &[7, 0]), face_fault(0, 2, normal(7)));
    assert_eq!(
        patched(face(1) + 7, &[4, 0]),
        face_fault(0, 1, FaceFault::SharedNormal(4))
    );
    assert_eq!(
        patched(face(2) + 9 + 6, &[4, 0]),
        face_fault(
            0,
            2,
            FaceFault::Vertex {
                vertex: 4,
                vertices: 4
            }
        )
    );
    assert_eq!(
        patched(face(3) + 9, &[3, 0]),
        face_fault(
            1,
            0,
            FaceFault::Vertex {
                vertex: 3,
                vertices: 3
            }
        )
    );
}

#[test]
fn a_face_with_no_texture_holds_no_page_or_coordinates() {
    let face = PLACES.faces;
    assert_eq!(
        patched(face + 5, &[1, 0]),
        face_fault(0, 0, FaceFault::UnusedTexture)
    );
    assert_eq!(
        patched(face + 17 + 5, &[1]),
        face_fault(0, 0, FaceFault::UnusedTexture)
    );
    assert!(patched(face + 17 + 6, &[1]).is_ok());
}

#[test]
fn the_errors_read_as_sentences() {
    let message = |result: Result<ModelSet, Error>| result.unwrap_err().to_string();
    assert_eq!(
        message(patched(0, b"KALI")),
        "the item starts with [75, 65, 76, 73]; a model item starts with \"3DE0\""
    );
    assert_eq!(
        message(patched(PLACES.records + 10, &[0, 0, 0, 0])),
        "the face list of model 0 is at offset 0; it should be at 110"
    );
    assert_eq!(
        message(patched(PLACES.faces + 7, &[9, 0])),
        "face 0 of model 0: its normal is point 9; the model's normals are points 4 to 6"
    );
    assert_eq!(
        message(patched(PLACES.faces + 3, &[0, 0])),
        "face 0 of model 0: it has 0 vertices; a face has 3 or 4"
    );
}

#[test]
fn the_team_faces_are_counted_as_the_model_is_read_and_a_sort_keeps_the_count() {
    let coloured = |colour: u8, flags: u16| TestFace {
        colour,
        ..face(flags, [0; 3], &[(0, 0, 0), (1, 0, 0), (2, 0, 0)])
    };
    let faces = vec![
        coloured(102, 0),
        coloured(102, 0),
        coloured(9, 0),
        coloured(102, 0),
    ];
    let item = model_item(&[
        TestModel {
            flag_mask: u16::MAX,
            vertices: vec![[0; 3], [1, 0, 0], [0, 1, 0]],
            faces,
        },
        TestModel {
            flag_mask: u16::MAX,
            vertices: vec![[0; 3], [1, 0, 0], [0, 1, 0]],
            faces: vec![coloured(102, FaceFlags::TEXTURED.bits()), coloured(102, 0)],
        },
    ]);
    let set = ModelSet::parse(&item).unwrap();
    assert_eq!(
        set.models()[0].team_faces(),
        2,
        "up to the first face of another colour"
    );
    assert_eq!(set.models()[1].team_faces(), 0, "a textured face ends the run");

    let mut sorted = set.models()[0].clone();
    sorted.sort_faces_by_key(|face, _| face.colour);
    assert_eq!(sorted.faces()[0].colour, 9);
    assert_eq!(
        sorted.team_faces(),
        2,
        "the count then starts from the new first face"
    );
}
