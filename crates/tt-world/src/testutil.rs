//! Small worlds for tests, made without game data: tables in which every model is a box
//! and every picture the same size, maps of a few points a side, and the records of a
//! level's arrays.

use tt_formats::Fixed;
use tt_formats::Parse as _;
use tt_formats::level::{self, Array, Objects, Terrain, Water, object_section};
use tt_formats::model::{ModelSet, ModelTable};
use tt_formats::objects::{
    ArmourTable, Eras, FireEnvelopeTable, HitPointTable, MassTable, ProjectileTable, SurfaceTable,
    WeaponTable,
};
use tt_formats::pictures::{PictureTable, text as picture_text};
use tt_formats::testutil::{
    TestModel, TestWeapon, armour_item, circle_trig_item, eras_item, fire_envelope_item, hit_point_item,
    mass_item, model_item, projectile_item, surface_item, trig_item, weapon_item,
};
use tt_formats::trig::TrigTable;
use tt_formats::waves::WavePresets;
use tt_map::Map;

use crate::{Error, Setting, Tables, World};

const ONE: i32 = Fixed::ONE.0;

/// How many models each set of the retail disc holds, in order of the sets' numbers.
pub const SET_SIZES: [usize; 5] = [134, 149, 139, 137, 421];

/// The lowest and highest corner of the box every model has unless a test gives it another:
/// half a map point each way along x and z, a quarter down and three quarters up.
pub const USUAL_BOX: ([i16; 3], [i16; 3]) = ([-128, -64, -128], [128, 192, 128]);

/// What every test surface takes from a velocity and gives back to a landing: a quarter
/// and a half.
pub const SURFACE_DRAG: i32 = ONE / 4;
pub const SURFACE_GIVE_BACK: i32 = ONE / 2;

/// The strength every object type has in the test tables.
pub const FULL_STRENGTH: i16 = 512;

/// The width and height of every test picture.
pub const PICTURE_SIZE: (u16, u16) = (58, 46);

/// The picture table every picture of which is [`PICTURE_SIZE`] on page 1.
///
/// # Panics
///
/// Never: the table is well formed.
#[must_use]
pub fn pictures() -> PictureTable {
    let (width, height) = PICTURE_SIZE;
    PictureTable::parse(&picture_text(|_| 1, |_| [10, 20, width, height])).unwrap()
}

/// The weapon every number is in the tables of a [`Pack`]: it reaches from 1 to 8 map
/// points, fires within 10 degrees of its aim, turns 10 degrees a step and climbs to
/// any target, without a sound.
pub const USUAL_WEAPON: TestWeapon = TestWeapon {
    ranges: (ONE, 8 * ONE),
    angles: [114, 114, 4_095],
    flags: 0,
    sound: (100, 0),
};

/// The projectile every number is in the tables of a [`Pack`]: half a map point a step,
/// no blast, and 100 in the first damage value.
pub const USUAL_PROJECTILE: (i32, i32, [i16; 7]) = (ONE / 2, 0, [100, 0, 0, 0, 0, 0, 0]);

/// What the tables are made of, which a [`Tables`] borrows.
#[derive(Debug)]
pub struct Pack {
    pub models: ModelTable,
    pub pictures: PictureTable,
    pub trig: TrigTable,
    pub waves: WavePresets,
    pub masses: MassTable,
    pub hit_points: HitPointTable,
    pub armour: ArmourTable,
    pub surfaces: SurfaceTable,
    pub eras: Eras,
    pub weapons: WeaponTable,
    pub envelopes: FireEnvelopeTable,
    pub projectiles: ProjectileTable,
}

impl Pack {
    /// Sets of the retail sizes in which every model is two vertices at the corners of
    /// [`USUAL_BOX`], or of the box `boxes` gives its type number. Every picture is
    /// [`PICTURE_SIZE`].
    ///
    /// # Panics
    ///
    /// Never: every table is well formed.
    #[must_use]
    pub fn new(boxes: &[(u16, [i16; 3], [i16; 3])]) -> Self {
        let mut first = 0;
        let sets = SET_SIZES.map(|size| {
            let models: Vec<TestModel> = (first..first + size)
                .map(|number| {
                    let listed = boxes.iter().find(|(listed, ..)| usize::from(*listed) == number);
                    let (low, high) = listed.map_or(USUAL_BOX, |(_, low, high)| (*low, *high));
                    TestModel {
                        vertices: vec![low, high],
                        ..TestModel::default()
                    }
                })
                .collect();
            first += size;
            ModelSet::parse(&model_item(&models)).unwrap()
        });
        Self {
            models: ModelTable::new(sets),
            pictures: pictures(),
            trig: TrigTable::parse(&trig_item()).unwrap(),
            waves: tt_formats::waves::still(),
            masses: MassTable::parse(&mass_item(ONE)).unwrap(),
            hit_points: HitPointTable::parse(&hit_point_item(FULL_STRENGTH)).unwrap(),
            armour: ArmourTable::parse(&armour_item(0)).unwrap(),
            surfaces: SurfaceTable::parse(&surface_item(SURFACE_DRAG, SURFACE_GIVE_BACK)).unwrap(),
            eras: Eras::parse(&eras_item(|_, _| 0)).unwrap(),
            weapons: WeaponTable::parse(&weapon_item(|_| USUAL_WEAPON)).unwrap(),
            envelopes: FireEnvelopeTable::parse(&fire_envelope_item(|_| vec![(true, 1), (false, 3)]))
                .unwrap(),
            projectiles: ProjectileTable::parse(&projectile_item(|_| USUAL_PROJECTILE)).unwrap(),
        }
    }

    /// The same with trig tables of a true circle, which a tank needs to steer by: the
    /// sine, and the arcsine, arccosine and arctangent of each 127th.
    ///
    /// # Panics
    ///
    /// Never: every table is well formed.
    #[must_use]
    pub fn round(boxes: &[(u16, [i16; 3], [i16; 3])]) -> Self {
        Self {
            trig: TrigTable::parse(&circle_trig_item()).unwrap(),
            ..Self::new(boxes)
        }
    }

    /// The tables borrowed from the pack.
    #[must_use]
    pub fn tables(&self) -> Tables<'_> {
        Tables {
            models: &self.models,
            pictures: &self.pictures,
            trig: &self.trig,
            waves: &self.waves,
            masses: &self.masses,
            hit_points: &self.hit_points,
            armour: &self.armour,
            surfaces: &self.surfaces,
            eras: &self.eras,
            weapons: &self.weapons,
            envelopes: &self.envelopes,
            projectiles: &self.projectiles,
        }
    }
}

/// A map of 8 points a side with the height `at(x, z)` at each point.
#[must_use]
pub fn map(at: impl Fn(u8, u8) -> u8) -> Map {
    map_of(8, at)
}

/// A map of `side` points a side with the height `at(x, z)` at each point.
///
/// # Panics
///
/// When `side` is 0.
#[must_use]
pub fn map_of(side: u8, at: impl Fn(u8, u8) -> u8) -> Map {
    let points: Vec<u8> = (0..side)
        .flat_map(|x| (0..side).map(move |z| (x, z)))
        .map(|(x, z)| at(x, z))
        .collect();
    Map::plain(&Terrain::new(side, side, &points, [0, 2, 4, 8, 14]).unwrap()).unwrap()
}

/// The record of a player of `era`, with no name.
#[must_use]
pub fn player(era: u8) -> level::Player {
    let mut record = [0; level::Player::BYTES];
    record[36] = era;
    level::Player {
        name: String::new(),
        record,
    }
}

/// Puts `position`, the turn `order` and `angles` into `record` at byte `at`.
pub fn put_place(record: &mut [u8], at: usize, position: [i32; 3], order: u32, angles: [i16; 3]) {
    let values = position.map(i32::to_le_bytes);
    record[at..at + 12].copy_from_slice(values.as_flattened());
    record[at + 12..at + 16].copy_from_slice(&order.to_le_bytes());
    record[at + 16..at + 22].copy_from_slice(angles.map(i16::to_le_bytes).as_flattened());
}

/// A record of [`Array::Cranes`]: a crane at `x` and `z` for `player`.
#[must_use]
pub fn crane(x: i32, z: i32, player: u8) -> Vec<u8> {
    let mut record = vec![0; 32];
    put_place(&mut record, 0, [x, 9 * ONE, z], 0, [0; 3]);
    record[12..22].fill(0);
    record[25] = player;
    record
}

/// The setting the tests make their worlds in, which halves no part.
pub const TOUGH: Setting = Setting::Tough;

/// The world of a level on `map` with the records `arrays` gives and `players`, made in the
/// tough setting with the tables of `pack`.
///
/// # Errors
///
/// As [`World::new`] gives them.
///
/// # Panics
///
/// When the records do not parse as a level's objects.
pub fn world_of(
    map: Map,
    arrays: &[(Array, &[&[u8]])],
    players: &[level::Player],
    pack: &Pack,
) -> Result<World, Error> {
    let section = object_section(arrays);
    let objects = Objects::parse(&section).unwrap();
    World::new(map, &Water::default(), &objects, players, &pack.tables(), TOUGH)
}
