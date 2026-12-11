//! An object and the ground: the test that lands it, whether it counts as on the ground or
//! in the air, and the height a hovering tank keeps above.

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::objects::{ObjectClass, SurfaceNumber, SurfaceTable};
use tt_map::{GroundAt, HEIGHT_UNIT};

use super::{Tables, World};
use crate::hit::ground::{self, SURFACE_6_GIVE_BACK};
use crate::hit::rules::Landing;
use crate::machine::SheepState;
use crate::object::{Flags, Kind};
use crate::sound::{Impact, ImpactRoutine, Sample};

/// The y velocity, and the height of the bottom of its box above the ground, past which an
/// object on the ground is in the air, and within which, either way, one in the air is on
/// the ground again: an eighth of a map point.
const LIFT: i32 = 8_192;

/// The surface whose share of a landing's speed given back is not read from the table.
const SURFACE_6: u8 = 6;

/// The sample a landing on surfaces 0 to 4 plays.
const LANDING_SAMPLES: [Sample; 5] = [
    Sample::DROP_ON_SAND,
    Sample::DROP_ON_GRASS,
    Sample::DROP_ON_DIRT,
    Sample::DROP_ON_STONE,
    Sample::DROP_ON_SNOW,
];

/// Whether the ground test lands an object of `kind` with a sound. A tank is landed without
/// one, and the carrier's kind is never given one. A pickup's own routine lands it with one.
fn lands_with_sound(of: ObjectClass) -> bool {
    !matches!(of, ObjectClass::Tank | ObjectClass::Carrier)
}

/// The shake a flyer of the future queues as it lands.
const FUTURE_LANDING_SHAKE: u16 = 32;

/// The share of a velocity `surface` takes each step. Ground with no surface takes none.
pub(super) fn drag_of(surfaces: &SurfaceTable, surface: Option<SurfaceNumber>) -> i32 {
    surface.map_or(0, |surface| surfaces.get(surface).drag().0)
}

/// The share of its speed into the ground a landing on `surface` gives back. Ground with no
/// surface gives none.
fn give_back_of(surfaces: &SurfaceTable, surface: Option<SurfaceNumber>) -> i32 {
    match surface {
        None => 0,
        Some(surface) if surface.get() == SURFACE_6 => SURFACE_6_GIVE_BACK,
        Some(surface) => surfaces.get(surface).give_back().0,
    }
}

impl World {
    /// The height of what lies under (`x`, `z`): 0 off the map, the liquid's level in or on
    /// the edge of a pool whose level is not 0, and otherwise the ground's height as the
    /// original works it out under a shadow ([`tt_map::Map::ground_under_shadow`]).
    pub(super) fn surface_height(&self, x: Fixed, z: Fixed) -> Fixed {
        let side = |squares: u8| 0..=i32::from(squares) * Fixed::ONE.0;
        if !side(self.sim.map.width()).contains(&x.0) || !side(self.sim.map.height()).contains(&z.0) {
            return Fixed::ZERO;
        }
        let wet = self.sim.liquids.under(x, z).filter(|wet| wet.level != 0);
        match wet {
            Some(wet) => Fixed(i32::from(wet.level) * HEIGHT_UNIT.0),
            None => self.sim.map.ground_under_shadow(x, z).height,
        }
    }

    /// The ground test on a [`Flags::GROUND_TESTED`] object: when the bottom of its box is
    /// below the ground, it is marked [`Flags::TOUCHED`] and landed by its kind. A drop of
    /// liquid is destroyed, a shot lands by its own rules, and the flyer has its own landing
    /// ([`World::land_flyer`]). A sheep a trigger has marked is not landed.
    pub(super) fn ground_test(&mut self, index: usize, tables: &Tables<'_>) {
        let object = &self.sim.objects[index];
        if !object.flags.contains(Flags::GROUND_TESTED) {
            return;
        }
        let [x, y, z] = object.world.translation().map(Fixed);
        let ground = self.sim.map.ground_at(x, z);
        if y.0.wrapping_add(object.bounds.lowest[1].0) >= ground.height.0 {
            return;
        }
        self.sim.objects[index].flags.insert(Flags::TOUCHED);
        match Landing::of(self.kind_of(index)) {
            Landing::Lands => {
                self.end_beam(index);
                let sound = match self.sim.objects[index].kind {
                    Kind::Sheep(sheep) if sheep.byte_0 != 0 => return,
                    Kind::Sheep(sheep) => {
                        self.sheep_lands(index, sheep.state);
                        false
                    }
                    _ => lands_with_sound(self.kind_of(index)),
                };
                self.land(index, ground, sound, tables);
            }
            Landing::Drop => self.land_drop(index, ground.height.0),
            Landing::Shot => {
                if let Kind::Shot(shot) = self.sim.objects[index].kind
                    && let Some(sound) = self.land_shot(index, shot, tables.trig)
                {
                    self.land(index, ground, sound, tables);
                }
            }
            Landing::Flyer => self.land_flyer(index, ground, tables),
        }
    }

    /// The flyer's landing, with a sound. A flyer of the future era also shakes the ground
    /// at its map point.
    fn land_flyer(&mut self, index: usize, ground: GroundAt, tables: &Tables<'_>) {
        let crane = self.sim.cranes.iter().find(|crane| crane.flyer.index() == index);
        let era = crane.and_then(|crane| self.player_era(crane.player));
        if era == Some(EraSet::Future) {
            let [x, _, z] = self.sim.objects[index].pose.position;
            self.sim
                .shakes
                .queue(FUTURE_LANDING_SHAKE, x.0 / Fixed::ONE.0, z.0 / Fixed::ONE.0);
        }
        self.land(index, ground, true, tables);
    }

    /// The sound of a sheep that lands: [`Sample::SHEEP_BAA`] as a knock when it was hit or
    /// hopping, and [`Sample::SHEEP_LANDING`] otherwise, as loud as it was falling fast. The
    /// sheep is then landed without the surface's sound.
    fn sheep_lands(&mut self, index: usize, state: SheepState) {
        let (routine, sample) = if matches!(state, SheepState::Hit | SheepState::Hopping) {
            (ImpactRoutine::Knock, Sample::SHEEP_BAA)
        } else {
            (ImpactRoutine::Landing, Sample::SHEEP_LANDING)
        };
        let object = &self.sim.objects[index];
        let [x, _, z] = object.world.translation().map(Fixed);
        let strength = Fixed(object.velocity[1].0.wrapping_abs());
        self.sound_at(sample, (x, z), Some(Impact { routine, strength }));
    }

    /// What the landing of a tank does first: one that is beaming in stops beaming, it and
    /// its parts can be harmed again, and it takes the wait it came with.
    fn end_beam(&mut self, index: usize) {
        let Some(driver) = self.driver_at(index).filter(|driver| driver.beaming_in) else {
            return;
        };
        driver.beaming_in = false;
        driver.wait_for(driver.landing_wait);
        let parts: Vec<usize> = self.sim.objects[index]
            .parts()
            .iter()
            .map(|part| part.index())
            .collect();
        for index in std::iter::once(index).chain(parts) {
            self.sim.objects[index].flags.remove(Flags::INVULNERABLE);
        }
    }

    /// Landing: the object is placed with the bottom of its box on the ground (a tank by its
    /// first part's box), and its velocity bounces off the ground by the surface's share.
    ///
    /// With `sound` asked for, a landing on surfaces 0 to 4 plays the surface's sample
    /// ([`LANDING_SAMPLES`]), as loud as the object was falling fast. Any other surface plays
    /// nothing. The original's effect of a landing is not made.
    fn land(&mut self, index: usize, ground: GroundAt, sound: bool, tables: &Tables<'_>) {
        let object = &self.sim.objects[index];
        let first_part = object.parts().first().filter(|_| object.kind == Kind::Tank);
        let [_, least, _] = first_part.map_or(object.bounds.lowest, |part| {
            self.sim.objects[part.index()].bounds.lowest
        });
        let mut pose = object.pose;
        pose.position[1] = Fixed(ground.height.0.wrapping_sub(least.0));
        let give_back = give_back_of(tables.surfaces, ground.surface);
        let velocity = object.velocity.map(|part| part.0);
        let velocity = ground::landed(velocity, ground.slope, give_back, tables.trig);
        let falling = object.velocity[1].0;
        self.place(index, pose, tables.trig);
        self.sim.objects[index].velocity = velocity.map(Fixed);
        let sample = ground
            .surface
            .and_then(|surface| LANDING_SAMPLES.get(usize::from(surface.get())));
        if let Some(sample) = sample.filter(|_| sound) {
            let [x, _, z] = self.sim.objects[index].world.translation().map(Fixed);
            let impact = Impact {
                routine: ImpactRoutine::Surface,
                strength: Fixed(falling.wrapping_abs()),
            };
            self.sound_at(*sample, (x, z), Some(impact));
        }
    }

    /// Whether an object with no parent is on the ground or in the air.
    ///
    /// One on the ground goes into the air, unless it [`Flags::STAYS_DOWN`], when it rises
    /// faster than [`LIFT`] a step or its box is more than [`LIFT`] off the ground. One in
    /// the air comes down, unless it [`Flags::STAYS_ALOFT`], once both are within [`LIFT`]
    /// of 0. Either way it is marked [`Flags::PLACE_AGAIN`] so the mover rests it again.
    /// Then the liquid under the object is looked at.
    pub(super) fn air_or_ground(&mut self, index: usize, tables: &Tables<'_>) {
        let object = &self.sim.objects[index];
        if object.parent.is_some() {
            return;
        }
        let [x, y, z] = object.pose.position;
        let ground = self.sim.map.ground_at(x, z).height.0;
        let least = object.bounds.lowest[1].0;
        let above = |y: i32| y.wrapping_add(least).wrapping_sub(ground);
        let rising = object.velocity[1].0;
        let [_, world_y, _] = object.world.translation();
        let object = &mut self.sim.objects[index];
        if !object.aloft {
            if rising > LIFT || above(world_y) > LIFT {
                object.lift();
                object.flags.insert(Flags::PLACE_AGAIN);
            }
        } else if !object.flags.contains(Flags::STAYS_ALOFT)
            && rising.wrapping_abs() < LIFT
            && above(y.0).wrapping_abs() < LIFT
        {
            object.aloft = false;
            object.flags.insert(Flags::PLACE_AGAIN);
        }
        self.liquid_test(index, tables);
    }
}
