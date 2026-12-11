//! Taking a part off a tank, and what becomes of a tank that is left with too
//! little to be one.

use tt_formats::Fixed;
use tt_formats::objects::{Part, PartKind, WheelFlags};
use tt_formats::trig::TrigTable;
use tt_maths::TurnUnits as _;

use super::{World, turned_about_y};
use crate::LOCAL_PLAYER;
use crate::local::panel::PanelCall;
use crate::local::speech::Message;
use crate::object::{Flags, Kind, ObjectNumber, PartBits, Pose, Shadow, TeamColour};
use crate::seen;
use crate::shade::ShadeTable;
use crate::sound::Sample;

impl World {
    /// Takes the part at `part` off the tank at `tank`.
    ///
    /// The part leaves the tank. A tank whose list no longer holds wheels straight before
    /// an engine, or an engine straight before a weapon, then loses every part it has left
    /// the same way, bottom first, puts down what it carries, stops being
    /// [`Flags::HITS`] and is destroyed. Last the first part left casts the tank's shadow
    /// and the others none, and the cargo is stacked again on the first part. The sum of
    /// the parts' full strengths, which the original keeps on a tank and nothing reads, is
    /// not kept. The tank's speed limit follows from its weight and its parts each step.
    pub(super) fn take_off(&mut self, tank: usize, part: usize, trig: &TrigTable) {
        self.leave(tank, part, trig);
        if !self.still_a_tank(tank) {
            while let Some(first) = self.sim.objects[tank].parts().first().copied() {
                self.leave(tank, first.index(), trig);
            }
            self.unload_all(tank, trig);
            self.sim.objects[tank].flags.remove(Flags::HITS);
            self.destroy(tank);
        }
        let taken = &mut self.sim.objects[part];
        taken.copy = taken.pose;
        self.share_shadow(tank);
        self.restack_cargo(tank, trig);
    }

    /// One part leaving its tank.
    ///
    /// The part stops glowing and its material animation, and a part with a model takes
    /// the plain shade. A radar dish halts its tank first ([`World::take_off_radar`]).
    /// When the bottom part goes the tank is put in the air, and with more than 2 parts it
    /// rises to the second part ([`World::rise_to`]). The part is put in the air and
    /// stands where it stood as an object of its own, still, and its weight comes off the
    /// tank's. Amphibious wheels take [`Flags::FLOATS`] off the tank. Wheels and an engine
    /// stop their model animation, an engine takes its own type's model again, and wheels,
    /// an engine and a weapon cast their shadow again. While parts remain the tank takes the side
    /// of the top one and the panel is told when the tank is the pointer's object.
    fn leave(&mut self, tank: usize, part: usize, trig: &TrigTable) {
        let leaving = &mut self.sim.objects[part];
        leaving.material.stop();
        leaving.glow.light = 0;
        if leaving.model.is_some() {
            leaving.shade_row = Some(ShadeTable::Plain.number());
        }
        let kind = match self.sim.objects[part].kind {
            Kind::Part(kind) => Some(kind),
            _ => None,
        };
        if matches!(kind, Some(Part::Radar(_))) {
            self.take_off_radar(tank, part, trig);
        }
        let listed = self.sim.objects[tank].parts().to_vec();
        if listed.first().map(|first| first.index()) == Some(part) {
            self.sim.objects[tank].aloft = true;
            if let [_, second, _, ..] = listed[..] {
                self.rise_to(tank, second.index(), part, trig);
            }
        }
        self.sim.objects[part].lift();
        if let Some(taken) = ObjectNumber::new(part) {
            self.sim.objects[tank].lose_child(taken);
        }

        let seen = self.seen(part, None, trig);
        let pose = Pose {
            position: seen.translation().map(Fixed),
            turn: seen::angles(&seen, trig),
        };
        self.sim.objects[part].parent = None;
        self.place(part, pose, trig);
        let freed = &mut self.sim.objects[part];
        freed.velocity = [Fixed::ZERO; 3];
        freed.copy = pose;
        let weight = freed.weight;
        let tank_weight = &mut self.sim.objects[tank].weight;
        *tank_weight = Fixed(tank_weight.0.wrapping_sub(weight.0));
        match kind {
            Some(Part::Wheels(number)) => {
                if self.wheels_float(number.get()) {
                    self.sim.objects[tank].flags.remove(Flags::FLOATS);
                }
                let wheels = &mut self.sim.objects[part];
                wheels.shadow = Shadow::Cast;
                wheels.animation.stop();
            }
            Some(Part::Engine(_)) => {
                let engine = &mut self.sim.objects[part];
                engine.shadow = Shadow::Cast;
                engine.animation.stop();
                engine.model = engine.type_number;
            }
            Some(Part::Weapon(_)) => self.sim.objects[part].shadow = Shadow::Cast,
            Some(Part::Radar(_)) | None => {}
        }

        let side = self.sim.objects[tank]
            .parts()
            .last()
            .map(|last| self.sim.objects[last.index()].side);
        if let Some(side) = side {
            self.sim.objects[tank].side = side;
            self.tell_lost(tank);
        }
    }

    /// A radar dish taken off its tank: the tank's wait effect is freed, it loses
    /// [`Flags::FLOATS`] on amphibious wheels and gives back its squares, and a keyboard
    /// player's tank says [`Message::RadarOff`] while the level is played. The engines
    /// stop, the dish stops spinning and takes the radar colour, and the tank leaves its
    /// player's list, its chain and the keyboard player's choice, with the panel told.
    /// Then the dish casts its shadow again, the tank is halted ([`World::halt`]) and owned
    /// by nobody, its rank count starts at 100, and the dish's marker animation ends.
    fn take_off_radar(&mut self, tank: usize, radar: usize, trig: &TrigTable) {
        const RANK_COUNT: u16 = 100;
        let number = self.tank_number(tank);
        if let Some(number) = number
            && let Some(effect) = self.sim.driving.tanks[number.index()].1.wait_effect.take()
        {
            self.sim.effects.queue(effect);
        }
        let first = self.sim.objects[tank].parts().first().map(|first| first.index());
        if let Some(Kind::Part(Part::Wheels(wheels))) = first.map(|first| self.sim.objects[first].kind)
            && self.wheels_float(wheels.get())
        {
            self.sim.objects[tank].flags.remove(Flags::FLOATS);
        }
        if let Some(number) = number {
            self.sim.driving.held.free(number);
        }
        let keyboard = self.sim.objects[tank].owner == Some(LOCAL_PLAYER);
        if keyboard && self.sim.in_play {
            self.speak(tank, Message::RadarOff);
        }
        self.stop_engines(tank);
        self.sim.objects[radar].marks.dish_speed = 0;
        self.unlist_tank(tank);
        self.sim.objects[radar].colour = Some(TeamColour::RADAR);
        if keyboard {
            if let Some(chosen) = ObjectNumber::new(tank) {
                self.drop_chosen(chosen);
            }
            self.tell_panel(PanelCall::Refresh);
        }
        self.unfile(tank);
        self.sim.objects[radar].shadow = Shadow::Cast;
        self.halt(tank, trig);
        self.change_engines(tank);
        self.sim.objects[tank].owner = None;
        if let Some(driver) = self.driver_at(tank) {
            driver.rank.count = RANK_COUNT;
        }
        self.sim.objects[radar].marker.end();
    }

    /// Whether wheels numbered `number` are
    /// [`WheelFlags::AMPHIBIOUS`], which makes a tank they are fitted to
    /// [`Flags::FLOATS`].
    fn wheels_float(&self, number: u8) -> bool {
        self.sim
            .driving
            .wheels_record(number)
            .is_some_and(|wheels| wheels.flags.contains(WheelFlags::AMPHIBIOUS))
    }

    /// Stacks the cargo of the tank at `tank` again on its first part, when that is live:
    /// from the first part's y plus its least y, each live load in order is
    /// placed with its least y there, and the next goes on its greatest y.
    fn restack_cargo(&mut self, tank: usize, trig: &TrigTable) {
        let Some(first) = self.sim.objects[tank].parts().first().map(|first| first.index()) else {
            return;
        };
        let first = &self.sim.objects[first];
        if first.gone {
            return;
        }
        let mut y = first.pose.position[1].0.wrapping_add(first.bounds.lowest[1].0);
        for load in self.sim.objects[tank].cargo().to_vec() {
            let load = load.index();
            if self.sim.objects[load].gone {
                continue;
            }
            let mut pose = self.sim.objects[load].pose;
            let placed = y.wrapping_sub(self.sim.objects[load].bounds.lowest[1].0);
            pose.position[1] = Fixed(placed);
            self.place(load, pose, trig);
            y = self.sim.objects[load].bounds.highest[1].0.wrapping_add(placed);
        }
    }

    /// Moves the tank up by the height between its parts `first` and `second`, and every
    /// listed part down within it by as much, so the parts keep their world heights. The
    /// tank is marked [`Flags::PLACE_AGAIN`].
    fn rise_to(&mut self, tank: usize, second: usize, first: usize, trig: &TrigTable) {
        let world_y = |index: usize| self.sim.objects[index].world.translation()[1];
        let rise = world_y(second).wrapping_sub(world_y(first));
        let mut pose = self.sim.objects[tank].pose;
        pose.position[1].0 = pose.position[1].0.wrapping_add(rise);
        self.place(tank, pose, trig);
        self.sim.objects[tank].flags.insert(Flags::PLACE_AGAIN);
        for listed in self.sim.objects[tank].parts().to_vec() {
            let mut pose = self.sim.objects[listed.index()].pose;
            pose.position[1].0 = pose.position[1].0.wrapping_sub(rise);
            self.place(listed.index(), pose, trig);
        }
    }

    /// Whether the tank's list still holds wheels straight before an engine or an engine
    /// straight before a weapon.
    fn still_a_tank(&self, tank: usize) -> bool {
        let kind_of = |number: &ObjectNumber| match self.sim.objects[number.index()].kind {
            Kind::Part(part) => Some(part.kind()),
            _ => None,
        };
        let kinds: Vec<Option<PartKind>> = self.sim.objects[tank].parts().iter().map(kind_of).collect();
        kinds.windows(2).any(|pair| {
            matches!(
                pair,
                [Some(PartKind::Wheels), Some(PartKind::Engine)]
                    | [Some(PartKind::Engine), Some(PartKind::Weapon)]
            )
        })
    }

    /// Step 1 of the tank's step: a tank whose weapons load it past the power of its
    /// engines throws off its top part. The part rises a fifth of a map point and flies
    /// off up and out at 0.4 of a map point a step each way, in a random direction. It
    /// waits 12 steps to steer ([`PartBits::STEER_WAIT`]), and [`Sample::BOINGS`] plays
    /// at it.
    pub(super) fn throw_off_overload(&mut self, tank: usize, trig: &TrigTable) {
        const RISE: i32 = 13_107;
        const THROWN: (i32, i32) = (26_214, 26_214);
        const STEERS_AFTER: u8 = 12;
        let (power, load) = self.power_and_load(tank);
        let Some(part) = self.sim.objects[tank].parts().last().map(|part| part.index()) else {
            return;
        };
        if load <= power {
            return;
        }
        self.take_off(tank, part, trig);
        let mut pose = self.sim.objects[part].pose;
        pose.position[1].0 = pose.position[1].0.wrapping_add(RISE);
        self.place(part, pose, trig);
        let angle = (self.sim.random.draw() & u16::ANGLE_MASK).cast_signed();
        let (x, z) = turned_about_y((0, THROWN.1), angle, trig);
        let object = &mut self.sim.objects[part];
        object.velocity = [x, THROWN.0, z].map(Fixed);
        object.marks.bits.insert(PartBits::STEER_WAIT);
        object.marks.steer_wait = STEERS_AFTER;
        self.play(Sample::BOINGS, part);
    }
}
