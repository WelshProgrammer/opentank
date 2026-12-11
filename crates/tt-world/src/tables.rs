//! The tables of the pack a level is played with, read once and owned.

use std::error::Error;

use tt_formats::kali::Pack;
use tt_formats::model::ModelTable;
use tt_formats::objects::{
    ArmourTable, EngineTable, Eras, FireEnvelopeTable, HitPointTable, MassTable, ProjectileTable,
    SurfaceTable, WeaponTable, WheelTable,
};
use tt_formats::pictures::PictureTable;
use tt_formats::trig::TrigTable;
use tt_formats::waves::WavePresets;

use crate::Tables;

/// A table of the pack that is missing or does not parse, with what reading it said.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct TablesError(Box<dyn Error + Send + Sync>);

/// The table `read` gave, or its error as a [`TablesError`].
fn table<T, E: Error + Send + Sync + 'static>(read: Result<T, E>) -> Result<T, TablesError> {
    read.map_err(|error| TablesError(Box::new(error)))
}

/// The tables of the pack that a [`Tables`] borrows, with the wheels and the engines that
/// [`World::open_ground`](crate::World::open_ground) reads.
#[derive(Debug, Clone)]
pub struct LevelTables {
    /// The models of every set.
    pub models: ModelTable,
    /// The flat pictures.
    pub pictures: PictureTable,
    /// The trig tables.
    pub trig: TrigTable,
    /// The wave presets of the liquids.
    pub waves: WavePresets,
    /// The weight of each object type.
    pub masses: MassTable,
    /// The strength of each object type.
    pub hit_points: HitPointTable,
    /// The armour of each object type.
    pub armour: ArmourTable,
    /// What each surface takes from a velocity and gives back to a landing.
    pub surfaces: SurfaceTable,
    /// The era of each wheel, engine and weapon.
    pub eras: Eras,
    /// The weapons.
    pub weapons: WeaponTable,
    /// The steps of the burst each weapon fires.
    pub envelopes: FireEnvelopeTable,
    /// The projectiles.
    pub projectiles: ProjectileTable,
    /// The wheels.
    pub wheels: WheelTable,
    /// The engines.
    pub engines: EngineTable,
}

impl LevelTables {
    /// Reads every table from `pack`.
    ///
    /// # Errors
    ///
    /// When a table is missing from the pack or does not parse.
    pub fn read(pack: &Pack<'_>) -> Result<Self, TablesError> {
        Ok(Self {
            models: table(ModelTable::read(pack))?,
            pictures: table(pack.read())?,
            trig: table(pack.read())?,
            waves: table(pack.read())?,
            masses: table(pack.read())?,
            hit_points: table(pack.read())?,
            armour: table(pack.read())?,
            surfaces: table(pack.read())?,
            eras: table(pack.read())?,
            weapons: table(pack.read())?,
            envelopes: table(pack.read())?,
            projectiles: table(pack.read())?,
            wheels: table(pack.read())?,
            engines: table(pack.read())?,
        })
    }

    /// The tables the world is made and stepped with.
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
