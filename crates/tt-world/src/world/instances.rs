//! The instances of a level in the order the drawing walks them.

use std::cmp::Reverse;
use std::collections::HashMap;

use super::World;
use crate::effect::{Effect, EffectNumber, Sort};
use crate::object::{Drawn, Object};
use crate::sprite::Sprite;

/// What owns an instance.
#[derive(Debug, Clone, Copy)]
pub enum Instance<'a> {
    /// An object with a model.
    Object(&'a Object),
    /// A terrain sprite and its effect record, which holds its picture animation. The
    /// record is drawn as the sprite.
    Sprite(&'a Sprite, &'a Effect),
    /// Any other effect record.
    Effect(&'a Effect),
}

impl World {
    /// Takes what a frame reports of the objects it drew: for each, by when it was made
    /// among the instances, whether its model reached the picture. That sets or clears
    /// the drawn bit the mover's tumble wants. An object the frame left out keeps its bit.
    pub fn note_drawn(&mut self, on_screen: &[(u64, bool)]) {
        let reached: HashMap<u64, bool> = on_screen.iter().copied().collect();
        for object in self.sim.objects.iter_mut().filter(|object| !object.gone) {
            if let Some(reached) = reached.get(&object.made) {
                object.drawn = if *reached {
                    Drawn::OnPicture
                } else {
                    Drawn::OffPicture
                };
            }
        }
    }

    /// The count for the next instance made.
    pub(super) fn next_instance(&mut self) -> u64 {
        let made = self.sim.instances_made;
        self.sim.instances_made += 1;
        made
    }

    /// Takes a record for `effect`, whose instance is the newest of the level.
    pub(super) fn take_effect(&mut self, effect: Effect) -> Option<EffectNumber> {
        let made = self.sim.instances_made;
        let number = self.sim.effects.take(Effect { made, ..effect })?;
        self.sim.instances_made += 1;
        Some(number)
    }

    /// The instances in use, from the newest to the oldest: the order of the list each new
    /// instance is pushed on the front of as it is made, which the drawing's loop over the
    /// instances walks from its head. Objects, terrain sprites and effects are in the one
    /// list by the time each was made, whatever slot it took.
    ///
    /// An object's instance is taken to be made as the object is, and an object with no
    /// model has none.
    #[must_use]
    pub fn instances(&self) -> Vec<Instance<'_>> {
        let sprites: HashMap<EffectNumber, &Sprite> = self
            .sim
            .sprites
            .iter()
            .filter_map(|sprite| Some((sprite.record()?, sprite)))
            .collect();
        let objects = self
            .sim
            .objects
            .iter()
            .filter(|object| !object.gone && object.model.is_some())
            .map(|object| (object.made, Instance::Object(object)));
        let effects = self.sim.effects.iter().map(|(number, effect)| {
            let sprite = sprites.get(&number).filter(|_| effect.sort == Sort::Sprite);
            let instance = sprite.map_or(Instance::Effect(effect), |sprite| {
                Instance::Sprite(sprite, effect)
            });
            (effect.made, instance)
        });
        let mut instances: Vec<_> = objects.chain(effects).collect();
        instances.sort_by_key(|(made, _)| Reverse(*made));
        instances.into_iter().map(|(_, instance)| instance).collect()
    }
}
