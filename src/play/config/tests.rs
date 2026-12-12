use std::path::Path;

use tracing::Level;
use tt_formats::testutil::{TempDir, logged};

use super::*;
use crate::play::clock::Speed;

fn quiet() -> Settings {
    Settings {
        effects: false,
        effects_volume: 40,
        music: true,
        music_volume: 0,
    }
}

fn sound(settings: Settings) -> Config {
    Config {
        sound: settings,
        ..Config::default()
    }
}

/// The settings of [`quiet`] with `options`.
fn quiet_with(options: Options) -> Config {
    Config {
        sound: quiet(),
        options,
    }
}

/// The `[display]` table a file without one is given.
macro_rules! display_keys {
    () => {
        concat!(
            "\n[display]\n# depth or original\ndraw_order = \"depth\"\n",
            "# 1 or more: the window opens at this many times 640 by 480\nscale = 2\n",
            "# true or false; Alt+Enter switches it\nfull_screen = false\n",
            "# integer or smooth\nscaling = \"integer\"\n",
            "# auto or 1 or more: a level's picture is the window's size over this, at least 640 by 480\nui_scale = \"auto\"\n",
            "# 1 to 3 in steps of 0.25: how far the mouse wheel zooms a level out\nzoom_limit = 2\n",
        )
    };
}

/// What a new file adds after its `[sound]` table.
const NEW_TABLES: &str = concat!(
    "\n[game]\n# slow, normal or fast\nspeed = \"normal\"\n",
    display_keys!()
);

/// What a file with `[game]` and no `[display]` has added.
const NEW_DISPLAY: &str = display_keys!();

fn write(folder: &Path, name: &str, text: &str) {
    std::fs::write(folder.join(name), text).unwrap();
}

fn read(folder: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(folder.join(name)).ok()
}

#[test]
fn the_settings_written_are_the_settings_read() {
    let text = write_into(sound(quiet()), None).unwrap();
    assert_eq!(
        text,
        format!(
            "[sound]\neffects = false\neffects_volume = 40\nmusic = true\nmusic_volume = 0\n{NEW_TABLES}"
        )
    );
    assert_eq!(parse(&text), Ok(sound(quiet())));
    assert_eq!(parse(""), Ok(Config::default()));
    assert_eq!(
        parse("[sound]\nmusic_volume = 10\n"),
        Ok(sound(Settings {
            music_volume: 10,
            ..Settings::default()
        })),
        "a missing key keeps the shipped value"
    );
}

#[test]
fn a_file_that_is_not_one_is_malformed() {
    assert!(matches!(parse("[sound"), Err(Malformed::Syntax(_))));
    assert_eq!(parse("sound = 3\n"), Err(Malformed::NotATable(SOUND)));
    assert_eq!(parse("game = 3\n"), Err(Malformed::NotATable(GAME)));
    assert_eq!(
        parse("[sound]\neffects = 1\n"),
        Err(Malformed::Value(SOUND, EFFECTS))
    );
    assert_eq!(
        parse("[sound]\nmusic_volume = 101\n"),
        Err(Malformed::Value(SOUND, MUSIC_VOLUME))
    );
    assert_eq!(
        parse("[sound]\neffects_volume = -1\n"),
        Err(Malformed::Value(SOUND, EFFECTS_VOLUME))
    );
    assert_eq!(
        write_into(sound(quiet()), Some("[sound]\nmusic = \"yes\"\n")),
        Err(Malformed::Value(SOUND, MUSIC))
    );
}

#[test]
fn comments_and_other_tables_are_sound() {
    let text = "# opentank's settings\n\n[video]\nscale = 2 # doubled\n\n[sound]\n# off for now\neffects = true # the samples\nmusic_volume = 75\n";
    let written = write_into(sound(quiet()), Some(text)).unwrap();
    assert_eq!(
        written,
        format!(
            "# opentank's settings\n\n[video]\nscale = 2 # doubled\n\n[sound]\n# off for now\neffects = false # the samples\nmusic_volume = 0\neffects_volume = 40\nmusic = true\n{NEW_TABLES}"
        )
    );
    assert_eq!(parse(&written), Ok(sound(quiet())));
}

#[test]
fn the_first_run_takes_tank_ini_and_writes_only_opentank_toml() {
    let dir = TempDir::new();
    let tank_ini = "[SOUND]\r\nSFX = 0\r\nFXVOL = 40\r\nCD = 1\r\nAUDIOVOL = 0\r\n";
    write(dir.path(), "tank.ini", tank_ini);
    let data = Data::at(dir.path());
    assert_eq!(load(&data), sound(quiet()));
    assert_eq!(read(dir.path(), "opentank.toml"), None);

    let louder = Settings {
        music_volume: 60,
        ..quiet()
    };
    save(&data, sound(louder));
    assert_eq!(read(dir.path(), "tank.ini").as_deref(), Some(tank_ini));
    write(
        dir.path(),
        "tank.ini",
        "[SOUND]\r\nSFX = 1\r\nFXVOL = 75\r\nCD = 1\r\nAUDIOVOL = 75\r\n",
    );
    assert_eq!(
        load(&data),
        sound(louder),
        "tank.ini is not read once opentank.toml is there"
    );
}

#[test]
fn with_neither_file_the_shipped_settings_are_used_and_nothing_is_warned_of() {
    let dir = TempDir::new();
    let data = Data::at(dir.path());
    let (loaded, logs) = logged(|| load(&data));
    assert_eq!(loaded, Config::default());
    assert_eq!(logs, []);
    save(&data, sound(Settings::default()));
    assert_eq!(
        read(dir.path(), "opentank.toml"),
        Some(format!(
            "[sound]\neffects = true\neffects_volume = 75\nmusic = true\nmusic_volume = 75\n{NEW_TABLES}"
        ))
    );
}

#[test]
fn a_tank_ini_that_cannot_be_read_gives_the_shipped_sound_settings_with_a_warning() {
    let dir = TempDir::new();
    std::fs::create_dir(dir.path().join("tank.ini")).unwrap();
    let (loaded, logs) = logged(|| load(&Data::at(dir.path())));
    assert_eq!(loaded, Config::default());
    let levels: Vec<Level> = logs.iter().map(|event| event.level).collect();
    assert_eq!(levels, [Level::WARN]);
}

#[test]
fn a_malformed_file_gives_the_shipped_settings_and_is_left_alone() {
    let dir = TempDir::new();
    let broken = "[sound]\neffects_volume = \"loud\"\n";
    write(dir.path(), "opentank.toml", broken);
    write(dir.path(), "tank.ini", "[SOUND]\r\nFXVOL = 40\r\n");
    let data = Data::at(dir.path());
    assert_eq!(load(&data), Config::default());
    save(&data, sound(quiet()));
    assert_eq!(read(dir.path(), "opentank.toml").as_deref(), Some(broken));
}

#[test]
fn each_speed_is_read_by_its_name_and_a_missing_one_is_normal() {
    for (name, speed) in [
        ("slow", Speed::Slow),
        ("normal", Speed::Normal),
        ("fast", Speed::Fast),
    ] {
        let parsed = parse(&format!("[game]\nspeed = \"{name}\"\n")).map(|config| config.options.speed);
        assert_eq!(parsed, Ok(speed), "{name}");
    }
    assert_eq!(
        parse("[game]\n").map(|config| config.options.speed),
        Ok(Speed::Normal)
    );
    assert_eq!(
        parse("[sound]\n").map(|config| config.options.speed),
        Ok(Speed::Normal)
    );
}

#[test]
fn an_unknown_speed_is_malformed_and_the_file_is_left_alone() {
    for text in [
        "[game]\nspeed = \"turbo\"\n",
        "[game]\nspeed = 2\n",
        "[game]\nspeed = \"Fast\"\n",
    ] {
        assert_eq!(parse(text), Err(Malformed::Value(GAME, SPEED)), "{text}");
    }
    let dir = TempDir::new();
    let broken = "[sound]\nmusic = true\n\n[game]\nspeed = \"turbo\"\n";
    write(dir.path(), "opentank.toml", broken);
    let data = Data::at(dir.path());
    assert_eq!(load(&data), Config::default());
    save(&data, sound(quiet()));
    assert_eq!(read(dir.path(), "opentank.toml").as_deref(), Some(broken));
}

#[test]
fn a_speed_that_is_there_takes_its_new_value_and_keeps_its_comments() {
    let text = "[game]\n# the speed I like\nspeed = \"slow\" # for now\n\n[sound]\nmusic = false\n";
    let fast = quiet_with(Options {
        speed: Speed::Fast,
        ..Options::default()
    });
    let written = write_into(fast, Some(text)).unwrap();
    assert_eq!(
        written,
        format!(
            "[game]\n# the speed I like\nspeed = \"fast\" # for now\n\n[sound]\nmusic = true\neffects = false\neffects_volume = 40\nmusic_volume = 0\n{NEW_DISPLAY}"
        )
    );
    assert_eq!(
        parse(&written),
        Ok(quiet_with(Options {
            speed: Speed::Fast,
            order: Order::Depth,
            display: Display::default(),
            ui_scale: UiScale::Auto,
            zoom_limit: ZoomLimit::default(),
        }))
    );
    let added = write_into(sound(quiet()), Some("[game]\n")).unwrap();
    assert_eq!(
        parse(&added).map(|config| config.options.speed),
        Ok(Speed::Normal)
    );
    assert!(
        added.contains("# slow, normal or fast\nspeed = \"normal\"\n"),
        "{added}"
    );
}

#[test]
fn each_draw_order_is_read_by_its_name_and_a_missing_one_is_depth() {
    for (name, order) in [("depth", Order::Depth), ("original", Order::Original)] {
        let parsed =
            parse(&format!("[display]\ndraw_order = \"{name}\"\n")).map(|config| config.options.order);
        assert_eq!(parsed, Ok(order), "{name}");
    }
    assert_eq!(
        parse("[display]\n").map(|config| config.options.order),
        Ok(Order::Depth)
    );
    assert_eq!(
        parse("[game]\n").map(|config| config.options.order),
        Ok(Order::Depth)
    );
}

#[test]
fn an_unknown_draw_order_is_malformed_and_the_file_is_left_alone() {
    assert_eq!(parse("display = 3\n"), Err(Malformed::NotATable(DISPLAY)));
    for text in [
        "[display]\ndraw_order = \"painter\"\n",
        "[display]\ndraw_order = true\n",
        "[display]\ndraw_order = \"Depth\"\n",
    ] {
        assert_eq!(parse(text), Err(Malformed::Value(DISPLAY, DRAW_ORDER)), "{text}");
    }
    let dir = TempDir::new();
    let broken = "[sound]\nmusic = true\n\n[display]\ndraw_order = \"painter\"\n";
    write(dir.path(), "opentank.toml", broken);
    let data = Data::at(dir.path());
    assert_eq!(load(&data), Config::default());
    save(&data, sound(quiet()));
    assert_eq!(read(dir.path(), "opentank.toml").as_deref(), Some(broken));
}

#[test]
fn a_draw_order_that_is_there_takes_its_new_value_and_keeps_its_comments() {
    let text = "[display]\n# for the reference pictures\ndraw_order = \"depth\" # as shipped\n\n[game]\nspeed = \"normal\"\n";
    let original = quiet_with(Options {
        speed: Speed::Slow,
        order: Order::Original,
        ..Options::default()
    });
    let written = write_into(original, Some(text)).unwrap();
    assert_eq!(
        written,
        concat!(
            "[display]\n# for the reference pictures\ndraw_order = \"original\" # as shipped\n",
            "# 1 or more: the window opens at this many times 640 by 480\nscale = 2\n",
            "# true or false; Alt+Enter switches it\nfull_screen = false\n",
            "# integer or smooth\nscaling = \"integer\"\n",
            "# auto or 1 or more: a level's picture is the window's size over this, at least 640 by 480\nui_scale = \"auto\"\n",
            "# 1 to 3 in steps of 0.25: how far the mouse wheel zooms a level out\nzoom_limit = 2\n",
            "\n[game]\nspeed = \"slow\"\n\n[sound]\neffects = false\neffects_volume = 40\nmusic = true\n",
            "music_volume = 0\n",
        )
    );
    assert_eq!(
        parse(&written),
        Ok(quiet_with(Options {
            speed: Speed::Slow,
            order: Order::Original,
            display: Display::default(),
            ui_scale: UiScale::Auto,
            zoom_limit: ZoomLimit::default(),
        }))
    );
}

#[test]
fn each_display_key_is_read_and_a_missing_one_keeps_the_shipped_value() {
    let text = "[display]\nscale = 3\nfull_screen = true\nscaling = \"smooth\"\n";
    assert_eq!(
        parse(text).map(|config| config.options.display),
        Ok(Display {
            scale: 3,
            full_screen: true,
            scaling: Scaling::Smooth,
        })
    );
    assert_eq!(
        parse("[display]\nscaling = \"integer\"\n").map(|config| config.options.display),
        Ok(Display::default())
    );
    assert_eq!(
        parse("[sound]\n").map(|config| config.options.display),
        Ok(Display::default())
    );
}

#[test]
fn a_display_key_that_is_not_one_is_malformed_and_the_file_is_left_alone() {
    for (text, key) in [
        ("[display]\nscale = 0\n", SCALE),
        ("[display]\nscale = -2\n", SCALE),
        ("[display]\nscale = \"2\"\n", SCALE),
        ("[display]\nscale = 1.5\n", SCALE),
        ("[display]\nfull_screen = 1\n", FULL_SCREEN),
        ("[display]\nscaling = \"nearest\"\n", SCALING),
        ("[display]\nscaling = \"Smooth\"\n", SCALING),
    ] {
        assert_eq!(parse(text), Err(Malformed::Value(DISPLAY, key)), "{text}");
    }
    let dir = TempDir::new();
    let broken = "[sound]\nmusic = true\n\n[display]\nscale = 0\n";
    write(dir.path(), "opentank.toml", broken);
    let data = Data::at(dir.path());
    assert_eq!(load(&data), Config::default());
    save(&data, sound(quiet()));
    assert_eq!(read(dir.path(), "opentank.toml").as_deref(), Some(broken));
}

#[test]
fn the_display_keys_take_their_new_values_and_keep_their_comments() {
    let text = "[display]\n# big\nscale = 2 # for the television\nfull_screen = false # for now\nscaling = \"integer\"\n";
    let full = quiet_with(Options {
        display: Display {
            scale: 4,
            full_screen: true,
            scaling: Scaling::Smooth,
        },
        ..Options::default()
    });
    let written = write_into(full, Some(text)).unwrap();
    assert!(
        written.starts_with(
            "[display]\n# big\nscale = 4 # for the television\nfull_screen = true # for now\nscaling = \"smooth\"\n"
        ),
        "{written}"
    );
    assert_eq!(
        parse(&written).map(|config| config.options.display),
        Ok(Display {
            scale: 4,
            full_screen: true,
            scaling: Scaling::Smooth,
        })
    );
    let dir = TempDir::new();
    let data = Data::at(dir.path());
    save(&data, full);
    assert!(load(&data).options.display.full_screen);
    save(&data, sound(quiet()));
    assert!(!load(&data).options.display.full_screen);
}

#[test]
fn the_ui_scale_is_auto_or_a_whole_number_and_keeps_its_comments() {
    assert_eq!(
        parse("[sound]\n").map(|config| config.options.ui_scale),
        Ok(UiScale::Auto)
    );
    assert_eq!(
        parse("[display]\nui_scale = 3\n").map(|config| config.options.ui_scale),
        Ok(UiScale::Whole(3))
    );
    assert_eq!(
        parse("[display]\nui_scale = \"auto\"\n").map(|config| config.options.ui_scale),
        Ok(UiScale::Auto)
    );
    for text in ["[display]\nui_scale = 0\n", "[display]\nui_scale = \"big\"\n"] {
        assert_eq!(parse(text), Err(Malformed::Value(DISPLAY, UI_SCALE)), "{text}");
    }
    let text = "[display]\nui_scale = \"auto\" # for the television\n";
    let whole = quiet_with(Options {
        ui_scale: UiScale::Whole(2),
        ..Options::default()
    });
    let written = write_into(whole, Some(text)).unwrap();
    assert!(
        written.contains("ui_scale = 2 # for the television\n"),
        "{written}"
    );
    assert_eq!(
        parse(&written).map(|config| config.options.ui_scale),
        Ok(UiScale::Whole(2))
    );
}

#[test]
fn the_zoom_limit_is_1_to_3_in_quarters_and_keeps_its_comments() {
    assert_eq!(
        parse("[sound]\n").map(|config| config.options.zoom_limit),
        Ok(ZoomLimit::default())
    );
    assert_eq!(
        parse("[display]\nzoom_limit = 2.75\n").map(|config| config.options.zoom_limit.quarters()),
        Ok(11)
    );
    for text in ["[display]\nzoom_limit = 3.5\n", "[display]\nzoom_limit = 1.3\n"] {
        assert_eq!(parse(text), Err(Malformed::Value(DISPLAY, ZOOM_LIMIT)), "{text}");
    }
    let text = "[display]\nzoom_limit = 2 # wide\n";
    let limit = ZoomLimit::of_setting(&toml_edit::value(1.5)).unwrap();
    let written = write_into(
        quiet_with(Options {
            zoom_limit: limit,
            ..Options::default()
        }),
        Some(text),
    )
    .unwrap();
    assert!(written.contains("zoom_limit = 1.5 # wide\n"), "{written}");
    assert_eq!(parse(&written).map(|config| config.options.zoom_limit), Ok(limit));
}
