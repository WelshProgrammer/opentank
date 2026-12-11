//! The trigger section of a level.
//!
//! The game keeps each trigger in a 370-byte record with fixed slots, and its loader checks no
//! count against them. A trigger that would overflow those slots is rejected here.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

use super::{Error, reserved};
use crate::bytes::Reader;
use crate::raw::raw_enum;

/// Declares the types of one sort of trigger statement: a variant for each type the sort has a
/// routine for, and `Other` for every other byte. Each compares, hashes and serialises as its
/// byte, so a type with no variant keeps its value.
macro_rules! statement_types {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $($(#[$variant_meta:meta])* $variant:ident = $value:literal,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy)]
        pub enum $name {
            $($(#[$variant_meta])* $variant,)+
            /// A type with no variant of its own. [`From<u8>`] never puts a named type here.
            Other(u8),
        }

        impl $name {
            /// Every type with a variant of its own, in order of the raw values.
            pub const NAMED: [Self; [$($value),+].len()] = [$(Self::$variant),+];

            /// The type as the level gives it.
            #[must_use]
            pub const fn raw(self) -> u8 {
                match self {
                    $(Self::$variant => $value,)+
                    Self::Other(value) => value,
                }
            }
        }

        impl From<u8> for $name {
            fn from(value: u8) -> Self {
                match value {
                    $($value => Self::$variant,)+
                    other => Self::Other(other),
                }
            }
        }

        impl From<$name> for u8 {
            fn from(kind: $name) -> Self {
                kind.raw()
            }
        }

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                self.raw() == other.raw()
            }
        }

        impl Eq for $name {}

        impl PartialOrd for $name {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }

        impl Ord for $name {
            fn cmp(&self, other: &Self) -> Ordering {
                self.raw().cmp(&other.raw())
            }
        }

        impl Hash for $name {
            fn hash<H: Hasher>(&self, state: &mut H) {
                self.raw().hash(state);
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_u8(self.raw())
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                u8::deserialize(deserializer).map(Self::from)
            }
        }
    };
}

statement_types! {
    /// What a trigger's condition tests, by its type: condition n is type n. Conditions and
    /// actions share one numbering, and a type that is no condition's, such as an action's, is
    /// kept as [`TriggerCondition::Other`].
    pub enum TriggerCondition {
        /// The alias's object has been destroyed and the alias flagged (condition 0).
        ObjectDestroyed = 0,
        /// Flag n is not 0 (condition 1).
        FlagSet = 1,
        /// A tank owned by player p is filed in cell (x, z) of the object grid (condition 2).
        PlayerTankInCell = 2,
        /// The clock is 0 (condition 3).
        ClockAtZero = 3,
        /// Player a has no live flyer (condition 4).
        NoFlyer = 4,
        /// Condition 5, which is always false, as [`TriggerCondition::Condition9`] is. No retail
        /// level uses it.
        Condition5 = 5,
        /// The alias's object is filed in cell (x, z) of the object grid (condition 6).
        ObjectInCell = 6,
        /// Player a's flyer is filed in cell (x, z) of the object grid (condition 7). A flyer is
        /// never filed there, so it is never true in play; no retail level uses it.
        FlyerInCell = 7,
        /// The clock equals t seconds in steps (condition 8).
        ClockEquals = 8,
        /// Condition 9, which behaves as [`TriggerCondition::Condition5`] does.
        Condition9 = 9,
        /// Variable a is above variable b, as signed 32-bit values (condition 33).
        VariableAbove = 33,
        /// Variable a is below variable b (condition 34).
        VariableBelow = 34,
        /// Variable a equals variable b (condition 35).
        VariableEquals = 35,
        /// The first or second button of the input record is held, which the mouse buttons and
        /// the F and G keys set (condition 36).
        ButtonHeld = 36,
        /// The alias's object is live and, read as a gate, no longer shuts its squares
        /// (condition 45). The game does not check the object's kind; every retail use names a
        /// gate's holder.
        GateOpen = 45,
        /// The alias's object is a switch that is on (condition 46).
        SwitchOn = 46,
        /// Never true (condition 47), though it reads the state [`TriggerAction::CloseObject`]
        /// leaves on the object. No retail level uses it.
        ObjectClosed = 47,
        /// Timer n is running (condition 57).
        TimerRunning = 57,
        /// The alias's object overlaps the rectangle of map points from (b, c) to (d, e)
        /// (condition 65).
        ObjectOverRectangle = 65,
        /// A tank of player p filed in cell (x, z) has rank v (condition 70).
        RankEquals = 70,
        /// A tank of player p filed in cell (x, z) has a rank above v (condition 71).
        RankAbove = 71,
        /// A tank of player p filed in cell (x, z) has a rank below v (condition 72).
        RankBelow = 72,
        /// The alias is flagged, or its object is a tank with no owner (condition 78).
        DestroyedOrUnowned = 78,
        /// The alias's object is in the cargo of the live tank that is its parent
        /// (condition 79).
        ObjectLoaded = 79,
        /// The turret's top piece has reached the part-o-matic (condition 83).
        TurretTopArrived = 83,
        /// Timer n equals t seconds in steps (condition 85).
        TimerEquals = 85,
        /// The alias is not flagged and its object is not in the air (condition 88).
        ObjectOnGround = 88,
        /// A tank on player p's list, the player's tanks with a radar fitted, overlaps the
        /// rectangle of map points from (b, c) to (d, e) (condition 89).
        PlayerTankOverRectangle = 89,
        /// The alias's object is within d hundredths of a map point of map point (b, c)
        /// (condition 90).
        ObjectNearPoint = 90,
    }
}

statement_types! {
    /// What a trigger's action does, by its type: action n is type n. A type that is no
    /// action's, such as a condition's, is kept as [`TriggerAction::Other`].
    pub enum TriggerAction {
        /// Destroys the alias's object (action 10).
        DestroyObject = 10,
        /// Variable a gains b (action 11).
        AddToVariable = 11,
        /// Variable a loses b (action 12).
        SubtractFromVariable = 12,
        /// Variable a becomes b (action 13).
        SetVariable = 13,
        /// Flag n becomes 1 (action 14).
        SetFlag = 14,
        /// Flag n becomes 0 (action 15).
        ClearFlag = 15,
        /// Queues text n for the message box (action 16).
        ShowText = 16,
        /// Trigger n runs again (action 17).
        EnableTrigger = 17,
        /// Trigger n is skipped (action 18).
        DisableTrigger = 18,
        /// Trigger n runs next (action 19).
        Jump = 19,
        /// Trigger n runs next, once the place after this one is pushed on the stack of 32
        /// (action 20).
        Call = 20,
        /// The place popped off the stack runs next, or −1 when the stack is empty (action 21).
        Return = 21,
        /// While the clock runs, it loses n steps, stopping at 0 (action 22).
        SubtractFromClock = 22,
        /// While the clock runs, it gains n steps (action 23).
        AddToClock = 23,
        /// The camera goes back to the keyboard player's flyer (action 24).
        CameraToFlyer = 24,
        /// The camera follows the alias's object (action 25).
        CameraFollowObject = 25,
        /// The camera looks at map point (x, z) at the ground's height (action 26).
        CameraToPoint = 26,
        /// With a of 0 the keyboard player's crane takes no move orders, and with any other a it
        /// takes them again (action 27).
        SetCraneControl = 27,
        /// Orders the alias's object to stop, order kind 7 (action 28).
        OrderStop = 28,
        /// Orders the alias's object to stand and fire on what comes in range, order kind 11
        /// (action 29).
        OrderHold = 29,
        /// Orders the alias's object to attack the place (b, c) in world units, order kind 9
        /// (action 30).
        OrderAttackPlace = 30,
        /// Orders the alias's object to go after alias b's object, order kind 8 (action 31).
        OrderAttackObject = 31,
        /// Orders the alias's object to map point (x, z), order kind 6, and clears its route
        /// (action 32).
        OrderMoveToPoint = 32,
        /// The clock becomes t seconds in steps (action 37).
        SetClock = 37,
        /// Player a wins, and the level ends 100 steps later (action 38).
        DeclareWinner = 38,
        /// No more triggers run on this step once the current list of actions ends (action 39).
        StopTriggers = 39,
        /// [`TriggerAction::EnableTrigger`] on every trigger from a to b (action 40).
        EnableTriggerRange = 40,
        /// [`TriggerAction::DisableTrigger`] on every trigger from a to b (action 41).
        DisableTriggerRange = 41,
        /// The clock stops (action 42).
        StopClock = 42,
        /// The clock starts (action 43).
        StartClock = 43,
        /// Asks the alias's gate to open (action 48). The game does not check the object's kind,
        /// and on a crane's magnet the same request asks for a switch; every retail use names a
        /// gate's holder.
        OpenGate = 48,
        /// Asks the alias's gate to close (action 49). Every retail use names a gate's holder.
        CloseGate = 49,
        /// Presses the alias's switch (action 50).
        PressSwitch = 50,
        /// Closes the alias's object, by its kind (action 51): kind 30 shuts its petals and its
        /// pieces cannot be harmed, kind 17 comes loose and can be loaded, and any other kind
        /// is closed in a bubble.
        CloseObject = 51,
        /// Opens the alias's object, by its kind (action 52): kind 30 spreads its petals and its
        /// pieces can be harmed, kind 17 is anchored, kind 34 opens its turret, and any other
        /// kind is let out of its bubble.
        OpenObject = 52,
        /// Timer n becomes t seconds in steps (action 53).
        SetTimer = 53,
        /// Variable b becomes timer a in whole seconds (action 54).
        ReadTimer = 54,
        /// Timer n starts (action 55).
        StartTimer = 55,
        /// Timer n stops (action 56).
        StopTimer = 56,
        /// A tank of type a beams in for player b at square (c, d) (action 58).
        BeamTankIn = 58,
        /// Variable b becomes the length of player a's tank list, the player's tanks with a
        /// radar fitted (action 59).
        CountPlayerTanks = 59,
        /// Destroys the boulders filed in cell (a, b) of the object grid and hits the terrain
        /// sprites on its four map points (action 60).
        ClearCell = 60,
        /// [`TriggerAction::ClearCell`] on every cell from (a, b) to (c, d) (action 61).
        ClearCells = 61,
        /// Variable a becomes 512 less the live objects (action 62).
        CountFreeObjects = 62,
        /// Starts marker animation b on the alias's object, or on the piece that stands for it
        /// (action 63).
        StartMarker = 63,
        /// Ends the marker animation of the alias's object (action 64).
        EndMarker = 64,
        /// Action 66, which does nothing. No retail level uses it.
        Action66 = 66,
        /// Orders the alias's object to go to alias b's object, order kind 6 (action 67).
        OrderMoveToObject = 67,
        /// Action 68, which does nothing, as [`TriggerAction::Action66`] does.
        Action68 = 68,
        /// Action 69, which does nothing, as [`TriggerAction::Action66`] does.
        Action69 = 69,
        /// Empties the message box, its four lines, picture and timer, then queues text n as
        /// [`TriggerAction::ShowText`] does (action 73).
        ClearAndShowText = 73,
        /// Action 74, which does nothing, as [`TriggerAction::Action66`] does.
        Action74 = 74,
        /// Flag a becomes 1 when it is 0 and 0 otherwise (action 75).
        ToggleFlag = 75,
        /// Variables b, c and d become the world x, y and z of the alias's object in map points
        /// (action 76).
        ReadObjectPosition = 76,
        /// Adds b points to the score, with a pop-up at (c, e) when f is not 0 (action 77).
        AddScore = 77,
        /// Orders the tank the alias's object is loaded on to use its item, order kind 12
        /// (action 80).
        OrderUseItem = 80,
        /// Movie a, the end of an era, plays after the level is won (action 81).
        SetEraMovie = 81,
        /// The turret's top piece, once it has no parent, turns more slowly and falls (action
        /// 82).
        DropTurretTop = 82,
        /// Sample e of bank d plays at the listener (action 84).
        PlaySample = 84,
        /// Timer n loses t steps, stopping at 0 (action 86).
        SubtractFromTimer = 86,
        /// Timer n gains t steps (action 87).
        AddToTimer = 87,
    }
}

raw_enum! {
    /// A trigger's mode: how its conditions combine.
    #[derive(serde::Serialize, serde::Deserialize)]
    pub enum Mode(u32) as "trigger mode" {
        /// Every condition must hold (mode 1), as in all but 75 of the retail triggers.
        All = 1,
        /// One true condition is enough (mode 2).
        Any = 2,
    }
}

raw_enum! {
    /// The type of an argument, which the game checks and then drops. Loading stops at any type
    /// outside 1 to 7, and type 2 always fails. Nothing in play reads the type, so the names
    /// follow how the conditions and actions use the value.
    #[derive(serde::Serialize, serde::Deserialize)]
    pub enum ArgumentType(u32) as "trigger argument type" {
        /// A plain number (type 1).
        Number = 1,
        /// A variable's number (type 3).
        Variable = 3,
        /// A flag's number (type 4).
        Flag = 4,
        /// An alias's place in the alias table (type 5).
        Alias = 5,
        /// A trigger's place in the level's list (type 6).
        Trigger = 6,
        /// Type 7, read as types 1 and 3 to 6 are; no level uses it.
        Type7 = 7,
    }
}

/// One argument of a condition or an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Argument {
    /// The argument's type.
    pub kind: ArgumentType,
    /// The value.
    pub value: u32,
}

impl Argument {
    /// The size of an argument's value in bytes.
    pub const VALUE_BYTES: u32 = 4;
}

/// One condition of a trigger.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Condition {
    /// Whether the condition's answer is turned round: its 32-bit flag is not 0.
    pub negated: bool,
    /// The condition's type. The game keeps it as a byte.
    pub kind: TriggerCondition,
    /// The arguments.
    pub arguments: Vec<Argument>,
}

/// One action of a trigger.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Action {
    /// The action's type. The game keeps it as a byte.
    pub kind: TriggerAction,
    /// The arguments.
    pub arguments: Vec<Argument>,
}

/// One trigger: conditions and two lists of actions.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Trigger {
    /// The trigger's id, unique within its level. The game does not keep it.
    pub id: u32,
    /// The mode.
    pub mode: Mode,
    /// The conditions.
    pub conditions: Vec<Condition>,
    /// The first list of actions.
    pub actions: Vec<Action>,
    /// The second list of actions.
    pub second_actions: Vec<Action>,
}

impl Trigger {
    /// Conditions a trigger has room for.
    pub const MAX_CONDITIONS: usize = 3;

    /// Actions each of a trigger's two action lists has room for.
    pub const MAX_ACTIONS: usize = 4;

    /// Arguments a condition or an action has room for.
    pub const MAX_ARGUMENTS: usize = 8;

    /// The id and size fields at the head of a trigger, which its size field leaves half out:
    /// the field holds the trigger's length less 4.
    const SIZE_SHORTFALL: usize = 4;
}

fn count(reader: &mut Reader<'_>, trigger: usize, what: &'static str, limit: usize) -> Result<usize, Error> {
    let count = reader.u32()?;
    match usize::try_from(count) {
        Ok(fits) if fits <= limit => Ok(fits),
        _ => Err(Error::TriggerLimit {
            trigger,
            what,
            count,
            limit,
        }),
    }
}

fn statement_type<T: From<u8>>(reader: &mut Reader<'_>, trigger: usize) -> Result<T, Error> {
    let kind = reader.u32()?;
    u8::try_from(kind)
        .map(T::from)
        .map_err(|_| Error::StatementType { trigger, kind })
}

/// Reads the arguments of a condition or an action, each as the game reads one: the type,
/// the value's size, the extra length, the value and the extra bytes.
fn arguments(reader: &mut Reader<'_>, trigger: usize) -> Result<Vec<Argument>, Error> {
    let count = count(
        reader,
        trigger,
        "arguments in one statement",
        Trigger::MAX_ARGUMENTS,
    )?;
    (0..count)
        .map(|_| {
            let kind = reader.u32()?;
            let kind =
                ArgumentType::try_from(kind).map_err(|source| Error::ArgumentType { trigger, source })?;
            let size = reader.u32()?;
            let extra = reader.size()?;
            let value = reader.u32()?;
            reader.skip(extra)?;
            if size != Argument::VALUE_BYTES {
                return Err(Error::ArgumentSize { trigger, size });
            }
            Ok(Argument { kind, value })
        })
        .collect()
}

/// Reads an action list as the game does: the count, then each action's type and arguments.
fn actions(reader: &mut Reader<'_>, trigger: usize, what: &'static str) -> Result<Vec<Action>, Error> {
    let count = count(reader, trigger, what, Trigger::MAX_ACTIONS)?;
    (0..count)
        .map(|_| {
            Ok(Action {
                kind: statement_type(reader, trigger)?,
                arguments: arguments(reader, trigger)?,
            })
        })
        .collect()
}

/// Reads one trigger as the game does: the id, the size, a zero word, the condition count,
/// the mode, the conditions, and the two action lists.
fn read_trigger(reader: &mut Reader<'_>, trigger: usize) -> Result<Trigger, Error> {
    let start = reader.position();
    let id = reader.u32()?;
    let stated = reader.u32()?;
    reserved("the third field of a trigger", reader.u32()?)?;
    let condition_count = count(reader, trigger, "conditions", Trigger::MAX_CONDITIONS)?;
    let mode = reader.u32()?;
    let mode = Mode::try_from(mode).map_err(|source| Error::TriggerMode { trigger, source })?;
    let conditions = (0..condition_count)
        .map(|_| {
            Ok(Condition {
                negated: reader.u32()? != 0,
                kind: statement_type(reader, trigger)?,
                arguments: arguments(reader, trigger)?,
            })
        })
        .collect::<Result<_, Error>>()?;
    let actions_list = actions(reader, trigger, "actions")?;
    let second_actions = actions(reader, trigger, "second actions")?;
    let actual = reader.position() - start - Trigger::SIZE_SHORTFALL;
    if usize::try_from(stated) != Ok(actual) {
        return Err(Error::TriggerSize {
            trigger,
            stated,
            actual,
        });
    }
    Ok(Trigger {
        id,
        mode,
        conditions,
        actions: actions_list,
        second_actions,
    })
}

/// Reads the section: the trigger count, the section's length in bytes, and the triggers. The
/// game ignores the length; here it must match what the triggers take.
pub(super) fn read(reader: &mut Reader<'_>) -> Result<Vec<Trigger>, Error> {
    let start = reader.position();
    let trigger_count = reader.u32()?;
    let stated = reader.u32()?;
    let mut triggers = Vec::new();
    for trigger in (0..trigger_count).map_while(|index| usize::try_from(index).ok()) {
        triggers.push(read_trigger(reader, trigger)?);
    }
    let actual = reader.position() - start;
    if usize::try_from(stated) != Ok(actual) {
        return Err(Error::TriggerSectionLength { stated, actual });
    }
    Ok(triggers)
}
