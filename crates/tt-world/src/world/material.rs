//! Material animations in the world: the step every object's animation takes
//! and the world matrices remade after the mover.

use tt_formats::objects::Part;
use tt_maths::Matrix;

use super::World;
use crate::drive::squares::classes;
use crate::drive::{EngineChange, wheel_class};
use crate::material::{Material, MaterialNumber, Shown};
use crate::object::Kind;

impl World {
    /// Starts material animation `number` on an object. A number past the 21 animations
    /// starts none and is warned of.
    pub(crate) fn start_material(&mut self, index: usize, number: MaterialNumber) {
        if number.get() >= Material::ANIMATIONS {
            let object = &self.sim.objects[index];
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "material animation",
                number.get(),
                key = object.type_number,
                object = index,
                kind = ?object.kind,
                type_number = ?object.type_number
            );
        }
        self.sim.objects[index].material.start(number);
    }

    /// Starts the material animation of each engine among the parts of the tank at `tank`:
    /// [`MaterialNumber::SHAKES_HARD`] for engines 0 to 2, of the stone age,
    /// [`MaterialNumber::STRETCHES`] for 3 to 5, the medieval ones, and
    /// [`MaterialNumber::WOBBLES`] for 6 to 8, the modern ones. An engine numbered 9 or more
    /// starts none.
    pub(super) fn start_engines(&mut self, tank: usize) {
        for part in self.sim.objects[tank].parts().to_vec() {
            let Kind::Part(Part::Engine(engine)) = self.sim.objects[part.index()].kind else {
                continue;
            };
            let number = match engine.get() {
                0..=2 => MaterialNumber::SHAKES_HARD,
                3..=5 => MaterialNumber::STRETCHES,
                6..=8 => MaterialNumber::WOBBLES,
                _ => continue,
            };
            self.start_material(part.index(), number);
        }
    }

    /// Stops the engines of the tank at `tank`: each engine among its parts stops its model
    /// and material animations and takes its type's model again, and the driver marks the
    /// engines stopped.
    pub(super) fn stop_engines(&mut self, tank: usize) {
        for part in self.sim.objects[tank].parts().to_vec() {
            let object = &mut self.sim.objects[part.index()];
            if matches!(object.kind, Kind::Part(Part::Engine(_))) {
                object.animation.stop();
                object.model = object.type_number;
                object.material.stop();
            }
        }
        if let Some(driver) = self.driver_at(tank) {
            driver.stop_engines();
        }
    }

    /// Makes the changes to the engines of the tank at `tank` that its drive asked for, in
    /// order. A drive that ends stops them unless the tank stands on a hover base.
    pub(super) fn change_engines(&mut self, tank: usize) {
        let Some(driver) = self.driver_at(tank) else {
            return;
        };
        for change in driver.take_engine_changes() {
            match change {
                EngineChange::Start => self.start_engines(tank),
                EngineChange::Stop => {
                    let first = self.sim.objects[tank]
                        .parts()
                        .first()
                        .map(|part| self.sim.objects[part.index()].kind);
                    let class = match first {
                        Some(Kind::Part(Part::Wheels(wheels))) => wheel_class(wheels.get()),
                        _ => None,
                    };
                    if class != Some(classes::HOVER) {
                        self.stop_engines(tank);
                    }
                }
            }
        }
    }

    /// The step of every object's material animation.
    pub(super) fn step_materials(&mut self) {
        for object in &mut self.sim.objects {
            object.material.step();
        }
    }

    /// Remakes the world matrix of the object at `index` while its material animation runs,
    /// then those of the objects under it, with `within` the world matrix of its parent.
    ///
    /// The animation's frame is applied inside the object's own matrix, or to its turn alone
    /// for a [`Shown::TurnOnly`] animation. An object with no parent loses the low 8 bits of
    /// its position while its animation runs. An object with no animation keeps the matrix
    /// [`World::rebuild`] gave it, even under a scaled parent.
    pub(super) fn remake(&mut self, index: usize, within: Option<Matrix>) {
        let object = &mut self.sim.objects[index];
        if let Some(shown) = object.material.shown() {
            let placed = match shown {
                Shown::InModel(frame) => object.own.product(&frame),
                Shown::TurnOnly(frame) => frame
                    .turn_product(&object.own)
                    .with_translation(object.own.translation()),
            };
            object.world = within.unwrap_or(Matrix::IDENTITY).product(&placed);
        }
        let world = object.world;
        for child in 0..self.sim.objects[index].children.len() {
            let child = self.sim.objects[index].children[child];
            self.remake(child.index(), Some(world));
        }
    }
}
