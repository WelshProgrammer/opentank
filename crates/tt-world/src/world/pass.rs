//! What the drawing's loop over the instances changes in the world.

use tt_formats::objects::TypeNumber;

use super::{Tables, World};
use crate::effect::EffectFlags;
use crate::local::view::{self, MapView};

impl World {
    /// What drawing a frame changes in the world, run once after each step with the frame's
    /// map view.
    ///
    /// A shown object in view and drawn as a model steps its chrome animation, so the
    /// chrome of an object out of view holds its frame. An effect out of view is queued to
    /// be freed unless it is [`EffectFlags::KEPT_OUT_OF_VIEW`], and one in view steps its
    /// chrome as an object does.
    pub fn drawing_pass(&mut self, tables: &Tables<'_>, view: &MapView) {
        self.instance_pass(tables, *view);
    }

    /// What the panel redrawing the whole screen changes in the world: the frame is drawn a
    /// second time with `view`, so the liquids' animation steps once more and
    /// [`World::drawing_pass`] runs again.
    pub fn draw_again(&mut self, tables: &Tables<'_>, view: &MapView) {
        self.sim.liquids.step(tables.trig);
        self.instance_pass(tables, *view);
    }

    fn instance_pass(&mut self, tables: &Tables<'_>, view: MapView) {
        let side = self.sim.map.height();
        let radius = |model: TypeNumber| view::radius(tables.models, tables.pictures, model);
        for index in 0..self.sim.objects.len() {
            let object = &self.sim.objects[index];
            let Some(number) = object.model.filter(|_| !object.gone && !object.hidden) else {
                continue;
            };
            let drawn_as_model = tables.pictures.of_type(number).is_none();
            if drawn_as_model && view.sees(side, object.world.translation(), radius(number)) {
                self.step_chrome(index, tables);
            }
        }
        for number in self.sim.effects.newest_first() {
            let Some(effect) = self.sim.effects.get(number) else {
                continue;
            };
            let kept = effect.flags.contains(EffectFlags::KEPT_OUT_OF_VIEW);
            let model = TypeNumber::new(effect.model);
            let seen = model.is_none_or(|model| view.sees(side, effect.position(), radius(model)));
            let drawn_as_model = model.is_some_and(|model| tables.pictures.of_type(model).is_none());
            let faces = effect.faces(tables.models);
            if !kept && !seen {
                self.sim.effects.queue(number);
            } else if seen && drawn_as_model {
                self.change_effect(number, |effect| effect.retexture.step(faces));
            }
        }
    }
}
