//! The world and its step.

mod advance;
mod attack;
mod blast;
mod bubble;
mod cargo;
mod cheat;
mod cheating;
mod chrome;
mod command;
mod counted;
mod crane;
mod dropped;
mod edge;
mod effects;
mod exhaust;
mod fire;
mod firing;
mod fit;
mod free;
mod gate;
mod glow;
mod ground;
mod group;
mod handlers;
mod hang;
mod harm;
mod instances;
mod item;
mod lean;
mod machine;
mod material;
mod name;
mod panel;
mod part;
mod pass;
mod path;
mod pickup;
mod placing;
mod pointed;
mod pointer;
mod power;
mod pull;
mod radar;
mod receiver;
mod ring;
mod samples;
mod save;
pub mod score;
mod settle;
mod sheep;
mod shot;
mod sprite_hit;
mod sprites;
mod squash;
mod stack;
mod standing;
mod state;
mod strike;
mod strip;
mod switch;
mod tally;
mod tank;
#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "the tests make trig tables and measure distances with floats"
)]
mod tests;
mod touch;
mod transmitter;
mod triggers;
mod turret;
mod velocity;
mod watch;
mod weapon;
mod window;
pub use advance::{FrameReport, Inputs, Observed};
pub use name::Name;
pub use panel::PanelFrame;
pub use radar::{Dot, DotKind, QuicksandShifts};
pub use save::Saved;
pub use state::Sim;
pub use tally::Tally;
pub use watch::Warning;
mod wet;
mod wreck;

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::level::{self, Objects, TerrainSprite, Water};
use tt_formats::model::ModelTable;
use tt_formats::objects::{
    ArmourTable, Eras, FireEnvelopeTable, HitPointTable, MassTable, ProjectileTable, SurfaceTable,
    WeaponTable,
};
use tt_formats::pictures::PictureTable;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;
use tt_formats::waves::WavePresets;
use tt_map::Map;
use tt_maths::turn_about_y;
use tt_random::Random;

use crate::cheat_mode::CheatMode;
use crate::create::{self, Error, Setting};
use crate::effect::Effects;
use crate::hit::grid::Grid;
use crate::liquid::Liquids;
use crate::local::panel::PanelCall;
use crate::local::speech::{Message, Speech};
use crate::object::{Flags, Kind, NO_OWNER, Object, ObjectNumber, Reaches};
use crate::order::Orders;
use crate::script::Script;
use crate::seen;
use crate::shake::Shakes;
use crate::sound::Sound;
use crate::sprite::{self, Sprite};
use crane::Crane;
pub use instances::Instance;
use pointer::Pointer;
use shot::ends;
use state::Local;
use tank::Driving;
use velocity::Settling;

/// The tables of the pack a world is built and stepped with.
#[derive(Debug, Clone, Copy)]
pub struct Tables<'a> {
    /// The models, for the boxes around them.
    pub models: &'a ModelTable,
    /// The flat pictures, for the boxes of the things drawn as one.
    pub pictures: &'a PictureTable,
    /// The trig tables.
    pub trig: &'a TrigTable,
    /// The wave presets of the liquids.
    pub waves: &'a WavePresets,
    /// The weight of each object type.
    pub masses: &'a MassTable,
    /// The strength of each object type, a table in the executable.
    pub hit_points: &'a HitPointTable,
    /// The armour of each object type, which a hit is scaled by.
    pub armour: &'a ArmourTable,
    /// What each surface takes from a velocity and gives back to a landing.
    pub surfaces: &'a SurfaceTable,
    /// The era of each wheel, engine and weapon, which stacking two parts goes by.
    pub eras: &'a Eras,
    /// The weapons: their ranges, arcs, turning rates and sounds.
    pub weapons: &'a WeaponTable,
    /// The steps of the burst each weapon fires.
    pub envelopes: &'a FireEnvelopeTable,
    /// The projectiles: how far each moves in a step, its blast radius and its damage.
    pub projectiles: &'a ProjectileTable,
}

/// The local seat: the player whose crane the keys and the pointer steer and whose tanks they
/// choose and order, and whose panel, radar, speech, camera, sounds and chrome this machine
/// gives.
///
/// The original keeps one number for the player at the keyboard, which its start-up sets to
/// 0 and which this constant, [`HUMAN_PLAYER`] and [`CAMPAIGN_PLAYER`] all read.
pub const LOCAL_PLAYER: Player = Player::new(0);

/// The player a human controls, player 0. Every other player is driven by the level's
/// triggers, and its tanks search widely, take crates for obstacles and keep receivers from
/// their shots.
pub const HUMAN_PLAYER: Player = Player::new(0);

/// The player the rules of the campaign single out. Among them: parts of any other era run out,
/// the turret, drifting pickups and projectile 60 go for its tanks, beamed-in tanks are sent
/// at its part-o-matic, the triggers give their orders as it and freeze its crane, its tanks
/// alone load crates, only its hidden mines show, and the level's tally counts its tanks and
/// hopper. Player 0, the original's player at the keyboard.
pub const CAMPAIGN_PLAYER: Player = Player::new(0);

/// The player records the original keeps in one table, one for each player.
const PLAYER_RECORDS: usize = Player::COUNT as usize;

/// The tanks a player's list holds at the most.
const LISTED_TANKS: usize = 96;

/// The pair (`x`, `z`) turned about y by `angle`, which reads the sine and the
/// cosine of the angle's low 12 bits.
fn turned_about_y(pair: (i32, i32), angle: i16, trig: &TrigTable) -> (i32, i32) {
    let at = usize::from(angle.cast_unsigned());
    turn_about_y(pair, angle, (trig.sin(at).0, trig.cos(at).0))
}

/// A level in play: its map and the objects on it.
///
/// Its state is in two halves: what a step reads and writes ([`Sim`]), and what belongs to
/// the local seat alone, of which a save keeps the pointer, the chosen tanks and their groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct World {
    sim: Sim,
    local: Local,
}

impl World {
    /// Builds the world of a level on `map`, the level's own, as the original's loader leaves
    /// it.
    ///
    /// Objects are made in the order of the level's arrays, so they take the original's
    /// numbers: loose parts, boulders and sheep, the crane, tanks with their parts and pickups,
    /// then, when the level has its later arrays created, gates, walls, switches, laid shots,
    /// crates, part-o-matics, terrain sprites, transmitters and receivers, and turrets. A crane
    /// is three objects: the carrier takes the lowest number, the flyer the next and the magnet
    /// the next but one. The flyer starts at a height of 504,480.
    ///
    /// Nothing is rested on the ground before the first step. A tank starts in the air with an
    /// empty box, so its first step is a fall of 8,192 that fills the box and lands it. Squares
    /// wholly under a liquid other than acid lose their ground. `setting` decides whether every
    /// part made in the level starts at half strength. Warnings of unknown ids are given again,
    /// once each, for this level.
    ///
    /// # Errors
    ///
    /// [`Error`] for a record the original would make something undefined of.
    pub fn new(
        mut map: Map,
        water: &Water,
        objects: &Objects<'_>,
        players: &[level::Player],
        tables: &Tables<'_>,
        setting: Setting,
    ) -> Result<Self, Error> {
        tt_formats::report::forget(tt_formats::report::Scope::Level);
        let liquids = Liquids::new(water, map.height(), tables.waves, tables.trig);
        crate::liquid::mark_ground(water, &mut map);
        let sim = Sim {
            map,
            objects: Vec::new(),
            sprites: Vec::new(),
            effects: Effects::new(),
            liquids,
            colour_numbers: players.iter().map(level::Player::colour_number).collect(),
            player_eras: players.iter().map(|player| player.era_set().ok()).collect(),
            setting,
            freed: Vec::new(),
            cranes: Vec::new(),
            orders: Orders::default(),
            driving: Driving::default(),
            grid: Grid::default(),
            random: Random::new(Random::LEVEL_SEED),
            lists: Vec::new(),
            free_numbers: Vec::new(),
            live: Vec::new(),
            last_numbers: Vec::new(),
            score: 0,
            white_sheep_made: 0,
            builds: 0,
            shakes: Shakes::default(),
            script: Script::default(),
            tank_lists: Default::default(),
            turret_pulse: 0,
            rock: 0,
            in_play: false,
            cheats: cheat::Cheats::default(),
            cheat_mode: CheatMode::default(),
            keyboard_shot: false,
            counted: counted::Counted::default(),
            pulse_angle: 0,
            instances_made: 0,
        };
        let mut world = Self {
            sim,
            local: Local::default(),
        };
        world.sim.driving.weapon_loads = tables
            .weapons
            .records()
            .iter()
            .map(|weapon| weapon.load)
            .collect();
        world.set_up_pointer();
        create::all(&mut world, objects, players, tables)?;
        world.local.panel.machine = world.has_part_o_matic();
        world.local.heard = (world.local.sounds.len(), world.local.speech.spoken().len());
        Ok(world)
    }

    /// Makes the terrain sprites of array 16, each with its effect record.
    pub(crate) fn make_sprites(
        &mut self,
        sprites: &[TerrainSprite],
        tables: &Tables<'_>,
    ) -> Result<(), Error> {
        self.sim.sprites = sprite::all(&self.sim.map, sprites, tables)?;
        self.take_sprite_records();
        Ok(())
    }

    /// The colour number of player `player`, 0 to 3 for red, green, blue and yellow, or
    /// `None` for a player the level does not have.
    #[must_use]
    pub fn colour_number(&self, player: Player) -> Option<u8> {
        self.sim.colour_numbers.get(player.index()).copied()
    }

    /// The objects with their numbers.
    pub fn numbered(&self) -> impl Iterator<Item = (ObjectNumber, &Object)> {
        let numbers = (0..).map_while(ObjectNumber::new);
        numbers.zip(&self.sim.objects)
    }

    /// The flyer of the crane of player `player`.
    #[must_use]
    pub fn flyer(&self, player: Player) -> Option<&Object> {
        self.sim
            .objects
            .iter()
            .find(|object| object.kind() == Kind::Flyer && object.owner() == Some(player))
    }

    /// The holder of the part-o-matic made last for player `player`, or `None` once that
    /// machine has been freed.
    #[must_use]
    pub fn part_o_matic(&self, player: Player) -> Option<ObjectNumber> {
        let owned =
            |object: &Object| matches!(object.kind(), Kind::Machine(machine) if machine.owner == player);
        let machines = self
            .numbered()
            .filter(|(_, object)| !object.gone && owned(object));
        machines.last().map(|(number, _)| number)
    }

    /// Whether the level has a part-o-matic, whoever owns it. The original looks only at the
    /// first entry of its table of four machines.
    #[must_use]
    pub fn has_part_o_matic(&self) -> bool {
        self.sim
            .objects
            .iter()
            .any(|object| !object.gone && matches!(object.kind, Kind::Machine(_)))
    }

    /// The set of the era of player `player`, when the level has that player.
    #[must_use]
    pub fn player_era(&self, player: Player) -> Option<EraSet> {
        self.sim.player_eras.get(player.index()).copied().flatten()
    }

    /// The map.
    #[must_use]
    pub fn map(&self) -> &Map {
        &self.sim.map
    }

    /// The objects, in the order they were made.
    #[must_use]
    pub fn objects(&self) -> &[Object] {
        &self.sim.objects
    }

    /// The terrain sprites, in the order of the level's records. The step leaves them as
    /// they are.
    #[must_use]
    pub fn sprites(&self) -> &[Sprite] {
        &self.sim.sprites
    }

    /// The liquids: the pool each system shows, and the wave presets.
    #[must_use]
    pub fn liquids(&self) -> &Liquids {
        &self.sim.liquids
    }

    /// The points scored so far, a 32-bit total, which the high score table reads.
    #[must_use]
    pub fn score(&self) -> u32 {
        self.sim.score
    }

    /// The shakes that are running, which the view of the map reads.
    #[must_use]
    pub fn shakes(&self) -> &Shakes {
        &self.sim.shakes
    }

    /// The samples the last step started, in the order it started them, and after them
    /// those the pointer and the key handler have started since.
    #[must_use]
    pub fn sounds(&self) -> &[Sound] {
        &self.local.sounds
    }

    /// Takes the calls to the panel made since they were last taken, in order.
    #[cfg(test)]
    pub(crate) fn take_panel_calls(&mut self) -> Vec<PanelCall> {
        std::mem::take(&mut self.local.panel_calls)
    }

    /// Records a call to the panel.
    pub(crate) fn tell_panel(&mut self, call: PanelCall) {
        self.local.panel_calls.push(call);
    }

    /// The strength of the hopper of `player`'s part-o-matic, 0 with none.
    #[must_use]
    pub fn hopper(&self, player: Player) -> i16 {
        let machine = self.part_o_matic(player);
        let hopper = machine.and_then(|machine| self.machine_at(machine.index())?.hopper);
        hopper
            .and_then(|hopper| self.sim.objects.get(hopper.index()))
            .map_or(0, |hopper| hopper.strength)
    }

    /// Tells the panel the local player's hopper strength.
    fn tell_hopper(&mut self) {
        self.tell_panel(PanelCall::Hopper(self.hopper(LOCAL_PLAYER)));
    }

    /// The messages spoken about the keyboard player's tanks in the last step and since
    /// it ended, and what waits to be spoken.
    #[must_use]
    pub fn speech(&self) -> &Speech {
        &self.local.speech
    }

    /// Tells the world whether a spoken message is still playing. While one
    /// is, new messages are queued.
    pub fn set_speaking(&mut self, playing: bool) {
        self.local.speech.set_playing(playing);
    }

    /// Speaks `message` about the tank at `tank` with its driver's rank, when it is the
    /// keyboard player's or the message is [`Message::TankLost`] or [`Message::RadarOff`].
    fn speak(&mut self, tank: usize, message: Message) {
        let rank = self.driver_at(tank).map_or(0, |driver| driver.rank.rank);
        self.speak_with_rank(tank, message, rank);
    }

    /// Speaks `message` about the tank at `tank` as `speak` does, with a rank the caller
    /// worked out.
    fn speak_with_rank(&mut self, tank: usize, message: Message, rank: u8) {
        let owned = self.sim.objects[tank].owner == Some(LOCAL_PLAYER);
        if !owned && !matches!(message, Message::TankLost | Message::RadarOff) {
            return;
        }
        if let Some(number) = ObjectNumber::new(tank) {
            self.local.speech.say(number, message, rank);
        }
    }

    /// One step of the game.
    ///
    /// The orders given on the step before are carried out, then every object takes the step
    /// of its kind and its timers. Each object with no parent is then moved, rested on the
    /// ground and checked for what it hit, with its children carried along. Destroyed objects
    /// are freed, one waiting route search is made, and the effects, materials, sprites and the
    /// level's triggers take their step. An object made while the objects are being moved, such
    /// as a tank stacked from two parts, is moved on the same step. An order given now is
    /// carried out on the next step.
    ///
    /// A [`Flags::MOVED_ON_CHANGE`] object is moved only while it is aloft, has
    /// [`Flags::TOUCHED`], [`Flags::PLACE_AGAIN`] or [`Flags::PLACED`], or has moved or turned
    /// since the step began.
    ///
    /// The liquids' animation, the shakes and the queue of spoken messages step here too,
    /// though the original runs them from its drawing, view and sound code. Samples and
    /// messages started between steps stay listed for this one. The time left on cheat mode's
    /// name of a cheat, which the original does not have, counts down here.
    pub fn step(&mut self, tables: &Tables<'_>) {
        self.sim.cheats.start_step(self.sim.in_play);
        self.sim.cheat_mode.count_down();
        self.sim.in_play = true;
        let (sounds, spoken) = self.local.heard;
        self.local.sounds.drain(..sounds.min(self.local.sounds.len()));
        self.local.bolts.clear();
        self.local.speech.forget(spoken);
        self.local.speech.step();
        self.step_pictures();
        self.sim.shakes.count_down();
        self.sim.liquids.step(tables.trig);
        for object in &mut self.sim.objects {
            object.copy = object.pose;
        }
        self.carry_out_orders();
        self.step_kinds(tables);
        let mut index = 0;
        while index < self.sim.objects.len() {
            let object = &self.sim.objects[index];
            if !object.gone && object.parent.is_none() {
                self.look_at(index, tables);
                self.remake(index, None);
            }
            index += 1;
        }
        self.sim.rock = self.sim.rock.wrapping_add(lean::ROCK_STEP);
        self.sweep(tables);
        self.search_routes();
        self.step_effects(tables);
        self.step_materials();
        self.step_sprites();
        self.run_triggers(tables);
        self.sim.script.count_ending();
        self.sim.orders.turn_over();
        self.local.heard = (self.local.sounds.len(), self.local.speech.spoken().len());
    }

    /// Runs each object's step by its kind and then its timers, in object-number order. An
    /// object made during the pass in a later slot is stepped in this pass, and one freed in a
    /// later slot is not. A destroyed object has no step. The angle of the pulses of colour
    /// moves on once, after the pass, so every reader in a step sees the same angle and the
    /// first step of a level sees 0.
    fn step_kinds(&mut self, tables: &Tables<'_>) {
        let mut next = 0;
        while let Some(index) = (next < self.sim.objects.len()).then_some(next) {
            next += 1;
            if self.sim.objects[index].gone {
                continue;
            }
            match self.sim.objects[index].kind {
                Kind::Part(part) => self.step_part(index, part, tables),
                Kind::Tank => self.step_tank(index, tables),
                Kind::Magnet => self.step_magnet(index, tables.trig),
                Kind::Flyer => self.step_flyer(index),
                Kind::Pickup(_) => self.step_pickup(index),
                Kind::Machine(_) => self.step_machine(index, tables),
                Kind::Sheep(_) => self.step_sheep(index, tables),
                Kind::Shot(shot) => self.step_shot(index, shot, tables),
                Kind::Switch(switch) => self.step_switch(index, switch),
                Kind::GateHolder(gate) => self.step_gate(index, gate, tables.trig),
                Kind::Bubble { .. } => self.step_bubble(index, tables.trig),
                Kind::Transmitter(transmitter) => self.step_transmitter(index, transmitter),
                Kind::TurretHolder(turret) => self.step_turret(index, turret, tables),
                Kind::TurretTop(_) => self.step_top(index, tables.trig),
                Kind::Drop(_) => self.step_drop(index),
                Kind::ReceiverPiece(piece) => self.step_spin(index, piece, tables.trig),
                _ => {}
            }
            if !self.sim.objects[index].gone {
                self.run_timers(index, tables);
            }
        }
        self.sim.pulse_angle = self.sim.pulse_angle.wrapping_add(glow::PULSE_TURNS);
    }

    /// Moves the object at `index` by its velocity and rests it. A transmitter then has its
    /// reaches worked out again from its own box, and the model's box is thrown away.
    fn look_at(&mut self, index: usize, tables: &Tables<'_>) {
        const KEEP_MOVING: Flags = Flags::TOUCHED.union(Flags::PLACE_AGAIN).union(Flags::PLACED);
        let trig = tables.trig;
        let [x, _, z] = self.sim.objects[index].pose.position;
        let under = self.sim.map.ground_at(x, z);
        let (liquid_drag, sunk) = (self.liquid_drag(index), self.sunk(index));
        let object = &mut self.sim.objects[index];
        let on_change = object.flags.contains(Flags::MOVED_ON_CHANGE);
        if on_change
            && !object.flags.contains(Flags::MOVED)
            && (object.flags.intersects(KEEP_MOVING) || object.aloft || object.pose != object.copy)
        {
            object.flags.insert(Flags::MOVED);
        }
        if object.flags.contains(Flags::MOVED) {
            let settling = Settling {
                flags: object.flags,
                aloft: object.aloft,
                slope: under.slope,
                ground_drag: ground::drag_of(tables.surfaces, under.surface),
                reach: object.reaches.sphere.0,
                liquid_drag,
                sunk,
            };
            if sunk.is_some() && !object.aloft {
                object.lift();
            }
            let settled = velocity::settled(object.velocity.map(|part| part.0), &settling);
            object.velocity = settled.map(Fixed);
            if object.tumbles() {
                let turn = ends::tumbling(settled, object.reaches.sphere.0);
                let turned = object.world.turn_product(&turn.matrix(trig));
                object.pose.turn = seen::angles_under(object.pose.turn, &turned, trig);
            }
            if object.flags.contains(Flags::ANCHORED) {
                object.velocity = [Fixed::ZERO; 3];
                object.flags.remove(Flags::TOUCHED);
            }
            for (place, speed) in object.pose.position.iter_mut().zip(object.velocity) {
                place.0 = place.0.wrapping_add(speed.0);
            }
            let kind = object.kind;
            match kind {
                Kind::Carrier => self.move_carrier(index),
                Kind::Flyer => self.move_flyer(index, trig),
                _ => {}
            }
            self.rest(index, trig);
            match kind {
                Kind::Tank => self.settle_parts(index, trig),
                Kind::Machine(_) => self.refill_machine_box(index, trig),
                Kind::Receiver(_) => self.fit_receiver(index),
                Kind::Transmitter(_) => {
                    let object = &mut self.sim.objects[index];
                    object.model_bounds = object.bounds;
                    object.reaches = Reaches::of(&object.bounds);
                }
                _ => {}
            }
            self.after_move(index, tables);
        }
        let object = &mut self.sim.objects[index];
        if on_change && !object.flags.intersects(KEEP_MOVING) && !object.aloft {
            object.flags.remove(Flags::MOVED);
        }
    }
}
