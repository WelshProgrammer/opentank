//! Where a quicksave holds each value of the original's level that play writes and a later
//! step reads, its play values, by the structure each belongs to.

use serde::de::value::Error as DeError;
use serde::de::{DeserializeOwned, Error as _, Visitor};
use serde::{Deserializer, forward_to_deserialize_any};
use tt_world::local::panel::PanelState;
use tt_world::{Saved, Sim};

use super::super::Play;

/// Why a play value has no place of its own in a quicksave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reason {
    /// Written in play and never read.
    Unread,
    /// The input record, which each step fills afresh, as no game controller byte keeps it.
    Input,
    /// The step's key code, taken and handed on within one pass; a save is made between two.
    Code,
    /// Whether the window holds the mouse, which follows the cursor mode the save holds.
    Mouse,
    /// The game controller byte, which stays 0 as nothing sets it.
    Controller,
    /// The held word, which stays 0 as V is not read.
    Held,
    /// The loop's end and the play-again flag, set as the level ends; a save is made while it
    /// runs.
    LoopEnd,
    /// The registry switch's count, which nothing here keeps, as the switch does nothing.
    Registry,
    /// The jingle's guard, the sound's own: a load stops every sound, and the first pass that
    /// finds no stream playing clears it.
    JingleGuard,
    /// The era for the jingles, which the level's set-up gives the sound again.
    JingleEra,
}

/// Where a quicksave holds a play value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Home {
    /// In this field of the world's [`Saved`], or of the [`Sim`] it holds.
    Saved(&'static str),
    /// In this field of the loop's values.
    Play(&'static str),
    /// In this field of the panel's state.
    Panel(&'static str),
    /// Nowhere, for this reason.
    None(Reason),
}

/// Each play value of the original's level, by the structure it belongs to and what it is,
/// with where a quicksave holds it.
const ROWS: [(&str, &str, Home); 138] = [
    (
        "Objects",
        "the array of objects, 512 of 493 bytes",
        Home::Saved("objects"),
    ),
    ("Objects", "the table of object addresses", Home::Saved("live")),
    (
        "Objects",
        "the links of the objects' free list and live list",
        Home::Saved("free_numbers"),
    ),
    (
        "Objects",
        "the head of the objects' free list, the next number handed out",
        Home::Saved("free_numbers"),
    ),
    (
        "Objects",
        "the head of the list of live objects, the newest",
        Home::Saved("live"),
    ),
    ("Objects", "the count of live objects", Home::Saved("live")),
    (
        "Objects",
        "the number last moved to the end of the free list",
        Home::None(Reason::Unread),
    ),
    (
        "Objects",
        "the table of objects freed on the last step",
        Home::Saved("freed"),
    ),
    ("Objects", "the grid's cells", Home::Saved("grid")),
    (
        "Objects",
        "the keyboard player's chains of tanks by slot",
        Home::Saved("groups"),
    ),
    (
        "Objects",
        "the angle of the pulses of colour",
        Home::Saved("pulse_angle"),
    ),
    (
        "Objects",
        "the value the future flyer rocks by",
        Home::Saved("rock"),
    ),
    ("Objects", "the cranes' table of targets", Home::Saved("cranes")),
    ("Attached records", "kind 0", Home::Saved("counted")),
    ("Attached records", "kind 1", Home::Saved("objects")),
    ("Attached records", "kind 2", Home::Saved("driving")),
    ("Attached records", "kind 3", Home::Saved("cranes")),
    ("Attached records", "kind 9", Home::Saved("counted")),
    ("Attached records", "kind 10", Home::Saved("objects")),
    ("Attached records", "kind 11", Home::Saved("objects")),
    ("Attached records", "kind 13", Home::Saved("objects")),
    ("Attached records", "kind 17", Home::Saved("objects")),
    ("Attached records", "kind 19", Home::Saved("objects")),
    ("Attached records", "kind 20", Home::Saved("objects")),
    ("Attached records", "kind 22", Home::Saved("objects")),
    ("Attached records", "kind 23", Home::Saved("objects")),
    ("Attached records", "kind 25", Home::Saved("objects")),
    ("Attached records", "kind 26", Home::Saved("objects")),
    ("Attached records", "kind 28", Home::Saved("objects")),
    ("Attached records", "kind 30", Home::Saved("objects")),
    ("Attached records", "kind 34", Home::Saved("objects")),
    ("Attached records", "kind 37", Home::Saved("objects")),
    (
        "Attached records",
        "the step of array 18's pulse of colour",
        Home::Saved("turret_pulse"),
    ),
    (
        "Instances and effects",
        "the instances, 1,424 of 50 bytes",
        Home::Saved("objects"),
    ),
    (
        "Instances and effects",
        "the instances' drawing parameter records, 1,424 of 25 bytes",
        Home::Saved("objects"),
    ),
    (
        "Instances and effects",
        "the head of the instances in use, the newest",
        Home::Saved("instances_made"),
    ),
    (
        "Instances and effects",
        "the head of the free instances",
        Home::Saved("objects"),
    ),
    (
        "Instances and effects",
        "the links of both lists of instances",
        Home::Saved("instances_made"),
    ),
    (
        "Instances and effects",
        "the count of instances in use",
        Home::Saved("instances_made"),
    ),
    (
        "Instances and effects",
        "the head of the parameter records in use",
        Home::Saved("objects"),
    ),
    (
        "Instances and effects",
        "the head of the free parameter records",
        Home::Saved("objects"),
    ),
    (
        "Instances and effects",
        "the links of both lists of parameter records",
        Home::Saved("objects"),
    ),
    (
        "Instances and effects",
        "the count of parameter records in use",
        Home::None(Reason::Unread),
    ),
    (
        "Instances and effects",
        "the byte of each parameter record that is 1 while it is in use",
        Home::None(Reason::Unread),
    ),
    (
        "Instances and effects",
        "the class byte of each instance",
        Home::None(Reason::Unread),
    ),
    (
        "Instances and effects",
        "the effect records, 912 of 147 bytes",
        Home::Saved("effects"),
    ),
    (
        "Instances and effects",
        "the table of the effect records' addresses",
        Home::Saved("effects"),
    ),
    (
        "Instances and effects",
        "the links of the effects' free list and list in use",
        Home::Saved("effects"),
    ),
    (
        "Instances and effects",
        "the head of the free effects",
        Home::Saved("effects"),
    ),
    (
        "Instances and effects",
        "the head of the effects in use, the newest",
        Home::Saved("effects"),
    ),
    (
        "Instances and effects",
        "the count of effect records in use",
        Home::None(Reason::Unread),
    ),
    (
        "Instances and effects",
        "the spin every marker shares",
        Home::Saved("pointer"),
    ),
    ("Orders", "the orders given on this step", Home::Saved("orders")),
    ("Orders", "the new list's count", Home::Saved("orders")),
    (
        "Orders",
        "the new list's write cursor, always equal to its count",
        Home::Saved("orders"),
    ),
    ("Orders", "the orders of the step before", Home::Saved("orders")),
    ("Orders", "the carried list's count", Home::Saved("orders")),
    ("Orders", "the carried list's read cursor", Home::Saved("orders")),
    (
        "Orders",
        "the count of swaps of the two lists",
        Home::None(Reason::Unread),
    ),
    (
        "Routes and squares",
        "the route records, 96 of 163 bytes",
        Home::Saved("driving"),
    ),
    ("Routes and squares", "the way points", Home::Saved("driving")),
    (
        "Routes and squares",
        "the table of the route records' addresses",
        Home::Saved("driving"),
    ),
    (
        "Routes and squares",
        "the count of route records in use",
        Home::Saved("driving"),
    ),
    (
        "Routes and squares",
        "the place the next search for a free route record starts",
        Home::Saved("driving"),
    ),
    (
        "Routes and squares",
        "the route record the search loop starts from on the next step",
        Home::Saved("driving"),
    ),
    (
        "Routes and squares",
        "the squares tanks hold",
        Home::Saved("driving"),
    ),
    ("The map", "byte 4, bit 7", Home::Saved("grid")),
    ("The map", "byte 5, bits 6 and 7", Home::Saved("map")),
    (
        "The map",
        "the terrain sprite at each map point, 128 × 128",
        Home::Saved("sprites"),
    ),
    (
        "The map",
        "the terrain sprite records, 512 of 25 bytes",
        Home::Saved("sprites"),
    ),
    (
        "The map",
        "the count of terrain sprites in use",
        Home::Saved("sprites"),
    ),
    ("Liquids", "pools, byte 67", Home::Saved("liquids")),
    ("Triggers", "the trigger records", Home::Saved("script")),
    ("Triggers", "the triggers' flags", Home::Saved("script")),
    (
        "Triggers",
        "the count of aliases whose object still stands",
        Home::Saved("script"),
    ),
    ("Triggers", "the trigger clock", Home::Saved("script")),
    ("Triggers", "the timers' running bytes", Home::Saved("script")),
    ("Triggers", "the timers' steps left", Home::Saved("script")),
    (
        "Triggers",
        "the count of the stack of triggers to come back to",
        Home::Saved("script"),
    ),
    ("Triggers", "the triggers' variables", Home::Saved("script")),
    (
        "Triggers",
        "the stack of triggers to come back to",
        Home::Saved("script"),
    ),
    ("Triggers", "the alias table", Home::Saved("script")),
    (
        "Players",
        "each player's record, words at 16 and from 18",
        Home::Saved("tank_lists"),
    ),
    (
        "Players",
        "each player's record, word at 210",
        Home::Saved("cranes"),
    ),
    (
        "Players",
        "each player's record, word at 212",
        Home::Saved("cranes"),
    ),
    (
        "Players",
        "each player's record, word at 216",
        Home::Saved("objects"),
    ),
    (
        "Players",
        "the winner byte, 4 while nobody has won",
        Home::Saved("script"),
    ),
    (
        "Players",
        "the byte set once the level's end test has passed",
        Home::Saved("script"),
    ),
    (
        "Players",
        "the steps left of the level's ending",
        Home::Saved("script"),
    ),
    (
        "Score, clock and messages",
        "the points scored so far",
        Home::Saved("score"),
    ),
    (
        "Score, clock and messages",
        "the things every part-o-matic has built since the game started",
        Home::Play("parts_built"),
    ),
    (
        "Random numbers",
        "the random source's state",
        Home::Saved("random"),
    ),
    (
        "Camera and view",
        "what a trigger last asked of the camera",
        Home::Saved("script"),
    ),
    (
        "Camera and view",
        "the way the next shake moves the view",
        Home::Play("sway"),
    ),
    ("Camera and view", "the x the view heads for", Home::Play("view")),
    (
        "Camera and view",
        "the list of shakes of the ground",
        Home::Saved("shakes"),
    ),
    ("Camera and view", "the count of shakes", Home::Saved("shakes")),
    ("Camera and view", "the panel flag", Home::Panel("shown")),
    (
        "Camera and view",
        "the view's words 8, 20, 34 and 42",
        Home::Panel("shown"),
    ),
    (
        "Camera and view",
        "the view of the panel's lower part",
        Home::Panel("machine"),
    ),
    (
        "Camera and view",
        "the radar map's toggle and whether its redraw is due",
        Home::Panel("radar"),
    ),
    (
        "Selection and groups",
        "the count of chosen tanks",
        Home::Saved("selection"),
    ),
    (
        "Selection and groups",
        "the group the panel shows",
        Home::Panel("group"),
    ),
    (
        "Selection and groups",
        "the chosen tanks",
        Home::Saved("selection"),
    ),
    (
        "Selection and groups",
        "the keyboard player's chains of tanks by slot",
        Home::Saved("groups"),
    ),
    (
        "Pointer and crane control",
        "the steering's speed",
        Home::Play("steering"),
    ),
    (
        "Pointer and crane control",
        "the steering's pair",
        Home::Play("steering"),
    ),
    (
        "Pointer and crane control",
        "the steering's heading",
        Home::Play("steering"),
    ),
    (
        "Pointer and crane control",
        "the direction code the steering reads",
        Home::Play("added"),
    ),
    (
        "Pointer and crane control",
        "the held word",
        Home::None(Reason::Held),
    ),
    (
        "Pointer and crane control",
        "the magnet's buttons byte of the step before",
        Home::Play("button"),
    ),
    (
        "Pointer and crane control",
        "the marked object",
        Home::Saved("pointer"),
    ),
    (
        "Pointer and crane control",
        "the marker's animation wanted",
        Home::Saved("pointer"),
    ),
    (
        "Pointer and crane control",
        "the marker's animation last started",
        Home::Saved("pointer"),
    ),
    (
        "Pointer and crane control",
        "the marker's colour",
        Home::Saved("pointer"),
    ),
    (
        "Pointer and crane control",
        "the flag of a click's flash",
        Home::Saved("pointer"),
    ),
    (
        "Pointer and crane control",
        "whether the marker shows",
        Home::Saved("pointer"),
    ),
    (
        "Pointer and crane control",
        "the range ring's ambient level",
        Home::Saved("pointer"),
    ),
    (
        "Pointer and crane control",
        "the tank the range ring is laid about",
        Home::Saved("pointer"),
    ),
    (
        "Pointer and crane control",
        "the range ring's angle a",
        Home::Saved("pointer"),
    ),
    (
        "Input and the pass",
        "the input record",
        Home::None(Reason::Input),
    ),
    (
        "Input and the pass",
        "the buttons byte kept from the step before",
        Home::Play("edges"),
    ),
    (
        "Input and the pass",
        "the step's key code",
        Home::None(Reason::Code),
    ),
    (
        "Input and the pass",
        "the mouse's mode",
        Home::Play("cursor_mode"),
    ),
    (
        "Input and the pass",
        "whether the window holds the mouse",
        Home::None(Reason::Mouse),
    ),
    (
        "Input and the pass",
        "the game controller byte",
        Home::None(Reason::Controller),
    ),
    ("Input and the pass", "the pause byte", Home::Play("pause")),
    (
        "Input and the pass",
        "the count of nested pauses",
        Home::Play("pause"),
    ),
    ("Input and the pass", "the quit byte", Home::Play("prompts")),
    (
        "Input and the pass",
        "the answer to \"Play Again? Y/N\"",
        Home::Play("prompts"),
    ),
    (
        "Input and the pass",
        "the byte that ends the level",
        Home::Play("prompts"),
    ),
    (
        "Input and the pass",
        "the loop's end",
        Home::None(Reason::LoopEnd),
    ),
    (
        "Input and the pass",
        "the table of 8 cheat records",
        Home::Saved("cheats"),
    ),
    (
        "Input and the pass",
        "row 1 of the armour table",
        Home::Saved("cheats"),
    ),
    (
        "Input and the pass",
        "the registry switch's count",
        Home::None(Reason::Registry),
    ),
    ("Sound", "the jingle's guard", Home::None(Reason::JingleGuard)),
    ("Sound", "the era for the jingles", Home::None(Reason::JingleEra)),
    (
        "Other memory the sweep found",
        "the object under the pointer on the last step with no tank chosen",
        Home::Saved("pointer"),
    ),
];

/// The names of the fields of struct `T`, as its derive gives them to a reader.
fn fields<T: DeserializeOwned>() -> &'static [&'static str] {
    struct Names(&'static [&'static str]);

    impl<'de> Deserializer<'de> for &mut Names {
        type Error = DeError;

        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, DeError> {
            Err(DeError::custom("not a struct"))
        }

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _: &'static str,
            fields: &'static [&'static str],
            _: V,
        ) -> Result<V::Value, DeError> {
            self.0 = fields;
            Err(DeError::custom("only the names are read"))
        }

        forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes
            byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct map enum
            identifier ignored_any
        }
    }

    let mut names = Names(&[]);
    let _ = T::deserialize(&mut names);
    names.0
}

/// The names of the fields of the world's [`Saved`], with those of its [`Sim`] in place of
/// the field that holds it.
fn saved_fields() -> Vec<&'static str> {
    let saved = fields::<Saved>().iter().flat_map(|field| match *field {
        "sim" => fields::<Sim>(),
        _ => std::slice::from_ref(field),
    });
    saved.copied().collect()
}

#[test]
fn every_play_value_has_a_place_in_the_save_or_a_reason_to_have_none() {
    let saved = saved_fields();
    let play = fields::<Play>();
    let panel = fields::<PanelState>();
    for (structure, value, home) in ROWS {
        match home {
            Home::Saved(field) => assert!(saved.contains(&field), "{structure}, {value}: {field}"),
            Home::Play(field) => assert!(play.contains(&field), "{structure}, {value}: {field}"),
            Home::Panel(field) => assert!(panel.contains(&field), "{structure}, {value}: {field}"),
            Home::None(_) => {}
        }
    }
    let mut seen: Vec<_> = ROWS
        .iter()
        .map(|(structure, value, _)| (structure, value))
        .collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), ROWS.len(), "no value is listed twice");
}

#[test]
fn every_field_of_the_save_holds_a_play_value() {
    let named = |home: Home| ROWS.iter().any(|(_, _, row)| *row == home);
    let extra = ["lists", "last_numbers", "builds", "in_play", "setting"];
    for field in &saved_fields() {
        assert!(
            named(Home::Saved(field)) || extra.contains(field),
            "{field} holds no play value"
        );
    }
    for field in fields::<Play>() {
        assert!(
            named(Home::Play(field)) || extra.contains(field),
            "{field} holds no play value"
        );
    }
    for field in fields::<PanelState>() {
        assert!(named(Home::Panel(field)), "{field} holds no play value");
    }
}
