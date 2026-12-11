//! The ids of the front end's items. An item's id picks its action, and it is also the number of
//! the string the status bar shows for it. Ids are reused from screen to screen, so these are
//! constants and ranges, grouped by the screen that holds them, and not an enum.

use std::ops::RangeInclusive;

/// The status bar, on every screen (id 332).
pub const STATUS_BAR: u16 = 332;

/// The main menu's button to the campaign menu (id 0, string "CAMPAIGN MENU").
pub const MAIN_CAMPAIGN: u16 = 0;
/// The main menu's button to the options (id 2). The original opens its sound options screen;
/// the engine opens its game options.
pub const MAIN_OPTIONS: u16 = 2;
/// The main menu's toggle between a standard and a tough game (id 3).
pub const MAIN_DIFFICULTY: u16 = 3;
/// The main menu's button to the credits (id 4).
pub const MAIN_CREDITS: u16 = 4;
/// The main menu's button to quit (id 5).
pub const MAIN_QUIT: u16 = 5;
/// The main menu's animation (id 6).
pub const MAIN_ANIMATION: u16 = 6;

/// The campaign menu's icon of the time trial (id 10).
pub const ERA_ICON_TIME_TRIAL: u16 = 10;
/// The campaign menu's icon of the stone age (id 11).
pub const ERA_ICON_FIRST: u16 = 11;
/// The campaign menu's icons of the four eras (ids 11 to 14), the stone age first.
pub const ERA_ICONS: RangeInclusive<u16> = ERA_ICON_FIRST..=14;
/// The campaign menu's icon of training (id 15).
pub const ERA_ICON_TRAINING: u16 = 15;
/// The campaign menu's button to the load screen (id 16).
pub const CAMPAIGN_LOAD: u16 = 16;
/// The campaign menu's button to the save screen (id 17).
pub const CAMPAIGN_SAVE: u16 = 17;
/// The campaign menu's button back to the main menu (id 18).
pub const CAMPAIGN_EXIT: u16 = 18;
/// The campaign menu's play button (id 19), which the action table has and no item carries.
pub const CAMPAIGN_PLAY: u16 = 19;
/// The campaign menu's animation (id 20).
pub const CAMPAIGN_ANIMATION: u16 = 20;

/// Training's level icons (ids 21 to 28).
pub const TRAINING_LEVELS: RangeInclusive<u16> = 21..=28;
/// Training's exit to the campaign menu (id 29).
pub const TRAINING_EXIT: u16 = 29;
/// Training's button to the save screen (id 30).
pub const TRAINING_SAVE: u16 = 30;
/// Training's button to the load screen (id 31).
pub const TRAINING_LOAD: u16 = 31;
/// Training's animation (id 32).
pub const TRAINING_ANIMATION: u16 = 32;

/// The level icons of each era's map, the stone age's first (ids 41 to 46, 51 to 56, 61 to 66
/// and 71 to 76).
pub const ERA_LEVELS: [RangeInclusive<u16>; 4] = [41..=46, 51..=56, 61..=66, 71..=76];
/// Each era's exit to the campaign menu (ids 47, 57, 67 and 77).
pub const ERA_MAP_EXIT: [u16; 4] = [47, 57, 67, 77];
/// Each era's button to the save screen (ids 48, 58, 68 and 78).
pub const ERA_MAP_SAVE: [u16; 4] = [48, 58, 68, 78];
/// Each era's button to the load screen (ids 49, 59, 69 and 79).
pub const ERA_MAP_LOAD: [u16; 4] = [49, 59, 69, 79];
/// Each era's animation (ids 50, 60, 70 and 80).
pub const ERA_MAP_ANIMATION: [u16; 4] = [50, 60, 70, 80];

/// The sound options' music slider: knob, up arrow, down arrow and track (ids 101 to 104).
pub const MUSIC_SLIDER: RangeInclusive<u16> = 101..=104;
/// The sound options' effects slider, laid out as the music's (ids 105 to 108).
pub const EFFECTS_SLIDER: RangeInclusive<u16> = 105..=108;
/// The sound options' exit (id 109), which the game options' exit takes too.
pub const SOUND_OPTIONS_EXIT: u16 = 109;
/// The sound options' animation (id 110).
pub const SOUND_OPTIONS_ANIMATION: u16 = 110;

/// The load screen's slots (ids 111 to 120).
pub const LOAD_SLOTS: RangeInclusive<u16> = 111..=120;
/// The load screen's exit (id 121).
pub const LOAD_EXIT: u16 = 121;
/// The load screen's animation (id 122).
pub const LOAD_ANIMATION: u16 = 122;

/// The save screen's slots (ids 131 to 140).
pub const SAVE_SLOTS: RangeInclusive<u16> = 131..=140;
/// The save screen's exit (id 141).
pub const SAVE_EXIT: u16 = 141;
/// The save screen's animation (id 142).
pub const SAVE_ANIMATION: u16 = 142;

/// The high score cells, row r and column c being item 151 + 3r + c (ids 151 to 180).
pub const SCORE_CELLS: RangeInclusive<u16> = 151..=180;
/// The high score screen's animation (id 181).
pub const HIGH_SCORES_ANIMATION: u16 = 181;
/// The high score screen's exit (id 182).
pub const HIGH_SCORES_EXIT: u16 = 182;

/// The score sheet's animation (id 281).
pub const SHEET_ANIMATION: u16 = 281;
/// The small animations beside the four bars (ids 282 to 285).
pub const SHEET_BAR_ANIMATIONS: RangeInclusive<u16> = 282..=285;
/// The score sheet's total (id 286).
pub const SHEET_TOTAL: u16 = 286;
/// The score sheet's bars: health, tanks, sheep and parts (ids 287 to 290).
pub const SHEET_BARS: [u16; 4] = [287, 288, 289, 290];
/// The score sheet's game score (id 291).
pub const SHEET_GAME_SCORE: u16 = 291;
/// The score sheet's exit, to the high scores (id 292).
pub const SHEET_EXIT: u16 = 292;
/// The boxes of the bars' bonuses, in the order of [`SHEET_BARS`] (ids 293 to 296).
pub const SHEET_BONUSES: [u16; 4] = [293, 294, 295, 296];

/// The credits' animation, at whose foot the lines leave (id 301).
pub const CREDITS_ANIMATION: u16 = 301;
/// The credits' exit (id 302).
pub const CREDITS_EXIT: u16 = 302;
/// The credits' box (id 303).
pub const CREDITS_BOX: u16 = 303;

/// The time trial map's animation (id 311).
pub const TIME_TRIAL_ANIMATION: u16 = 311;
/// The time trial map's exit to the campaign menu (id 312).
pub const TIME_TRIAL_EXIT: u16 = 312;
/// The time trial map's button to the load screen (id 313).
pub const TIME_TRIAL_LOAD: u16 = 313;
/// The time trial map's button to the save screen (id 314).
pub const TIME_TRIAL_SAVE: u16 = 314;
/// The time trial map's level icons (ids 315 to 322).
pub const TIME_TRIAL_LEVELS: RangeInclusive<u16> = 315..=322;

/// The boxes of the engine's game options, which no screen of the disc has (ids 400 to 409).
pub const OPTION_BOXES: RangeInclusive<u16> = 400..=409;

/// Whether `id` exits a map to the campaign menu.
pub(crate) fn is_map_exit(id: u16) -> bool {
    id == TIME_TRIAL_EXIT || ERA_MAP_EXIT.contains(&id)
}

/// Whether `id` takes a map to the save screen.
pub(crate) fn is_map_save(id: u16) -> bool {
    id == TRAINING_SAVE || id == TIME_TRIAL_SAVE || ERA_MAP_SAVE.contains(&id)
}

/// Whether `id` takes a map to the load screen.
pub(crate) fn is_map_load(id: u16) -> bool {
    id == TRAINING_LOAD || id == TIME_TRIAL_LOAD || ERA_MAP_LOAD.contains(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_keeps_its_ids_apart() {
        let singles = [
            STATUS_BAR,
            MAIN_CAMPAIGN,
            MAIN_OPTIONS,
            MAIN_DIFFICULTY,
            MAIN_CREDITS,
            MAIN_QUIT,
            MAIN_ANIMATION,
            CAMPAIGN_LOAD,
            CAMPAIGN_SAVE,
            CAMPAIGN_EXIT,
            CAMPAIGN_PLAY,
            CAMPAIGN_ANIMATION,
            TRAINING_EXIT,
            TRAINING_SAVE,
            TRAINING_LOAD,
            TRAINING_ANIMATION,
            SOUND_OPTIONS_EXIT,
            SOUND_OPTIONS_ANIMATION,
            LOAD_EXIT,
            LOAD_ANIMATION,
            SAVE_EXIT,
            SAVE_ANIMATION,
            HIGH_SCORES_ANIMATION,
            HIGH_SCORES_EXIT,
            SHEET_ANIMATION,
            SHEET_TOTAL,
            SHEET_GAME_SCORE,
            SHEET_EXIT,
            CREDITS_ANIMATION,
            CREDITS_EXIT,
            CREDITS_BOX,
            TIME_TRIAL_ANIMATION,
            TIME_TRIAL_EXIT,
            TIME_TRIAL_LOAD,
            TIME_TRIAL_SAVE,
        ];
        let mut ids: Vec<u16> = singles.to_vec();
        for range in [
            TRAINING_LEVELS,
            MUSIC_SLIDER,
            EFFECTS_SLIDER,
            LOAD_SLOTS,
            SAVE_SLOTS,
            SCORE_CELLS,
        ]
        .into_iter()
        .chain(ERA_LEVELS)
        .chain([SHEET_BAR_ANIMATIONS, TIME_TRIAL_LEVELS, OPTION_BOXES])
        {
            ids.extend(range);
        }
        for list in [
            ERA_MAP_EXIT,
            ERA_MAP_SAVE,
            ERA_MAP_LOAD,
            ERA_MAP_ANIMATION,
            SHEET_BARS,
            SHEET_BONUSES,
        ] {
            ids.extend(list);
        }
        ids.sort_unstable();
        assert!(
            ids.windows(2).all(|pair| pair[0] != pair[1]),
            "an id is named twice"
        );
    }

    #[test]
    fn a_map_button_is_found_on_each_map() {
        assert!([47, 57, 67, 77, 312].into_iter().all(is_map_exit));
        assert!([30, 48, 58, 68, 78, 314].into_iter().all(is_map_save));
        assert!([31, 49, 59, 69, 79, 313].into_iter().all(is_map_load));
        assert!(
            ![29, 121, 292]
                .into_iter()
                .any(|id| is_map_exit(id) || is_map_save(id) || is_map_load(id))
        );
    }
}
