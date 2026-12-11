//! The transmitter and its two states: deployed, when it is anchored and plays its
//! idle animation, and folded down into a crate, when it is loose and a tank can load it.

use tt_formats::Fixed;
use tt_formats::era::EraNumber;
use tt_formats::objects::TypeNumber;

use super::{Tables, World};
use crate::animation::{self, AnimationNumber};
use crate::create::bounds_of;
use crate::object::{Bounds, Flags, Kind, Reaches, Transmitter};
use crate::sound::Sample;

/// The model a transmitter takes when it folds and comes loose, by its era.
const LOOSE_MODELS: [u16; 4] = [114, 254, 393, 527];

/// The sample either command plays, by the transmitter's era, from that era's bank.
const SAMPLES: [Sample; 4] = [
    Sample::STONE_AGE_TRMTR_COMMAND_SILENT,
    Sample::MEDIEVAL_TRMTR_COMMAND_SILENT,
    Sample::MODERN_TRMTR_COMMAND_SILENT,
    Sample::FUTURE_TRMTR_COMMAND_SILENT,
];

/// How far along x and z the box of a loose transmitter may reach.
const REACH: i32 = 55_705;

/// `bounds` with its x and z kept within [`REACH`] each way.
fn kept_within(bounds: Bounds) -> Bounds {
    let [x0, y0, z0] = bounds.lowest;
    let [x1, y1, z1] = bounds.highest;
    let low = |edge: Fixed| Fixed(edge.0.max(-REACH));
    let high = |edge: Fixed| Fixed(edge.0.min(REACH));
    Bounds {
        lowest: [low(x0), y0, low(z0)],
        highest: [high(x1), y1, high(z1)],
    }
}

impl World {
    /// [`TriggerAction::CloseObject`](tt_formats::level::TriggerAction::CloseObject) on a
    /// transmitter that is not loose: it becomes [`Flags::LOADED_BY_TANKS`] and takes the
    /// folded model of its era, with that model's box kept within [`REACH`] across the
    /// ground. Its sample plays, it is no longer [`Flags::ANCHORED`], so it is free to
    /// move, and it is loose.
    ///
    /// An era above 3 has no model or sample here: the original reads both from past
    /// its tables, and no animation is started for it. Any other starts the animation
    /// [`animation::transmitter_loosens`] gives for its era.
    pub(super) fn loosen_transmitter(&mut self, index: usize, transmitter: Transmitter, tables: &Tables<'_>) {
        if transmitter.loose {
            return;
        }
        let model = LOOSE_MODELS.get(transmitter.era.index()).copied();
        let model = model.and_then(|model| TypeNumber::try_from(model).ok());
        let bounds = model.and_then(|model| bounds_of(tables, model));
        let object = &mut self.sim.objects[index];
        object.flags.insert(Flags::LOADED_BY_TANKS);
        if let Some(bounds) = bounds {
            object.model = model;
            object.bounds = kept_within(bounds);
        }
        object.reaches = Reaches::of(&object.bounds);
        object.model_bounds = object.bounds;
        object.flags.remove(Flags::ANCHORED);
        object.kind = Kind::Transmitter(Transmitter {
            loose: true,
            ..transmitter
        });
        self.animate_transmitter(index, transmitter, animation::transmitter_loosens);
        self.play_transmitter(index, transmitter);
    }

    /// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject) on a
    /// loose transmitter: no tank can load it, it takes back its model's box, its sample
    /// plays, it is [`Flags::ANCHORED`] and it is no longer loose. Its model stays until
    /// the animation [`animation::transmitter_fastens`] gives for its era changes it.
    pub(super) fn fasten_transmitter(&mut self, index: usize, transmitter: Transmitter) {
        if !transmitter.loose {
            return;
        }
        let object = &mut self.sim.objects[index];
        object.flags.remove(Flags::LOADED_BY_TANKS);
        object.bounds = object.model_bounds;
        object.reaches = Reaches::of(&object.bounds);
        object.flags.insert(Flags::ANCHORED);
        object.kind = Kind::Transmitter(Transmitter {
            loose: false,
            ..transmitter
        });
        self.animate_transmitter(index, transmitter, animation::transmitter_fastens);
        self.play_transmitter(index, transmitter);
    }

    /// The step of a transmitter: one that is not loose and has no animation
    /// running starts the animation [`animation::transmitter_rests`] gives for its era, so
    /// it plays over and over with a step between two runs.
    pub(super) fn step_transmitter(&mut self, index: usize, transmitter: Transmitter) {
        if !transmitter.loose && self.sim.objects[index].animation.number().is_none() {
            self.animate_transmitter(index, transmitter, animation::transmitter_rests);
        }
    }

    fn animate_transmitter(
        &mut self,
        index: usize,
        transmitter: Transmitter,
        of: fn(EraNumber) -> Option<AnimationNumber>,
    ) {
        if let Some(number) = of(transmitter.era) {
            self.animate(index, number);
        }
    }

    fn play_transmitter(&mut self, index: usize, transmitter: Transmitter) {
        let Some(sample) = SAMPLES.get(transmitter.era.index()).copied() else {
            return;
        };
        self.play(sample, index);
    }
}
