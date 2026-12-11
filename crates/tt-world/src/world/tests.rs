use std::fmt::Write as _;

use insta::assert_snapshot;
use tt_formats::Parse as _;
use tt_formats::level::{Array, Terrain, object_section};
use tt_formats::model::ModelSet;
use tt_formats::objects::{
    Eras, FireEnvelopeTable, Part, ProjectileTable, SurfaceTable, TypeNumber, WeaponTable,
};
use tt_formats::pictures::Rectangle;
use tt_formats::testutil::{
    TestModel, TestWeapon, eras_item, fire_envelope_item, model_item, projectile_item, surface_item,
    trig_item, weapon_item,
};
use tt_maths::{Matrix, Turn, TurnOrder};

use super::*;
use crate::effect::EffectNumber;
use crate::hit::grid::Grid;
use crate::testutil::{
    FULL_STRENGTH, Pack, SET_SIZES, TOUGH, USUAL_BOX, USUAL_PROJECTILE, USUAL_WEAPON, crane, map, map_of,
    player, put_place, world_of,
};

mod attack;
mod bubble;
mod cheat;
mod cheating;
mod chrome;
mod commanding;
mod crane;
mod driving;
mod dropped;
mod effects;
mod ends;
mod exhaust;
mod gate;
mod ground;
mod handlers;
mod hang;
mod harm;
mod hits;
mod hopper;
mod hunter_killer;
mod instances;
mod item;
mod lean;
mod liquids;
mod machine;
mod making;
mod material;
mod name;
mod panel;
mod parts;
mod pickups;
mod pointing;
mod pull;
mod receiver;
mod ring;
mod save;
mod settle;
mod sheep;
mod shots;
mod sprite_hit;
mod stack;
mod steps;
mod strip;
mod switches;
mod tanks;
mod triggers;
mod turret;
mod warnings;
mod weapons;
mod wreck;
use crate::create::Record;
use crate::object::{Bounds, HitBits, Kind, Pose, TeamColour};
use crate::sound::{Bank, Sample};

/// 1.0 in 16.16.
const ONE: i32 = Fixed::ONE.0;

/// How far the makers of wheels, engines and weapons widen a part's box along x and z.
const PART_REACH: i32 = 55_705;

/// The box of a picture of [`PICTURE_SIZE`]: how far it reaches along x and z, and along y.
const PICTURE_REACH: (i32, i32) = (38_233, 42_479);

/// A record of `Array::LooseParts`: a part of `kind` and `number` with `flags`, at `position`,
/// turned in `TurnOrder::Zxy` by `angles`.
fn loose_part(flags: Flags, position: [i32; 3], angles: [i16; 3], kind: u8, number: u8) -> Vec<u8> {
    let mut record = vec![0; 36];
    record[..4].copy_from_slice(&flags.bits().to_le_bytes());
    put_place(&mut record, 8, position, 2, angles);
    record[32] = kind;
    record[33] = number;
    record
}

/// A record of `Array::BouldersAndSheep`, `Array::Walls` or `Array::Crates` with `flags` and
/// the two bytes that pick the thing.
fn placed(flags: u32, position: [i32; 3], picks: [u8; 2]) -> Vec<u8> {
    let mut record = vec![0; 32];
    record[..4].copy_from_slice(&flags.to_le_bytes());
    put_place(&mut record, 4, position, 0, [0, 100, 0]);
    record[28..30].copy_from_slice(&picks);
    record
}

/// A record of `Array::TransmittersAndReceivers` with its receiver byte and its era.
fn transmitter_or_receiver(position: [i32; 3], receiver: u8, era: u8) -> Vec<u8> {
    let mut record = vec![0; 32];
    put_place(&mut record, 0, position, 0, [0; 3]);
    record[24] = receiver;
    record[26] = era;
    record
}

/// The effects made since the pointer's set-up, from the newest: every record in use but the
/// pointer's marker and the 40 of the range ring.
fn since_set_up(world: &World) -> Vec<(EffectNumber, &crate::effect::Effect)> {
    let pointer = &world.local.pointer;
    let kept = |number: EffectNumber| pointer.marker == Some(number) || pointer.ring.contains(&number);
    world
        .effects()
        .iter()
        .filter(|(number, _)| !kept(*number))
        .collect()
}

/// Stills every part of every tank of `world` along y, so the stacks the loader built sit
/// flush with nothing to settle: putting a part on a tank leaves it 32,768 a step upward.
fn still_stacks(world: &mut World) {
    for index in 0..world.sim.objects.len() {
        let parts: Vec<usize> = world.sim.objects[index]
            .parts()
            .iter()
            .map(|part| part.index())
            .collect();
        if world.sim.objects[index].kind == Kind::Tank {
            for part in parts {
                world.sim.objects[part].velocity[1] = Fixed::ZERO;
            }
        }
    }
}

/// The ground of a map that is 2 levels high everywhere.
const GROUND: i32 = 2 * 12_612;

/// Where wheels, and the tanks on them, rest on [`GROUND`].
const REST: i32 = GROUND + 20 * 256;

/// The middle of map point (4, 4), where the first tank of the tests of orders, pointing,
/// weapons and triggers stands: cell (2, 2) of the object grid.
const HERE: [i32; 3] = [4 * ONE + ONE / 2, 0, 4 * ONE + ONE / 2];

/// The middle of map point (2, 2), where the first tank of the tests of shots and attacks
/// stands.
const NEAR_CORNER: [i32; 3] = [2 * ONE + ONE / 2, 0, 2 * ONE + ONE / 2];

/// Four map points over [`NEAR_CORNER`], where the tests of shots in flight start them.
const UP: [i32; 3] = [NEAR_CORNER[0], 4 * ONE, NEAR_CORNER[2]];

/// The velocity of object `index` of `world`, in 16.16.
fn velocity(world: &World, index: usize) -> [i32; 3] {
    world.objects()[index].velocity().map(|part| part.0)
}

/// Steps `world` `count` times.
fn steps(world: &mut World, pack: &Pack, count: usize) {
    for _ in 0..count {
        world.step(&pack.tables());
    }
}

/// The samples of bank 4 that `world` has played since its sounds were cleared, each with
/// where it plays.
fn samples_at(world: &World) -> Vec<(u8, (Fixed, Fixed))> {
    world
        .sounds()
        .iter()
        .filter(|sound| sound.sample.bank == Bank::SHARED)
        .map(|sound| (sound.sample.number, sound.at))
        .collect()
}

/// How many records the pointer's set-up takes.
const POINTER_RECORDS: usize = 1 + pointer::RING;

/// One line for each object: its kind, type, position, angles and flags, and its parent.
fn summary(world: &World) -> String {
    let mut text = String::new();
    for (index, object) in world.objects().iter().enumerate() {
        if object.is_gone() {
            writeln!(text, "{index}: no object").unwrap();
            continue;
        }
        let [x, y, z] = object.position().map(|value| value.0);
        let turn = object.turn();
        let within = object
            .parent()
            .map_or(String::new(), |parent| format!(" in {}", parent.index()));
        writeln!(
            text,
            "{index}: {:?} type {:?} at ({x}, {y}, {z}) {:?} ({}, {}, {}) flags {}{}{within}",
            object.kind(),
            object.type_number().map(TypeNumber::get),
            turn.order,
            turn.x,
            turn.y,
            turn.z,
            object.flags().bits(),
            if object.is_aloft() { " aloft" } else { "" },
        )
        .unwrap();
    }
    text
}

/// A record of `Array::TerrainSprites`: a sprite of `sprite_type` on map point (`x`, `z`).
fn sprite(x: u16, z: u16, sprite_type: u32) -> Vec<u8> {
    let mut record = vec![0; 12];
    record[..2].copy_from_slice(&x.to_le_bytes());
    record[2..4].copy_from_slice(&z.to_le_bytes());
    record[4] = 1;
    record[8..].copy_from_slice(&sprite_type.to_le_bytes());
    record
}

/// A record of `Array::Switches` with `flags` and its kind.
fn switch(flags: u32, position: [i32; 3], kind: u8) -> Vec<u8> {
    let mut record = placed(flags, position, [kind, 0]);
    record.extend([0; 4]);
    record
}
