//! One object of the world: what it is, where it is and what it hangs from.

use tt_formats::Fixed;
use tt_formats::level::{Placement, Position};
use tt_formats::liquid::Liquid;
use tt_formats::model::FaceFlags;
use tt_formats::objects::{ObjectClass, Part, TypeNumber};
use tt_formats::player::Player;
use tt_map::GroundBox;
use tt_maths::{Matrix, Turn, TurnOrder};

use crate::animation::Animation;
use crate::armour::Armour;
use crate::chrome::Retexture;
use crate::drawing;
use crate::effect::{Frames, Picture};
use crate::machine::{Machine, Sheep};
use crate::marker::Marker;
use crate::material::Material;
use crate::shot::Shot;
use crate::weapon::WeaponState;

mod bounds;
mod flags;
mod records;

pub use bounds::{Bounds, Reaches};
pub use flags::Flags;

pub use records::{
    Boulder, BubbleHolder, Drop, GateBits, GateHolder, Pickup, Receiver, ReceiverPiece, Switch, SwitchMode,
    TopBits, Transmitter, TurretHolder, TurretTop,
};

/// The raw object number that names no object: what an order, an attack's target and an alias
/// whose object is gone hold.
pub const NO_OBJECT: u16 = 65_535;

/// An object's place in [`World::objects`](crate::World::objects).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct ObjectNumber(u16);

impl ObjectNumber {
    /// How many objects a world holds at most: the game's table of object addresses has
    /// 512 entries.
    pub const MAX: usize = 512;

    /// The number of the object at `index`, or `None` past the last an object can have.
    #[must_use]
    pub fn new(index: usize) -> Option<Self> {
        u16::try_from(index).ok().filter(|_| index < Self::MAX).map(Self)
    }

    /// The number as orders and records carry it.
    #[must_use]
    pub fn raw(self) -> u16 {
        self.0
    }

    /// The number as an index.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// What an object is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    /// A tank part lying loose on the map.
    Part(Part),
    /// A projectile, with its attached record.
    Shot(Shot),
    /// The crane's flyer: a pterodactyl, a dragon, a helicopter or a saucer.
    Flyer,
    /// The magnet or claw the crane lifts with.
    Magnet,
    /// What the magnet hangs from, which has no model.
    Carrier,
    /// A boulder.
    Boulder(Boulder),
    /// What holds an object and the bubble round it.
    BubbleHolder(BubbleHolder),
    /// The model of a bubble, drawn with added flags 24,585, or 16,393 on a step that found
    /// its holder touched.
    Bubble {
        /// Whether the last step found the holder touched.
        touched: bool,
    },
    /// A sheep.
    Sheep(Sheep),
    /// A length of wall or its end piece.
    Wall,
    /// A crate, a barrel or a canister.
    Crate,
    /// A transmitter: a squat machine with an aerial that folds down into a crate.
    /// Deployed it is anchored and plays an idle animation; folded it is loose, and a tank can
    /// load and carry it, where it takes the room of three loads.
    Transmitter(Transmitter),
    /// A switch from [`Array::Switches`](tt_formats::level::Array::Switches), drawn as a flat
    /// picture.
    Switch(Switch),
    /// A tank, which has no model of its own: its parts are its children, the lowest first.
    Tank,
    /// A pickup from [`Array::Pickups`](tt_formats::level::Array::Pickups), drawn as a flat
    /// picture.
    Pickup(Pickup),
    /// A drop of liquid.
    Drop(Drop),
    /// The object with no model that holds a gate together.
    GateHolder(GateHolder),
    /// A tower of a gate.
    GateTower,
    /// A half of a gate's fence, with the number of the gate's holder.
    GateFence(Option<ObjectNumber>),
    /// A part-o-matic, which has no model: its ring and its hopper are below it.
    Machine(Machine),
    /// A part-o-matic's hopper, which takes what is dropped into the machine.
    Hopper,
    /// A part-o-matic's ring, which sheep run on.
    Ring,
    /// A part-o-matic's funnel on its post, which throws out what the machine builds.
    Funnel,
    /// A receiver: the holder, with no model, of three pieces. They are the base, a ring of
    /// petals that shuts into a cage round the rest and spreads open, and the core on top. The
    /// petals and the core turn in opposite directions. While the petals are shut no piece can
    /// be harmed, and when one piece is destroyed the whole receiver blows up.
    Receiver(Receiver),
    /// A piece of a receiver.
    ReceiverPiece(ReceiverPiece),
    /// The holder of a turret's three stacked pieces, with no model. The turret is the game's
    /// Boss Floss.
    TurretHolder(TurretHolder),
    /// A turret's bottom piece.
    TurretBase,
    /// A turret's middle piece.
    TurretMiddle,
    /// A turret's top piece.
    TurretTop(TurretTop),
}

impl Kind {
    /// The object's class, which the hit rules go by.
    #[must_use]
    pub fn class(self) -> ObjectClass {
        match self {
            Self::Part(_) => ObjectClass::TankPart,
            Self::Shot(_) => ObjectClass::Projectile,
            Self::Tank => ObjectClass::Tank,
            Self::Magnet => ObjectClass::Magnet,
            Self::Boulder(_) | Self::Sheep(_) => ObjectClass::BoulderOrSheep,
            Self::TurretHolder(_) => ObjectClass::TurretHolder,
            Self::TurretBase => ObjectClass::TurretBase,
            Self::TurretMiddle => ObjectClass::TurretMiddle,
            Self::TurretTop(_) => ObjectClass::TurretTop,
            Self::BubbleHolder(_) => ObjectClass::BubbleHolder,
            Self::Bubble { .. } => ObjectClass::Bubble,
            Self::Flyer => ObjectClass::Flyer,
            Self::Carrier => ObjectClass::Carrier,
            Self::Transmitter(_) => ObjectClass::Transmitter,
            Self::Drop(_) => ObjectClass::Drop,
            Self::Pickup(_) => ObjectClass::Pickup,
            Self::GateHolder(_) => ObjectClass::GateHolder,
            Self::GateTower => ObjectClass::GateTower,
            Self::GateFence(_) => ObjectClass::GateFence,
            Self::Machine(_) => ObjectClass::Machine,
            Self::Hopper => ObjectClass::Hopper,
            Self::Ring => ObjectClass::Ring,
            Self::Funnel => ObjectClass::Funnel,
            Self::Wall => ObjectClass::Wall,
            Self::Switch(_) => ObjectClass::Switch,
            Self::Crate => ObjectClass::Crate,
            Self::Receiver(_) => ObjectClass::Receiver,
            Self::ReceiverPiece(ReceiverPiece::Base) => ObjectClass::ReceiverBase,
            Self::ReceiverPiece(ReceiverPiece::Petals) => ObjectClass::ReceiverPetals,
            Self::ReceiverPiece(ReceiverPiece::Core) => ObjectClass::ReceiverCore,
        }
    }

    /// Whether this is a sheep, as the liquids and the squashing tell one from a boulder.
    #[must_use]
    pub fn is_sheep(self) -> bool {
        matches!(self, Self::Sheep(_))
    }
}

bitflags::bitflags! {
    /// How an object is found by what moves, and where it looks for what it has hit.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct HitBits: u16 {
        /// The object is filed in the grid and looks there for what it has hit.
        const FILED = 1 << 0;
        /// Without [`Self::FILED`], the object marks the map points under its box and is
        /// found from those marks.
        const BY_POINT = 1 << 1;
        /// The object looks for what it has hit among every live object, skipping the grid,
        /// map-point and sprite searches. Only the crane's flyer has it.
        const SEARCHES_ALL = 1 << 2;
        const _ = !0;
    }
}

/// The colour an instance's leading faces of colour 102 are drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TeamColour {
    /// A palette entry.
    Entry(u8),
    /// The colour of the player with this number, which the original turns into a palette
    /// entry.
    Player(Player),
    /// A colour of the pointer's marker.
    Marker(MarkerColour),
    /// A place, 0 to 15, in the colours a turret's middle piece pulses through: the palette
    /// entries nearest dark red, through white and back.
    Pulse(u8),
}

/// The colour of the pointer's marker: the palette entry nearest to one of these colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum MarkerColour {
    /// The entry nearest (32, 255, 32).
    #[default]
    Green,
    /// The entry nearest (255, 0, 0).
    Red,
    /// One of the twelve colours of a click's flash, 0 to 11: the entries nearest
    /// (32, 255, 32), (128, 255, 128), (192, 255, 192), six of (255, 255, 255),
    /// (192, 255, 192), (128, 255, 128) and (32, 255, 32).
    Flash(u8),
}

impl TeamColour {
    /// What the makers of the crane's magnet and of a radar dish give: entries 102 and 0.
    pub(crate) const MAGNET: Self = Self::Entry(102);
    pub(crate) const RADAR: Self = Self::Entry(0);
}

/// The side an object is on, which the crane's magnet goes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Side {
    /// A player's, by the player's number. The pattern of a new object has player 0's.
    Player(Player),
    /// Nobody's (side 4), which no magnet takes.
    Nobody,
    /// Anyone's (side 5), which every magnet takes.
    Anyone,
}

impl Side {
    const NOBODY: u8 = 4;
    const ANYONE: u8 = 5;

    /// The side's number: the player's, or 4 for nobody's and 5 for anyone's.
    #[must_use]
    pub const fn raw(self) -> u8 {
        match self {
            Self::Player(player) => player.raw(),
            Self::Nobody => Self::NOBODY,
            Self::Anyone => Self::ANYONE,
        }
    }
}

/// The player of nobody's side: the owner of a shot no tank or turret threw, and the player the
/// sheep's test of a cell asks for.
pub(crate) const NOBODY: Player = Player::new(Side::Nobody.raw());

/// The owner of a tank no player owns, 255.
pub(crate) const NO_OWNER: Player = Player::new(255);

bitflags::bitflags! {
    /// The flags of a loose or fitted part.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct PartBits: u8 {
        /// While [`PartMarks::steer_wait`] counts down, a loose falling part does not steer
        /// towards a tank. Set on a part taken off a tank and cleared on one the magnet picks.
        const STEER_WAIT = 1 << 0;
        /// The part has a shield, which takes its hits.
        const SHIELDED = 1 << 1;
        /// A loose part falls without steering towards a tank. The part's maker sets it, and
        /// the magnet sets it after its first pull and clears it when it lets the part go.
        const NO_STEER = 1 << 3;
        /// The part runs out unless it is on a tank with an owner.
        const RUNS_OUT = 1 << 4;
        const _ = !0;
    }
}

/// What a part carries besides its object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct PartMarks {
    /// The part's flags.
    pub bits: PartBits,
    /// The steps before a loose part steers: 12 on a part taken off a tank, 255 (never) on one
    /// from the part-o-matic and 0 on one the magnet picks.
    pub steer_wait: u8,
    /// What a wheel multiplies its tank's speed by: 1.0, or 0.5 on a part that is slowed or
    /// muddy.
    pub factor: Fixed,
    /// What is left of the part's shield.
    pub shield: i16,
    /// The steps before a [`PartBits::RUNS_OUT`] part runs out.
    pub steps_left: u16,
    /// How far a radar dish turns about y each step, set once as the dish is fitted.
    pub dish_speed: i16,
}

impl PartMarks {
    /// What the part's maker leaves.
    pub(crate) const NEW: Self = Self {
        bits: PartBits::NO_STEER,
        steer_wait: 0,
        factor: Fixed::ONE,
        shield: 0,
        steps_left: 0,
        dish_speed: 0,
    };

    /// The steps a part that runs out is made with.
    pub(crate) const RUNS_OUT_IN: u16 = 600;

    /// What the four part makers leave on a part of an era other than that of the player at
    /// the keyboard: a part that runs out in 600 steps.
    pub(crate) const RUNNING_OUT: Self = Self {
        bits: PartBits::NO_STEER.union(PartBits::RUNS_OUT),
        steps_left: Self::RUNS_OUT_IN,
        ..Self::NEW
    };
}

/// An object and the liquid it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Soak {
    /// Whether the object is in a liquid.
    pub in_liquid: bool,
    /// The steps left of throwing off pieces.
    pub pieces: u8,
    /// The liquid the object last went into.
    pub liquid: Option<Liquid>,
}

/// Whether an object's instance casts its shadow or a routine has taken it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) enum Shadow {
    Cast,
    Taken,
}

/// Whether an object's model reached the picture when it was last drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) enum Drawn {
    OffPicture,
    OnPicture,
}

/// The fire on a burning object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Fire {
    /// What each hit takes.
    pub amount: u8,
    /// The hits left.
    pub hits: u8,
    /// The steps between two hits.
    pub between: u8,
    /// The steps before the next hit.
    pub wait: u8,
}

/// The light a hit or a pulse adds to an object's instance, and the two counts that run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Glow {
    /// What is added to the ambient light the object's faces are lit by.
    pub light: u8,
    /// The steps left of the glow a hit starts.
    pub hit: u8,
    /// The steps left of a pulse of colour, or 128 for one that lasts.
    pub pulse: u8,
}

/// Where an object is within its parent and how it is turned: what the step compares with its
/// copy to see whether the object has changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) struct Pose {
    pub(crate) position: Position,
    pub(crate) turn: Turn,
}

impl Pose {
    /// No position and no angles under turn order 2, as the pattern of a new object has
    /// them.
    pub(crate) const NEW: Self = Self {
        position: [Fixed::ZERO; 3],
        turn: Turn {
            order: TurnOrder::Zxy,
            x: 0,
            y: 0,
            z: 0,
        },
    };
}

impl From<Placement> for Pose {
    /// Where a level's record puts an object and how it turns it.
    fn from(placement: Placement) -> Self {
        Self {
            position: placement.position,
            turn: placement.turn.into(),
        }
    }
}

/// One object.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Object {
    pub(crate) kind: Kind,
    pub(crate) type_number: Option<TypeNumber>,
    pub(crate) model: Option<TypeNumber>,
    pub(crate) flags: Flags,
    pub(crate) aloft: bool,
    pub(crate) pose: Pose,
    pub(crate) copy: Pose,
    pub(crate) velocity: Position,
    pub(crate) weight: Fixed,
    pub(crate) own: Matrix,
    pub(crate) world: Matrix,
    pub(crate) bounds: Bounds,
    pub(crate) model_bounds: Bounds,
    pub(crate) reaches: Reaches,
    pub(crate) hit_bits: HitBits,
    pub(crate) parent: Option<ObjectNumber>,
    pub(crate) children: Vec<ObjectNumber>,
    pub(crate) listed: Vec<ObjectNumber>,
    pub(crate) loaded: usize,
    pub(crate) owner: Option<Player>,
    pub(crate) side: Side,
    pub(crate) marks: PartMarks,
    pub(crate) weapon: WeaponState,
    pub(crate) colour: Option<TeamColour>,
    pub(crate) drawing: u16,
    pub(crate) soak: Soak,
    pub(crate) fire: Fire,
    pub(crate) flash: u16,
    pub(crate) strength: i16,
    pub(crate) armour: Armour,
    pub(crate) glow: Glow,
    pub(crate) shade_row: Option<u8>,
    pub(crate) hidden: bool,
    pub(crate) shadow: Shadow,
    pub(crate) animation: Animation,
    pub(crate) picture: Option<Picture>,
    pub(crate) frames: Frames,
    /// When the object was made, from a count that every object and effect takes the next
    /// value of. An object with no model has no instance, and its value orders nothing.
    pub(crate) made: u64,
    /// Whether the model reached the picture when last drawn. A new object starts off it.
    pub(crate) drawn: Drawn,
    pub(crate) retexture: Retexture,
    pub(crate) marker: Marker,
    pub(crate) material: Material,
    pub(crate) gone: bool,
}

impl Object {
    /// An object of `kind` at `pose` that is yet to be placed: no model, no flags and a box of
    /// zeros.
    pub(crate) fn new(kind: Kind, pose: Pose) -> Self {
        Self {
            kind,
            type_number: None,
            model: None,
            flags: Flags::empty(),
            aloft: false,
            pose,
            copy: pose,
            velocity: [Fixed::ZERO; 3],
            weight: Fixed::ZERO,
            own: Matrix::IDENTITY,
            world: Matrix::IDENTITY,
            bounds: Bounds::default(),
            model_bounds: Bounds::default(),
            reaches: Reaches::default(),
            hit_bits: HitBits::FILED,
            parent: None,
            children: Vec::new(),
            listed: Vec::new(),
            loaded: 0,
            owner: None,
            side: Side::Player(Player::new(0)),
            marks: PartMarks::default(),
            weapon: WeaponState::default(),
            colour: None,
            drawing: 0,
            soak: Soak::default(),
            fire: Fire::default(),
            flash: 0,
            strength: 0,
            armour: Armour::default(),
            glow: Glow::default(),
            shade_row: None,
            hidden: false,
            shadow: Shadow::Cast,
            animation: Animation::default(),
            picture: None,
            frames: Frames::Hidden,
            made: 0,
            drawn: Drawn::OffPicture,
            retexture: Retexture::default(),
            marker: Marker::default(),
            material: Material::default(),
            gone: false,
        }
    }

    /// Puts the object in the air, or back on the ground if it [`Flags::STAYS_DOWN`]. A
    /// [`Flags::STAYS_ALOFT`] object stays in the air either way.
    pub(crate) fn lift(&mut self) {
        if !self.flags.contains(Flags::STAYS_DOWN) {
            self.aloft = true;
        } else if !self.flags.contains(Flags::STAYS_ALOFT) {
            self.aloft = false;
        }
    }

    /// The box the tilt is worked out from for an object other than a tank: its box moved to
    /// its x and z, with the lowest y as it stands.
    pub(crate) fn ground_box(&self) -> GroundBox {
        let [x, _, z] = self.pose.position;
        let [x0, y0, z0] = self.bounds.lowest;
        let [x1, _, z1] = self.bounds.highest;
        let moved = |by: Fixed, edge: Fixed| Fixed(by.0.wrapping_add(edge.0));
        GroundBox {
            x0: moved(x, x0),
            x1: moved(x, x1),
            y0,
            z0: moved(z, z0),
            z1: moved(z, z1),
        }
    }

    /// What the object is.
    #[must_use]
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The object's type, or `None` for an object that has no model. A type's number is the
    /// number of the model an object of the type is made with.
    #[must_use]
    pub fn type_number(&self) -> Option<TypeNumber> {
        self.type_number
    }

    /// The number of the model the object is shown as: its type's, or a frame of an animation,
    /// which the original keeps in the object's instance.
    #[must_use]
    pub fn model(&self) -> Option<TypeNumber> {
        self.model
    }

    /// The model the object's instance was made with: its type's, while it has a model. The
    /// instance takes its shadow type from this model once and keeps it while an animation
    /// changes the model shown.
    #[must_use]
    pub fn made_model(&self) -> Option<TypeNumber> {
        self.model.and(self.type_number)
    }

    /// How far the object's mover carries it in a step.
    #[must_use]
    pub fn velocity(&self) -> [Fixed; 3] {
        self.velocity
    }

    /// The player the object belongs to, where its maker sets one. A crane's three objects
    /// take the crane's player, a radar dish the player its number names, and a tank the
    /// player of the radar on it.
    #[must_use]
    pub fn owner(&self) -> Option<Player> {
        self.owner
    }

    /// Whether the mover tumbles the object this step: it was on the picture when last drawn,
    /// it [`Flags::TUMBLES`] and is not [`Flags::TOUCHED`], and it is aloft or does not tilt
    /// to its slope. An object with no reach does not tumble, where the original would divide
    /// by 0.
    pub(crate) fn tumbles(&self) -> bool {
        self.drawn == Drawn::OnPicture
            && self.flags.contains(Flags::TUMBLES)
            && !self.flags.contains(Flags::TOUCHED)
            && (self.aloft || !self.flags.contains(Flags::TILTS))
            && self.reaches.sphere.0 != 0
    }

    /// When the object was made among the level's objects and effects. No two have the same
    /// value.
    #[must_use]
    pub fn made(&self) -> u64 {
        self.made
    }

    /// The side the object is on.
    #[must_use]
    pub fn side(&self) -> Side {
        self.side
    }

    /// Whether the object has been destroyed. Its number is kept.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        self.gone
    }

    /// What the engine keeps of the attached record of a part.
    #[must_use]
    pub fn part_marks(&self) -> PartMarks {
        self.marks
    }

    /// The working state of a weapon part.
    #[must_use]
    pub fn weapon(&self) -> WeaponState {
        self.weapon
    }

    /// The object and the liquid it is in.
    #[must_use]
    pub fn soak(&self) -> Soak {
        self.soak
    }

    /// The fire on the object, which counts down while it is [`Flags::BURNING`].
    #[must_use]
    pub fn fire(&self) -> Fire {
        self.fire
    }

    /// The object's marker: the animation that runs on it and the marker picture it
    /// shows, which only a marker animation sets.
    #[must_use]
    pub fn marker(&self) -> &Marker {
        &self.marker
    }

    /// The steps of flashing the object has left, which count down while it is
    /// [`Flags::FLASHING`].
    #[must_use]
    pub fn flash(&self) -> u16 {
        self.flash
    }

    /// The object's strength, which starts as its type's hit points.
    #[must_use]
    pub fn strength(&self) -> i16 {
        self.strength
    }

    /// What the object has against a hit.
    #[must_use]
    pub fn armour(&self) -> Armour {
        self.armour
    }

    /// The light a hit or a pulse adds to the object, and the counts that run it.
    #[must_use]
    pub fn glow(&self) -> Glow {
        self.glow
    }

    /// The number of the [`ShadeTable`](crate::shade::ShadeTable) the object has been given,
    /// whose first shade row is 32 times it. `None` while it keeps the row it was made with.
    #[must_use]
    pub fn shade_row(&self) -> Option<u8> {
        self.shade_row
    }

    /// Whether the object is hidden, as a pickup is in some liquids and on the blinks before
    /// it runs out.
    #[must_use]
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Whether the object's shadow has been taken away.
    #[must_use]
    pub fn has_no_shadow(&self) -> bool {
        self.shadow == Shadow::Taken
    }

    /// The object's picture animation, while one runs.
    #[must_use]
    pub fn picture(&self) -> Option<Picture> {
        self.picture
    }

    /// The frame the object draws, among the frames of the picture sheets: `None` while its
    /// frames are hidden or no picture animation runs.
    #[must_use]
    pub fn frame(&self) -> Option<u16> {
        self.frames.of(self.picture)
    }

    /// The re-texturing of the object's instance: how many of its model's faces take the
    /// chrome look.
    #[must_use]
    pub fn retexture(&self) -> Retexture {
        self.retexture
    }

    /// The object's material animation.
    #[must_use]
    pub fn material(&self) -> Material {
        self.material
    }

    /// The flags added to every polygon of the object. A bubble has 24,585, the see-through
    /// fill through entry 3 of table B, and 16,393 on the step after its holder was touched.
    /// Some makers and weapons give their shots a value, and every other object has 0.
    #[must_use]
    pub fn added_flags(&self) -> FaceFlags {
        match self.kind {
            Kind::Bubble { touched: false } => FaceFlags::from_bits_retain(drawing::GLOW_LIT),
            Kind::Bubble { touched: true } => FaceFlags::from_bits_retain(drawing::BRIGHT_LIT),
            _ => FaceFlags::from_bits_retain(self.drawing),
        }
    }

    /// The colour the object's leading faces of colour 102 are drawn in, or `None` where no
    /// routine sets one.
    #[must_use]
    pub fn colour(&self) -> Option<TeamColour> {
        self.colour
    }

    /// The object's flags.
    #[must_use]
    pub fn flags(&self) -> Flags {
        self.flags
    }

    /// Whether the object is in the air, where the step leaves its height and tilt alone.
    #[must_use]
    pub fn is_aloft(&self) -> bool {
        self.aloft
    }

    /// The object's position within its parent, or on the map when it has none.
    #[must_use]
    pub fn position(&self) -> Position {
        self.pose.position
    }

    /// How the object is turned within its parent.
    #[must_use]
    pub fn turn(&self) -> Turn {
        self.pose.turn
    }

    /// The matrix from the model's space to the map's, which the drawing code is given.
    #[must_use]
    pub fn matrix(&self) -> &Matrix {
        &self.world
    }

    /// The box around the object. A carrier takes its magnet's.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }

    /// The copy of the box the makers of a tank's parts take before they widen it, which
    /// keeps the model's own: the parts of a tank are stacked by it.
    #[must_use]
    pub fn model_bounds(&self) -> Bounds {
        self.model_bounds
    }

    /// The object's weight: its type's value in the mass table, and for a tank the table's
    /// record 980 and the weight of every part put on it.
    #[must_use]
    pub fn weight(&self) -> Fixed {
        self.weight
    }

    /// Where the object was within its parent as the step began, which the step compares
    /// with to see whether it moved. For an object with no parent that is its map position.
    #[must_use]
    pub fn step_start(&self) -> [i32; 3] {
        self.copy.position.map(|part| part.0)
    }

    /// The reaches the hit tests read.
    #[must_use]
    pub fn reaches(&self) -> Reaches {
        self.reaches
    }

    /// The sphere's reach of the box the object was made with.
    pub(crate) fn made_reach(&self) -> Fixed {
        Reaches::of(&self.model_bounds).sphere
    }

    /// The object this one is placed within.
    #[must_use]
    pub fn parent(&self) -> Option<ObjectNumber> {
        self.parent
    }

    /// The objects placed within this one, as the original links them: the one made a
    /// child last comes first.
    #[must_use]
    pub fn children(&self) -> &[ObjectNumber] {
        &self.children
    }

    /// Makes `child` the first of the children, and lists it after the parts and before
    /// the cargo.
    pub(crate) fn take_child(&mut self, child: ObjectNumber) {
        self.children.insert(0, child);
        self.listed.insert(self.listed.len() - self.loaded, child);
    }

    /// Takes `child` out of the children and out of the parts or the cargo.
    pub(crate) fn lose_child(&mut self, child: ObjectNumber) {
        if self.cargo().contains(&child) {
            self.loaded -= 1;
        }
        self.children.retain(|listed| *listed != child);
        self.listed.retain(|listed| *listed != child);
    }

    /// Counts the child listed last among the parts as the newest of the cargo.
    pub(crate) fn count_as_cargo(&mut self) {
        self.loaded += 1;
    }

    /// Empties the children, the parts and the cargo, and gives the children.
    pub(crate) fn take_children(&mut self) -> Vec<ObjectNumber> {
        self.loaded = 0;
        self.listed.clear();
        std::mem::take(&mut self.children)
    }

    /// A tank's parts, the lowest first. For any other object these are its children, the one
    /// made a child first coming first.
    #[must_use]
    pub fn parts(&self) -> &[ObjectNumber] {
        &self.listed[..self.listed.len() - self.loaded]
    }

    /// What a tank has loaded, the last loaded first.
    #[must_use]
    pub fn cargo(&self) -> &[ObjectNumber] {
        &self.listed[self.listed.len() - self.loaded..]
    }
}
