//! The engine's own settings file, `opentank.toml`, at the top of the game's folder.
//!
//! - `[sound]`: `effects` and `music`, `true` or `false`, and `effects_volume` and
//!   `music_volume`, 0 to 100.
//! - `[game]`: `speed`, `"slow"`, `"normal"` or `"fast"`.
//! - `[display]`: `draw_order`, `"depth"` or `"original"`; `scale`, 1 up; `full_screen`,
//!   `true` or `false`; `scaling`, `"integer"` or `"smooth"`; `ui_scale`, `"auto"` or 1 up;
//!   `zoom_limit`, 1 to 3 in steps of 0.25.
//!
//! A missing key keeps the shipped value. Those are normal speed, depth order, windowed at twice
//! the picture's size and scaled by whole factors, an automatic UI scale and a zoom limit
//! of 2.

#[cfg(test)]
mod tests;

use std::fmt;

use toml_edit::{DocumentMut, Item, Table, Value};
use tt_platform::{Display, Scaling};
use tt_render::Order;
use tt_sound::Settings;

use super::clock::Speed;
use super::options::Options;
use super::ui_scale::UiScale;
use super::zoom::ZoomLimit;
use crate::data::Data;

/// The table the sound settings are in.
const SOUND: &str = "sound";

/// The table the game's speed is in, its key, and the comment a new key is given.
const GAME: &str = "game";
const SPEED: &str = "speed";
const SPEED_COMMENT: &str = "# slow, normal or fast\n";

/// The table the draw order is in, its key, and the comment a new key is given.
const DISPLAY: &str = "display";
const DRAW_ORDER: &str = "draw_order";
const DRAW_ORDER_COMMENT: &str = "# depth or original\n";

/// The keys of the window's size, its full screen and its scaling, and the comments a new key
/// is given.
const SCALE: &str = "scale";
const SCALE_COMMENT: &str = "# 1 or more: the window opens at this many times 640 by 480\n";
const FULL_SCREEN: &str = "full_screen";
const FULL_SCREEN_COMMENT: &str = "# true or false; Alt+Enter switches it\n";
const SCALING: &str = "scaling";
const SCALING_COMMENT: &str = "# integer or smooth\n";
const UI_SCALE: &str = "ui_scale";
const UI_SCALE_COMMENT: &str =
    "# auto or 1 or more: a level's picture is the window's size over this, at least 640 by 480\n";
const ZOOM_LIMIT: &str = "zoom_limit";
const ZOOM_LIMIT_COMMENT: &str = "# 1 to 3 in steps of 0.25: how far the mouse wheel zooms a level out\n";

/// The keys of the table.
const EFFECTS: &str = "effects";
const EFFECTS_VOLUME: &str = "effects_volume";
const MUSIC: &str = "music";
const MUSIC_VOLUME: &str = "music_volume";

/// The highest volume the file may hold, the sound options' own highest.
const LOUDEST: u8 = 100;

/// The settings of `opentank.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    /// The `[sound]` table.
    pub sound: Settings,
    /// `speed` of the `[game]` table, and `draw_order`, `scale`, `full_screen`, `scaling`,
    /// `ui_scale` and `zoom_limit` of the `[display]` table.
    pub options: Options,
}

/// What makes a settings file unusable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Malformed {
    /// The text is not TOML, for the reason given.
    Syntax(String),
    /// The table named is something other than a table.
    NotATable(&'static str),
    /// The key of the table holds a value of the wrong type, a volume above 100, a scale or
    /// a UI scale of 0, a zoom limit outside 1 to 3 or between quarters, or a speed, a draw
    /// order or a scaling with no name.
    Value(&'static str, &'static str),
}

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(reason) => write!(f, "{reason}"),
            Self::NotATable(table) => write!(f, "`{table}` is not a table"),
            Self::Value(table, key) => write!(f, "`{table}.{key}` does not hold a setting"),
        }
    }
}

/// The settings `text`, an `opentank.toml`, holds.
///
/// # Errors
///
/// [`Malformed`] when the text is not TOML or a setting it holds is not one.
pub fn parse(text: &str) -> Result<Config, Malformed> {
    let document = document(text)?;
    Ok(Config {
        sound: sound_settings(&document)?,
        options: Options {
            speed: named(&document, (GAME, SPEED), Speed::named)?.unwrap_or_default(),
            order: named(&document, (DISPLAY, DRAW_ORDER), Order::named)?.unwrap_or_default(),
            display: display(&document)?,
            ui_scale: ui_scale(&document)?,
            zoom_limit: zoom_limit(&document)?,
        },
    })
}

fn zoom_limit(document: &DocumentMut) -> Result<ZoomLimit, Malformed> {
    table(document, DISPLAY)?
        .and_then(|table| table.get(ZOOM_LIMIT))
        .map_or(Ok(ZoomLimit::default()), |item| {
            ZoomLimit::of_setting(item).ok_or(Malformed::Value(DISPLAY, ZOOM_LIMIT))
        })
}

fn ui_scale(document: &DocumentMut) -> Result<UiScale, Malformed> {
    table(document, DISPLAY)?
        .and_then(|table| table.get(UI_SCALE))
        .map_or(Ok(UiScale::default()), |item| {
            UiScale::of_setting(item).ok_or(Malformed::Value(DISPLAY, UI_SCALE))
        })
}

fn display(document: &DocumentMut) -> Result<Display, Malformed> {
    let mut display = Display::default();
    if let Some(scaling) = named(document, (DISPLAY, SCALING), Scaling::named)? {
        display.scaling = scaling;
    }
    let Some(table) = table(document, DISPLAY)? else {
        return Ok(display);
    };
    if let Some(on) = switch(table, (DISPLAY, FULL_SCREEN))? {
        display.full_screen = on;
    }
    if let Some(item) = table.get(SCALE) {
        display.scale = item
            .as_integer()
            .and_then(|value| u32::try_from(value).ok())
            .filter(|value| *value >= 1)
            .ok_or(Malformed::Value(DISPLAY, SCALE))?;
    }
    Ok(display)
}

/// The setting `key` of `table` names with `named`, or `None` when the key is missing.
fn named<T>(
    document: &DocumentMut,
    (table_name, key): (&'static str, &'static str),
    named: impl Fn(&str) -> Option<T>,
) -> Result<Option<T>, Malformed> {
    table(document, table_name)?
        .and_then(|table| table.get(key))
        .map(|item| {
            item.as_str()
                .and_then(&named)
                .ok_or(Malformed::Value(table_name, key))
        })
        .transpose()
}

fn sound_settings(document: &DocumentMut) -> Result<Settings, Malformed> {
    let mut settings = Settings::default();
    let Some(table) = table(document, SOUND)? else {
        return Ok(settings);
    };
    if let Some(on) = switch(table, (SOUND, EFFECTS))? {
        settings.effects = on;
    }
    if let Some(volume) = volume(table, EFFECTS_VOLUME)? {
        settings.effects_volume = volume;
    }
    if let Some(on) = switch(table, (SOUND, MUSIC))? {
        settings.music = on;
    }
    if let Some(volume) = volume(table, MUSIC_VOLUME)? {
        settings.music_volume = volume;
    }
    Ok(settings)
}

/// `text`, an `opentank.toml`, with the settings `kept` in it, or a new file of `[sound]`,
/// `[game]` and `[display]` when `text` is `None`. A key that is there takes its new value
/// and keeps its comments, and the rest of the file stays as it was. A sound key or a table
/// that is missing is added, and a missing speed, draw order, scale, full screen, scaling,
/// UI scale or zoom limit is added with a comment naming the choices.
///
/// # Errors
///
/// [`Malformed`] when the text is not TOML or a setting it holds is not one, as [`parse`]
/// finds.
pub fn write_into(kept: Config, text: Option<&str>) -> Result<String, Malformed> {
    let (settings, kept) = (kept.sound, kept.options);
    let mut document = match text {
        Some(text) => {
            parse(text)?;
            document(text)?
        }
        None => DocumentMut::new(),
    };
    let table = table_mut(&mut document, SOUND)?;
    set(table, EFFECTS, settings.effects);
    set(table, EFFECTS_VOLUME, i64::from(settings.effects_volume));
    set(table, MUSIC, settings.music);
    set(table, MUSIC_VOLUME, i64::from(settings.music_volume));
    put(
        table_mut(&mut document, GAME)?,
        SPEED,
        (kept.speed.name(), SPEED_COMMENT),
    );
    let display = table_mut(&mut document, DISPLAY)?;
    put(display, DRAW_ORDER, (kept.order.name(), DRAW_ORDER_COMMENT));
    put(display, SCALE, (i64::from(kept.display.scale), SCALE_COMMENT));
    put(
        display,
        FULL_SCREEN,
        (kept.display.full_screen, FULL_SCREEN_COMMENT),
    );
    put(display, SCALING, (kept.display.scaling.name(), SCALING_COMMENT));
    match kept.ui_scale {
        UiScale::Auto => put(display, UI_SCALE, (UiScale::AUTO, UI_SCALE_COMMENT)),
        UiScale::Whole(scale) => put(display, UI_SCALE, (i64::from(scale), UI_SCALE_COMMENT)),
    }
    put(display, ZOOM_LIMIT, (kept.zoom_limit.value(), ZOOM_LIMIT_COMMENT));
    Ok(document.to_string())
}

/// Sets `key` of `table` to `value` as [`set`] does, or adds it after `comment` when the
/// table does not hold it.
fn put(table: &mut Table, key: &str, (value, comment): (impl Into<Value>, &str)) {
    if table.contains_key(key) {
        set(table, key, value);
        return;
    }
    table[key] = Item::Value(value.into());
    if let Some(mut key) = table.key_mut(key) {
        key.leaf_decor_mut().set_prefix(comment);
    }
}

fn table_mut<'a>(document: &'a mut DocumentMut, name: &'static str) -> Result<&'a mut Table, Malformed> {
    document
        .entry(name)
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .ok_or(Malformed::NotATable(name))
}

/// The settings a game starts with, from the folder of `data`. With neither `opentank.toml`
/// nor `tank.ini` there, as the unpack leaves the folder, the game has its shipped settings.
/// With no `opentank.toml` and a `tank.ini` the player has put there, the original's own or an
/// earlier unpack's, the sound settings come from it, read as the original reads it, and the
/// rest are the shipped ones. A malformed `opentank.toml` gives the shipped settings, with a
/// warning, and so does a `tank.ini` that is there and cannot be read.
pub fn load(data: &Data) -> Config {
    let sound = match data.read_config() {
        Ok(text) => {
            return parse(&text).unwrap_or_else(|error| {
                tracing::warn!("the shipped settings are used: opentank.toml: {error}");
                Config::default()
            });
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => match data.read_settings() {
            Ok(text) => {
                tracing::info!("the sound settings are taken from tank.ini");
                Settings::parse(&text)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(error) => {
                tracing::warn!("the shipped sound settings are used: tank.ini: {error}");
                Settings::default()
            }
        },
        Err(error) => {
            tracing::warn!("the shipped settings are used: opentank.toml: {error}");
            Settings::default()
        }
    };
    Config {
        sound,
        ..Config::default()
    }
}

/// Writes the settings `kept` to the folder's `opentank.toml` as the game ends and as the
/// game options close. The original writes its four sound keys back to `TANK.INI` at those
/// points. A malformed file is left as it is, with a warning, and so is one that cannot be
/// read or written.
pub fn save(data: &Data, kept: Config) {
    let text = match data.read_config() {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            tracing::warn!("opentank.toml is not written: {error}");
            return;
        }
    };
    let written = match write_into(kept, text.as_deref()) {
        Ok(text) => data.write_config(&text),
        Err(error) => {
            tracing::warn!("opentank.toml is not written, as it is malformed: {error}");
            return;
        }
    };
    if let Err(error) = written {
        tracing::warn!("opentank.toml is not written: {error}");
    }
}

fn document(text: &str) -> Result<DocumentMut, Malformed> {
    text.parse::<DocumentMut>()
        .map_err(|error| Malformed::Syntax(error.to_string()))
}

fn table<'a>(document: &'a DocumentMut, name: &'static str) -> Result<Option<&'a Table>, Malformed> {
    document
        .get(name)
        .map(|item| item.as_table().ok_or(Malformed::NotATable(name)))
        .transpose()
}

fn switch(table: &Table, (name, key): (&'static str, &'static str)) -> Result<Option<bool>, Malformed> {
    table
        .get(key)
        .map(|item| item.as_bool().ok_or(Malformed::Value(name, key)))
        .transpose()
}

fn volume(table: &Table, key: &'static str) -> Result<Option<u8>, Malformed> {
    table
        .get(key)
        .map(|item| {
            item.as_integer()
                .and_then(|value| u8::try_from(value).ok())
                .filter(|value| *value <= LOUDEST)
                .ok_or(Malformed::Value(SOUND, key))
        })
        .transpose()
}

/// Sets `key` of `table` to `new`, with the spaces and comment round the old value kept.
fn set(table: &mut Table, key: &str, new: impl Into<Value>) {
    let mut new = new.into();
    if let Some(old) = table.get(key).and_then(Item::as_value) {
        *new.decor_mut() = old.decor().clone();
    }
    table[key] = Item::Value(new);
}
