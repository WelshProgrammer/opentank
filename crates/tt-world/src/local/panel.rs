//! What the world tells the panel: the calls of the original's world code into the panel's
//! routines, in the order they were made, for whatever draws the panel.

use serde::{Deserialize, Serialize};
use tt_formats::objects::TypeNumber;

use crate::object::TeamColour;

/// A call from the world into the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelCall {
    /// The picture window's refresh.
    Refresh,
    /// The picture window's refresh for an object the pointer picked.
    Picked,
    /// The pointer's object was hit.
    Hit,
    /// The pointer's object, a tank or a part on one, was hit or lost a part.
    Lost,
    /// A piece of the receiver that holds the pointer's object was hit.
    PieceHit,
    /// The strength of the hopper of the keyboard player's part-o-matic, 0 with none.
    Hopper(i16),
    /// The strength of what the keyboard player's carrier holds, or `None` once it lets go.
    Carrier(Option<i16>),
    /// The stock of the keyboard player's part-o-matic.
    Stock(u16),
    /// The progress of a part-o-matic's build.
    Slider(u16),
}

/// A group with a button on the panel, 0 to 5. A quicksave with one past the last does not
/// decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Group(u8);

impl Group {
    /// The groups with a button.
    pub const COUNT: u8 = 6;

    /// Group `group`, when it has a button.
    #[must_use]
    pub fn new(group: u8) -> Option<Self> {
        (group < Self::COUNT).then_some(Self(group))
    }

    /// The group's number.
    #[must_use]
    pub fn raw(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Group {
    type Error = String;

    fn try_from(group: u8) -> Result<Self, String> {
        Self::new(group).ok_or_else(|| format!("the panel has no group {group}"))
    }
}

impl From<Group> for u8 {
    fn from(group: Group) -> Self {
        group.0
    }
}

/// What the panel is set to show and the radar map's clock, which gate the world's half of
/// the panel's step and which a quicksave keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PanelState {
    /// Whether the panel is shown (T).
    pub shown: bool,
    /// The group shown, whose button is down.
    pub group: Group,
    /// Whether the lower part shows the part-o-matic's stock in place of the picture
    /// window with the pointer's object and its strength bars (Tab).
    pub machine: bool,
    /// The radar map's clock.
    pub radar: RadarClock,
}

/// The radar map's clock: a toggle each frame flips while the panel is shown, and whether a
/// redraw is due, which the toggle makes on every second frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RadarClock {
    /// The toggle.
    pub toggle: bool,
    /// Whether a redraw is due.
    pub due: bool,
}

/// The toggle set with no redraw due, so the first frame with the panel shown redraws.
impl Default for RadarClock {
    fn default() -> Self {
        Self {
            toggle: true,
            due: false,
        }
    }
}

/// The panel as the level's set-up leaves it before it looks for a part-o-matic: shown,
/// group 0, the picture window in the lower part, and the radar map's clock as it starts.
impl Default for PanelState {
    fn default() -> Self {
        Self {
            shown: true,
            group: Group::default(),
            machine: false,
            radar: RadarClock::default(),
        }
    }
}

/// What the world says of the pointer's object to a refresh of the picture window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Pointing {
    /// Whether there is a pointer's object.
    pub object: bool,
    /// Whether it is among the chosen tanks.
    pub chosen: bool,
    /// What the bar colours read of it when it is a tank.
    pub tank: Option<BarTank>,
}

/// What the panel's strength bars show of the pointer's object.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Bars {
    /// One bar, for a part, a boulder, a sheep, a receiver or a turret.
    One(Length),
    /// A bar for each part of a tank, in the order of its list.
    Parts(Vec<PartBar>),
}

/// How long the single bar is for a bar of `w` pixels, from a strength v: each division
/// signed and toward 0, and nothing for a v of 0 or less.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Length {
    /// w × v / 1,024: a part, a boulder or a sheep.
    OutOf1024(i16),
    /// w × v / 2,048: a receiver, by the strength of its first child.
    OutOf2048(i16),
    /// w × v × 0.1, cut toward 0: a turret, by the strength of its top piece.
    Tenth(i16),
    /// No length: an object of the boulders' and sheep's class that is neither, such as the
    /// crystal.
    Nothing,
}

/// A part's bar: its strength and whether the bar is half length, which it is in a standard
/// game for a part whose era differs from the keyboard player's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PartBar {
    /// The part's strength.
    pub strength: i16,
    /// Whether the bar is half length.
    pub halved: bool,
}

/// What the panel's bars read of a tank that is the pointer's object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarTank {
    /// A tank nobody owns.
    Nobodys,
    /// An owned tank and k, the slot of its chain counted from the keyboard player's first,
    /// kept to a byte.
    Owned(u8),
}

/// The models the picture window shows for the pointer's object.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ModelBoxes {
    /// Whether the boxes are a receiver's tall ones, 50 columns by 100 rows, in place of the
    /// window's width square.
    pub tall: bool,
    /// The models, in the order drawn, each over those before it.
    pub models: Vec<WindowModel>,
}

/// One model in a box of the picture window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowModel {
    /// The box's top row, counted from the window's top.
    pub top: i16,
    /// The model's type.
    pub model: TypeNumber,
    /// The colour given to the model's leading faces of colour 102 before it is drawn, which
    /// stays with the window's stand-in instance for the models after it.
    pub colour: Option<TeamColour>,
}
