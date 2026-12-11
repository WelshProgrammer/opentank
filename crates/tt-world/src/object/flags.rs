//! An object's flags.

bitflags::bitflags! {
    /// An object's flags. The named ones are those the step reads; the rest are kept as the
    /// level gives them.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct Flags: u32 {
        /// The step moves the object.
        const MOVED = 1 << 0;
        /// The object is tested against the ground after it moves.
        const GROUND_TESTED = 1 << 1;
        /// The object can hit and be hit.
        const HITS = 1 << 2;
        /// The object's box is kept inside the map.
        const HELD_IN_MAP = 1 << 3;
        /// The object is destroyed and freed when the step ends.
        const DESTROYED = 1 << 4;
        /// The checks after the object's last move found it hit something, landed or crossed
        /// the map's edge. It keeps the object moving on the next step and stops it tumbling.
        const TOUCHED = 1 << 5;
        /// The mover holds the object's speed to the reach of its sphere
        /// ([`Reaches::sphere`](super::Reaches::sphere)).
        const LIMITED = 1 << 6;
        /// The mover turns the object by its velocity as it tumbles.
        const TUMBLES = 1 << 7;
        /// On the ground the object is not pushed down a slope, its drag is not scaled by its
        /// speed, and the surface's drag wins over a liquid's.
        const NO_SLOPE_PUSH = 1 << 8;
        /// The mover clears the object's velocity on every move and skips the checks after a
        /// move and the edge test. In a bounce the object counts as heavy.
        /// [`TriggerAction::CloseObject`](tt_formats::level::TriggerAction::CloseObject) clears
        /// it and [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject)
        /// sets it.
        const ANCHORED = 1 << 9;
        /// The mover is to rest the object on the ground and place it again.
        const PLACE_AGAIN = 1 << 10;
        /// An object rested on the ground is tilted to its slope.
        const TILTS = 1 << 11;
        /// Set when the object is placed.
        const PLACED = 1 << 12;
        /// The step moves the object only when something about it has changed.
        const MOVED_ON_CHANGE = 1 << 13;
        /// The object's box crossed the map's edge. Set with [`Self::TOUCHED`] and cleared
        /// with it.
        const AT_EDGE = 1 << 14;
        /// The mover drags the object's velocity.
        const DRAGGED = 1 << 15;
        /// The object burns, taking a hit each time its wait runs out.
        const BURNING = 1 << 16;
        /// The object cannot be set burning.
        const FIREPROOF = 1 << 17;
        /// A hit does nothing to the object.
        const INVULNERABLE = 1 << 18;
        /// The object stays in the air when it would be put back on the ground.
        const STAYS_ALOFT = 1 << 19;
        /// The object stays on the ground when it would be lifted.
        const STAYS_DOWN = 1 << 20;
        /// The mover leaves out gravity and the push down a slope. A straight shot sets it and
        /// a lobbed one clears it.
        const NO_GRAVITY = 1 << 21;
        /// Starting a flash does nothing to the object. Nothing sets it, so every flash starts.
        const NEVER_FLASHES = 1 << 22;
        /// The object flashes, and a hit's first two values count four times and twice.
        const FLASHING = 1 << 23;
        /// A pulse of colour runs on the object.
        const HIGHLIGHTED = 1 << 24;
        /// An object in a liquid is pushed up towards its level.
        const FLOATS = 1 << 26;
        /// The object throws off pieces of the liquid it was in.
        const SHEDS_PIECES = 1 << 27;
        /// The test for a liquid under the object passes it by.
        const IGNORES_LIQUID = 1 << 28;
        /// A tank of the player at the keyboard loads the object when it hits it.
        const LOADED_BY_TANKS = 1 << 31;
        /// The mover stops the object when it is slower than a tenth of a map point a step.
        const STOPS_WHEN_SLOW = 1 << 30;
        /// The flags every new object starts with: [`Self::MOVED`], [`Self::GROUND_TESTED`],
        /// [`Self::HITS`], [`Self::HELD_IN_MAP`], [`Self::PLACE_AGAIN`], [`Self::TILTS`],
        /// [`Self::PLACED`], [`Self::DRAGGED`], [`Self::FIREPROOF`], [`Self::INVULNERABLE`]
        /// and [`Self::STOPS_WHEN_SLOW`].
        const NEW = (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 10) | (1 << 11) | (1 << 12)
            | (1 << 15) | (1 << 17) | (1 << 18) | (1 << 30);
        /// The flags of a gate's tower.
        const GATE_TOWER = Self::GATE_HOLDER.bits() | Self::MOVED_ON_CHANGE.bits();
        /// The flags of a half of a gate's fence: a tower's, without ground tests or hits.
        const GATE_FENCE = Self::GATE_TOWER.bits() & !Self::GROUND_TESTED.bits() & !Self::HITS.bits();
        /// The flags of a gate's holder.
        const GATE_HOLDER = Self::TANK.bits() | Self::ANCHORED.bits();
        /// The flags the maker of a tank leaves.
        const TANK = (Self::NEW.bits() & !Self::TILTS.bits() & !Self::DRAGGED.bits() & !Self::STOPS_WHEN_SLOW.bits())
            | Self::NO_SLOPE_PUSH.bits()
            | Self::NO_GRAVITY.bits();
        /// The flags the crane's makers leave on its carrier: a flyer's with
        /// [`Self::GROUND_TESTED`], [`Self::HITS`] and [`Self::HELD_IN_MAP`].
        const CARRIER = Self::FLYER.bits() | (1 << 1) | (1 << 2) | (1 << 3);
        /// The flags the maker of a crane's flyer leaves: [`Self::MOVED`],
        /// [`Self::PLACE_AGAIN`], [`Self::PLACED`], [`Self::FIREPROOF`],
        /// [`Self::INVULNERABLE`], [`Self::STAYS_ALOFT`] and [`Self::NO_GRAVITY`].
        const FLYER = (1 << 0) | (1 << 10) | (1 << 12) | (1 << 17) | (1 << 18) | (1 << 19) | (1 << 21);
        /// The flags the maker of a pickup leaves.
        const PICKUP = Self::NEW.bits() | Self::NO_SLOPE_PUSH.bits() | Self::MOVED_ON_CHANGE.bits();
        /// The flags the maker of a drop of liquid leaves.
        const DROP = Self::NEW.bits() | Self::STAYS_ALOFT.bits();
        /// The flags the maker of a tank part leaves: a new object's without
        /// [`Self::FIREPROOF`] and [`Self::INVULNERABLE`], with [`Self::TUMBLES`] and
        /// [`Self::MOVED_ON_CHANGE`].
        const PART = (Self::NEW.bits() & !(1 << 17) & !(1 << 18)) | (1 << 7) | Self::MOVED_ON_CHANGE.bits();
        /// The flags the maker of a crate, a barrel or a canister leaves: a new object's with
        /// [`Self::TUMBLES`], [`Self::MOVED_ON_CHANGE`] and [`Self::LOADED_BY_TANKS`].
        const CRATE = Self::NEW.bits() | (1 << 7) | Self::MOVED_ON_CHANGE.bits()
            | Self::LOADED_BY_TANKS.bits();
        /// The flags the maker of a length of wall leaves: [`Self::MOVED`], [`Self::HITS`],
        /// [`Self::NO_SLOPE_PUSH`], [`Self::ANCHORED`], [`Self::PLACE_AGAIN`],
        /// [`Self::PLACED`], [`Self::MOVED_ON_CHANGE`], [`Self::FIREPROOF`],
        /// [`Self::INVULNERABLE`], [`Self::STAYS_DOWN`] and [`Self::NO_GRAVITY`].
        const WALL = (1 << 0) | (1 << 2) | (1 << 8) | (1 << 9) | (1 << 10) | (1 << 12) | (1 << 13)
            | (1 << 17) | (1 << 18) | (1 << 20) | (1 << 21);
        /// The flags of a transmitter.
        const TRANSMITTER = Self::NEW.bits() | Self::NO_SLOPE_PUSH.bits() | Self::ANCHORED.bits()
            | Self::MOVED_ON_CHANGE.bits() | Self::FLOATS.bits();
        /// The flags the makers of the hopper and the ring of a part-o-matic leave.
        const HOPPER_OR_RING = Self::NEW.bits() & !Self::INVULNERABLE.bits();
        /// The flags the maker of a part-o-matic's funnel leaves.
        const FUNNEL = (Self::NEW.bits() & !Self::DRAGGED.bits() & !Self::INVULNERABLE.bits()
            & !Self::STOPS_WHEN_SLOW.bits())
            | Self::NO_SLOPE_PUSH.bits() | Self::ANCHORED.bits() | Self::MOVED_ON_CHANGE.bits()
            | Self::STAYS_DOWN.bits() | Self::NO_GRAVITY.bits();
        /// The flags the maker of a part-o-matic's holder leaves.
        const MACHINE = (Self::NEW.bits() & !Self::DRAGGED.bits() & !Self::STOPS_WHEN_SLOW.bits())
            | Self::NO_SLOPE_PUSH.bits() | Self::ANCHORED.bits() | Self::INVULNERABLE.bits() | Self::NO_GRAVITY.bits();
        /// The flags the maker of a sheep leaves: a new object's without
        /// [`Self::FIREPROOF`], [`Self::INVULNERABLE`] and [`Self::STOPS_WHEN_SLOW`], with
        /// [`Self::TUMBLES`], [`Self::NO_SLOPE_PUSH`] and [`Self::FLOATS`]. Without
        /// [`Self::MOVED_ON_CHANGE`], the step moves a sheep every time.
        const SHEEP = (Self::NEW.bits() & !(1 << 17) & !(1 << 18) & !Self::STOPS_WHEN_SLOW.bits())
            | (1 << 7) | Self::NO_SLOPE_PUSH.bits() | Self::FLOATS.bits();
        const _ = !0;
    }
}
