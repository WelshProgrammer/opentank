//! 3D models: the tanks, their parts, the buildings and the other solid objects, as items
//! marked `3DE0`.
//!
//! An item has four parts with nothing between them: the header and one offset for each model,
//! one 14-byte record for each model, every model's points and then every model's face list,
//! and the faces at 25 bytes each.

#[cfg(test)]
mod tests;

use std::convert::Infallible;
use std::ops::Range;

use crate::bytes::{Reader, Truncated, to_usize};
use crate::era::EraSet;
use crate::kali::{Chunk, ItemError, Pack};
use crate::objects::TypeNumber;
use crate::parse::Parse;
use crate::record::{self, Fields, Record};

/// The four characters an item starts with.
const MAGIC: [u8; 4] = *b"3DE0";

/// Bytes in one entry of a face list: the offset of a face.
const FACE_OFFSET_BYTES: usize = 4;

/// Why a model item could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The item ends before something it should hold.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// The item does not start with `3DE0`.
    #[error("the item starts with {0:?}; a model item starts with \"3DE0\"")]
    Magic([u8; 4]),
    /// A part of the item is not where the parts before it end.
    #[error("{part} of model {model} is at offset {found}; it should be at {expected}")]
    Offset {
        /// The model.
        model: usize,
        /// Which part of the model.
        part: Part,
        /// Where the item says it is.
        found: usize,
        /// Where it should be.
        expected: usize,
    },
    /// A model has fewer points than faces, so its faces cannot each have a normal.
    #[error("model {model} has {points} points for {faces} faces; each face needs a normal of its own")]
    PointCount {
        /// The model.
        model: usize,
        /// Its point count.
        points: u16,
        /// Its face count.
        faces: u16,
    },
    /// A face is wrong.
    #[error("face {face} of model {model}: {fault}")]
    Face {
        /// The model.
        model: usize,
        /// The face's position in the model's list.
        face: usize,
        /// What is wrong with it.
        fault: FaceFault,
    },
    /// Bytes follow the last face.
    #[error("{0} bytes follow the last face")]
    Trailing(usize),
}

/// A part of a model that the item places by an offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The model's 14-byte record.
    Record,
    /// The model's points.
    Points,
    /// The model's list of face offsets.
    FaceList,
    /// One face of the model, by its position in the list.
    Face(usize),
}

impl std::fmt::Display for Part {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Record => f.write_str("the record"),
            Self::Points => f.write_str("the points"),
            Self::FaceList => f.write_str("the face list"),
            Self::Face(face) => write!(f, "face {face}"),
        }
    }
}

/// What can be wrong with a face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FaceFault {
    /// The face has neither three nor four vertices.
    #[error("it has {0} vertices; a face has 3 or 4")]
    VertexCount(u16),
    /// The face's normal is a vertex or a point the model does not have.
    #[error("its normal is point {normal}; the model's normals are points {vertices} to {last}")]
    Normal {
        /// The index the face gives.
        normal: u16,
        /// How many vertices the model has, which is the index of its first normal.
        vertices: usize,
        /// The index of the model's last point.
        last: usize,
    },
    /// The face's normal is also the normal of an earlier face.
    #[error("its normal, point {0}, is also the normal of an earlier face")]
    SharedNormal(u16),
    /// A vertex index names a normal or a point the model does not have.
    #[error("vertex {vertex} is past the model's {vertices} vertices")]
    Vertex {
        /// The index.
        vertex: u16,
        /// How many vertices the model has.
        vertices: usize,
    },
    /// A face with no texture names a page or holds texture coordinates.
    #[error("it has no texture and its page and texture coordinates are not all 0")]
    UnusedTexture,
}

/// A point of a model: a vertex or a face's normal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Point {
    /// The x coordinate.
    pub x: i16,
    /// The y coordinate, which points up.
    pub y: i16,
    /// The z coordinate.
    pub z: i16,
}

impl Point {
    const X_AT: usize = 0;
    const Y_AT: usize = 2;
    const Z_AT: usize = 4;
}

impl Record for Point {
    const NAME: &'static str = "points";
    type Bytes = [u8; 6];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            x: bytes.i16_at::<{ Self::X_AT }>(),
            y: bytes.i16_at::<{ Self::Y_AT }>(),
            z: bytes.i16_at::<{ Self::Z_AT }>(),
        })
    }
}

bitflags::bitflags! {
    /// The flags of a face, and of the polygon it is drawn as.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct FaceFlags: u16 {
        /// A see-through fill with it set shades its colour through table A first. On a flat
        /// picture it picks which of the two blends is used.
        const SHADED = 1 << 0;
        /// The face is drawn from a texture page. Without it the face is one flat colour.
        const TEXTURED = 1 << 1;
        /// A textured face with it set is drawn with a fill whose texel 0 lets what is under it
        /// show through (fills 6 and 14). A face with no texture is drawn with the plain fill.
        /// The original sets it with no other flag only on the shots of projectiles 38 and 40.
        const KEYED = 1 << 2;
        /// A flat picture with it set is blended through table B with what is under it.
        const BLENDED = 1 << 3;
        /// The low four bits, which number the fill routine the polygon is drawn by.
        const ROUTINE = 0b1111;
        /// On a model's first face, the model is a flat picture; no face on the retail disc has
        /// it. On a polygon of a list, it is drawn as a flat picture.
        const PICTURE = 1 << 4;
        /// The polygon carries its colour whether or not it is textured.
        const COLOURED = 1 << 5;
        /// The face takes no light: whichever way it faces, its shade row is the placement's
        /// first plus 24. The liquids' and the shadows' polygons have it too, and their fills
        /// read no light.
        const NO_LIGHT = 1 << 6;
        /// Adds [`Self::TEXTURED`] to the fill routine number when the polygon is drawn, as
        /// [`Self::COLOURED`] does.
        const FORCES_TEXTURED = 1 << 8;
        /// The three bits that number the first table a fill looks colours up in.
        const TABLE_A = 0b111 << 9;
        /// A flat picture with it set and [`FaceFlags::BLENDED`] clear moves the pixels under it
        /// about.
        const DISPLACES = 1 << 12;
        /// The three bits that number the second table, which the see-through fills read.
        const TABLE_B = 0b111 << 13;
        const _ = !0;
    }
}

impl FaceFlags {
    /// The flags with `table` as the number of the second table, kept to its three bits.
    #[must_use]
    pub const fn with_table_b(self, table: u8) -> Self {
        let first_bit = Self::TABLE_B.bits().trailing_zeros();
        let number = Self::from_bits_retain(u16::from_le_bytes([table, 0]) << first_bit);
        self.difference(Self::TABLE_B)
            .union(number.intersection(Self::TABLE_B))
    }
}

/// One corner of a face: a vertex and where it lies on the face's texture page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Corner {
    /// The vertex, as an index among the model's vertices.
    pub vertex: u16,
    /// The column of the texture page.
    pub u: u8,
    /// The row of the texture page.
    pub v: u8,
}

/// How many vertices a face has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sides {
    /// A triangle.
    Three = 3,
    /// A four-sided face.
    Four = 4,
}

impl Sides {
    /// The number of vertices.
    #[must_use]
    pub const fn count(self) -> usize {
        self as usize
    }
}

impl TryFrom<u16> for Sides {
    type Error = FaceFault;

    fn try_from(count: u16) -> Result<Self, FaceFault> {
        match count {
            3 => Ok(Self::Three),
            4 => Ok(Self::Four),
            _ => Err(FaceFault::VertexCount(count)),
        }
    }
}

/// One face of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Face {
    /// The palette index a face with no texture is drawn in.
    pub colour: u8,
    /// The face's flags.
    pub flags: FaceFlags,
    /// The texture page, counted from 0 within the model's set.
    pub page: u16,
    /// The face's normal: at full length a unit vector scaled to 32,767. Some are shorter and
    /// some are all zeros.
    pub normal: Point,
    sides: Sides,
    corners: [Corner; Self::MAX_CORNERS],
}

impl Face {
    /// The most corners a face has.
    pub const MAX_CORNERS: usize = 4;

    /// How many vertices the face has.
    #[must_use]
    pub fn sides(&self) -> Sides {
        self.sides
    }

    /// The face's corners in order, three or four of them.
    #[must_use]
    pub fn corners(&self) -> &[Corner] {
        &self.corners[..self.sides.count()]
    }
}

/// A face as an item holds it, with its normal still an index among the model's points.
struct FaceRecord {
    colour: u8,
    flags: FaceFlags,
    page: u16,
    normal: u16,
    sides: Sides,
    corners: [Corner; Face::MAX_CORNERS],
}

impl FaceRecord {
    const COLOUR_AT: usize = 0;
    const FLAGS_AT: usize = 1;
    const VERTEX_COUNT_AT: usize = 3;
    const PAGE_AT: usize = 5;
    const NORMAL_AT: usize = 7;
    const VERTICES_AT: usize = 9;
    const COORDINATES_AT: usize = 17;

    /// Bytes each of the vertex indexes and the texture coordinates take for all four corners.
    const CORNER_FIELD_BYTES: usize = 8;

    /// Bytes one corner takes in each of the two: a 16-bit index, or a u and a v.
    const CORNER_BYTES: usize = 2;

    fn corners(&self) -> &[Corner] {
        &self.corners[..self.sides.count()]
    }
}

impl Record for FaceRecord {
    const NAME: &'static str = "faces";
    type Bytes = [u8; 25];
    type Error = FaceFault;

    /// Reads a face. A triangle's fourth corner is dropped: the game never reads it, and the
    /// retail disc has leftovers there.
    fn read(bytes: &Self::Bytes) -> Result<Self, FaceFault> {
        let sides = Sides::try_from(bytes.u16_at::<{ Self::VERTEX_COUNT_AT }>())?;
        let vertices: [u8; Self::CORNER_FIELD_BYTES] =
            bytes.bytes_at::<{ Self::VERTICES_AT }, { Self::CORNER_FIELD_BYTES }>();
        let coordinates: [u8; Self::CORNER_FIELD_BYTES] =
            bytes.bytes_at::<{ Self::COORDINATES_AT }, { Self::CORNER_FIELD_BYTES }>();
        let (vertices, _) = vertices.as_chunks::<{ Self::CORNER_BYTES }>();
        let (coordinates, _) = coordinates.as_chunks::<{ Self::CORNER_BYTES }>();
        let mut corners = [Corner::default(); Face::MAX_CORNERS];
        for (corner, (vertex, [u, v])) in corners
            .iter_mut()
            .zip(vertices.iter().zip(coordinates))
            .take(sides.count())
        {
            *corner = Corner {
                vertex: u16::from_le_bytes(*vertex),
                u: *u,
                v: *v,
            };
        }
        Ok(Self {
            colour: bytes.u8_at::<{ Self::COLOUR_AT }>(),
            flags: FaceFlags::from_bits_retain(bytes.u16_at::<{ Self::FLAGS_AT }>()),
            page: bytes.u16_at::<{ Self::PAGE_AT }>(),
            normal: bytes.u16_at::<{ Self::NORMAL_AT }>(),
            sides,
            corners,
        })
    }
}

/// One record of an item: a model's counts and where its points and face list are.
struct ModelRecord {
    flag_mask: u16,
    face_count: u16,
    point_count: u16,
    points_at: u32,
    face_list_at: u32,
}

impl ModelRecord {
    const FLAG_MASK_AT: usize = 0;
    const FACE_COUNT_AT: usize = 2;
    const POINT_COUNT_AT: usize = 4;
    const POINTS_AT: usize = 6;
    const FACE_LIST_AT: usize = 10;
}

impl Record for ModelRecord {
    const NAME: &'static str = "model records";
    type Bytes = [u8; 14];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            flag_mask: bytes.u16_at::<{ Self::FLAG_MASK_AT }>(),
            face_count: bytes.u16_at::<{ Self::FACE_COUNT_AT }>(),
            point_count: bytes.u16_at::<{ Self::POINT_COUNT_AT }>(),
            points_at: bytes.u32_at::<{ Self::POINTS_AT }>(),
            face_list_at: bytes.u32_at::<{ Self::FACE_LIST_AT }>(),
        })
    }
}

/// One model: its vertices and its faces.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Model {
    flag_mask: FaceFlags,
    vertices: Vec<Point>,
    faces: Vec<Face>,
    team_faces: usize,
}

impl Model {
    /// The mask applied to each face's flags when the model is drawn. Every model on the
    /// retail disc keeps every flag.
    #[must_use]
    pub fn flag_mask(&self) -> FaceFlags {
        self.flag_mask
    }

    /// The model's vertices, counted 256 to the world unit.
    #[must_use]
    pub fn vertices(&self) -> &[Point] {
        &self.vertices
    }

    /// The model's faces. Every vertex index of every face names one of [`Model::vertices`].
    #[must_use]
    pub fn faces(&self) -> &[Face] {
        &self.faces
    }

    /// The model's faces, to change their colours and flags.
    pub fn faces_mut(&mut self) -> &mut [Face] {
        &mut self.faces
    }

    /// How many faces at the start of the face list take a team colour, as the game
    /// counts them when the models are loaded: the faces of colour 102 with no texture, up
    /// to the first face that is anything else.
    #[must_use]
    pub fn team_faces(&self) -> usize {
        self.team_faces
    }

    /// Puts the faces in order of `key`, lowest first, a face given the model's vertices.
    /// Faces with the same key keep their order, as the game's bubble sort leaves them. The
    /// count of team faces is not taken again, so after the sort it covers whichever faces now
    /// come first, as in the original.
    pub fn sort_faces_by_key<K: Ord>(&mut self, mut key: impl FnMut(&Face, &[Point]) -> K) {
        let vertices = &self.vertices;
        self.faces.sort_by_key(|face| key(face, vertices));
    }
}

/// The models of one set: one item of the model chunk.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelSet {
    models: Vec<Model>,
}

impl ModelSet {
    /// The item of the model chunk that holds each set, in order of the sets' numbers. The
    /// loader reads the shared set from item 0 and the eras from the four after.
    const ITEMS: [usize; EraSet::ALL.len()] = [1, 2, 3, 4, 0];

    const HEADER_BYTES: usize = 8;
    const MODEL_OFFSET_BYTES: usize = 4;

    /// The item of the model chunk that holds the models of `set`.
    #[must_use]
    pub fn item(set: EraSet) -> usize {
        Self::ITEMS[set.index()]
    }

    /// The set's models, in the order of the item.
    #[must_use]
    pub fn models(&self) -> &[Model] {
        &self.models
    }
}

/// The models of all five sets, looked up by object type as the game does: the four era sets
/// and then the shared set, in one run of type numbers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelTable {
    sets: [ModelSet; EraSet::ALL.len()],
}

impl ModelTable {
    /// A table of the five sets, in order of the sets' numbers.
    #[must_use]
    pub fn new(sets: [ModelSet; EraSet::ALL.len()]) -> Self {
        Self { sets }
    }

    /// The models of every set, read from the model chunk of `pack`.
    ///
    /// # Errors
    ///
    /// [`ItemError`] for the first set in order whose item is missing or malformed.
    pub fn read(pack: &Pack<'_>) -> Result<Self, ItemError<Error>> {
        let set = |set: EraSet| pack.parse_item(Chunk::Models, ModelSet::item(set));
        let [stone_age, medieval, modern, future, shared] = EraSet::ALL;
        Ok(Self::new([
            set(stone_age)?,
            set(medieval)?,
            set(modern)?,
            set(future)?,
            set(shared)?,
        ]))
    }

    /// The models of one set.
    #[must_use]
    pub fn set(&self, set: EraSet) -> &ModelSet {
        &self.sets[set.index()]
    }

    /// The model of an object type, or `None` for a type past the models or past the end of a
    /// set that holds fewer models than the retail disc's.
    #[must_use]
    pub fn model(&self, number: TypeNumber) -> Option<&Model> {
        let (set, place) = number.model()?;
        self.set(set).models().get(place)
    }

    /// The model of an object type, to change its faces.
    #[must_use]
    pub fn model_mut(&mut self, number: TypeNumber) -> Option<&mut Model> {
        let (set, place) = number.model()?;
        self.sets[set.index()].models.get_mut(place)
    }
}

/// Where the parts of an item should be, worked out as the parts are read.
struct Layout {
    points: usize,
    face_lists: usize,
    faces: usize,
}

impl Layout {
    /// The layout of an item with these records: every model's points follow the records, the
    /// face lists follow the points and the faces follow the lists.
    fn after(records_end: usize, records: &[ModelRecord]) -> Self {
        let points: usize = records.iter().map(|record| usize::from(record.point_count)).sum();
        let faces: usize = records.iter().map(|record| usize::from(record.face_count)).sum();
        let face_lists = records_end + points * record::size_of::<Point>();
        Self {
            points: records_end,
            face_lists,
            faces: face_lists + faces * FACE_OFFSET_BYTES,
        }
    }

    /// Checks that a part is where the layout has it, and steps past it.
    fn take(
        next: &mut usize,
        bytes: usize,
        found: u32,
        model: usize,
        part: Part,
    ) -> Result<Range<usize>, Error> {
        let found = to_usize(found);
        let expected = *next;
        if found != expected {
            return Err(Error::Offset {
                model,
                part,
                found,
                expected,
            });
        }
        *next = expected + bytes;
        Ok(expected..*next)
    }
}

impl<'a> Parse<'a> for ModelSet {
    type Error = Error;

    /// Reads an item of the model chunk.
    ///
    /// The game checks nothing here. This reader requires the `3DE0` at the start, every part
    /// exactly where the parts before it end, the faces in the order the models list them, a
    /// normal of its own for every face, vertex indexes that name vertices, and no bytes after
    /// the last face.
    fn parse(item: &'a [u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(item);
        let magic: [u8; 4] = reader.array()?;
        if magic != MAGIC {
            return Err(Error::Magic(magic));
        }
        let count = reader.size()?;
        let offsets: Vec<u32> = (0..count).map(|_| reader.u32()).collect::<Result<_, _>>()?;
        let mut next = Self::HEADER_BYTES + count * Self::MODEL_OFFSET_BYTES;
        for (model, offset) in offsets.into_iter().enumerate() {
            Layout::take(
                &mut next,
                record::size_of::<ModelRecord>(),
                offset,
                model,
                Part::Record,
            )?;
        }
        let records = record::read_all::<ModelRecord>(reader.records::<ModelRecord>(count)?);
        let mut layout = Layout::after(next, &records);
        let models = records
            .iter()
            .enumerate()
            .map(|(number, record)| read_model(item, &mut layout, number, record))
            .collect::<Result<_, _>>()?;
        match item.len().checked_sub(layout.faces) {
            Some(0) => Ok(Self { models }),
            Some(trailing) => Err(Error::Trailing(trailing)),
            None => Err(Error::Truncated(Truncated {
                offset: item.len(),
                needed: layout.faces - item.len(),
            })),
        }
    }
}

/// Reads one model's points, face list and faces from where the layout has them.
fn read_model(item: &[u8], layout: &mut Layout, model: usize, record: &ModelRecord) -> Result<Model, Error> {
    let (points, faces) = (usize::from(record.point_count), usize::from(record.face_count));
    let vertex_count = points.checked_sub(faces).ok_or(Error::PointCount {
        model,
        points: record.point_count,
        faces: record.face_count,
    })?;
    let points_at = Layout::take(
        &mut layout.points,
        points * record::size_of::<Point>(),
        record.points_at,
        model,
        Part::Points,
    )?;
    let list_at = Layout::take(
        &mut layout.face_lists,
        faces * FACE_OFFSET_BYTES,
        record.face_list_at,
        model,
        Part::FaceList,
    )?;
    let mut points = record::read_all::<Point>(Reader::at(item, points_at.start)?.records::<Point>(points)?);
    let mut list = Reader::at(item, list_at.start)?;
    let mut taken = vec![false; faces];
    let faces: Vec<Face> = (0..faces)
        .map(|face| {
            let found = list.u32()?;
            let at = Layout::take(
                &mut layout.faces,
                record::size_of::<FaceRecord>(),
                found,
                model,
                Part::Face(face),
            )?;
            let [bytes] = Reader::at(item, at.start)?.records::<FaceRecord>(1)? else {
                return Err(Error::Truncated(Truncated {
                    offset: at.start,
                    needed: at.len(),
                }));
            };
            FaceRecord::read(bytes)
                .and_then(|record| resolve_face(&record, &points, &mut taken))
                .map_err(|fault| Error::Face { model, face, fault })
        })
        .collect::<Result<_, _>>()?;
    points.truncate(vertex_count);
    Ok(Model {
        flag_mask: FaceFlags::from_bits_retain(record.flag_mask),
        vertices: points,
        team_faces: team_faces(&faces),
        faces,
    })
}

/// The colour of the faces a team colour is written over.
const TEAM_FACE_COLOUR: u8 = 102;

fn team_faces(faces: &[Face]) -> usize {
    faces
        .iter()
        .take_while(|face| face.colour == TEAM_FACE_COLOUR && !face.flags.contains(FaceFlags::TEXTURED))
        .count()
}

/// Checks a face against its model's points and gives it its normal. `taken` marks the normals
/// earlier faces have, and the points before them are the vertices.
fn resolve_face(record: &FaceRecord, points: &[Point], taken: &mut [bool]) -> Result<Face, FaceFault> {
    let vertices = points.len() - taken.len();
    let own = usize::from(record.normal)
        .checked_sub(vertices)
        .and_then(|normal| taken.get_mut(normal))
        .ok_or(FaceFault::Normal {
            normal: record.normal,
            vertices,
            last: points.len().saturating_sub(1),
        })?;
    if std::mem::replace(own, true) {
        return Err(FaceFault::SharedNormal(record.normal));
    }
    if let Some(corner) = record
        .corners()
        .iter()
        .find(|corner| usize::from(corner.vertex) >= vertices)
    {
        return Err(FaceFault::Vertex {
            vertex: corner.vertex,
            vertices,
        });
    }
    let texture_fields = record.page != 0
        || record
            .corners()
            .iter()
            .any(|corner| (corner.u, corner.v) != (0, 0));
    if !record.flags.contains(FaceFlags::TEXTURED) && texture_fields {
        return Err(FaceFault::UnusedTexture);
    }
    Ok(Face {
        colour: record.colour,
        flags: record.flags,
        page: record.page,
        normal: points[usize::from(record.normal)],
        sides: record.sides,
        corners: record.corners,
    })
}
