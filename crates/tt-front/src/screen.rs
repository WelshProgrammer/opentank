//! The screens the front end shows.

use tt_formats::raw_enum;

use crate::strings;

raw_enum! {
    /// A screen of the front end. Item n of chunk 28 is screen n; the numbers the engine never
    /// enters (7, 12 to 18, 22 and 23) are 2-byte placeholders in the pack and have no variant.
    pub enum Screen(u8) as "screen" {
        /// The main menu (screen 0).
        MainMenu = 0,
        /// The campaign menu (screen 1), where an era or training is chosen.
        CampaignMenu = 1,
        /// Training's map (screen 2).
        TrainingMap = 2,
        /// The stone age's map (screen 3).
        StoneAgeMap = 3,
        /// The medieval era's map (screen 4).
        MedievalMap = 4,
        /// The modern era's map (screen 5).
        ModernMap = 5,
        /// The future's map (screen 6).
        FutureMap = 6,
        /// The load screen (screen 8).
        Load = 8,
        /// The save screen (screen 9).
        Save = 9,
        /// The high score screen (screen 10).
        HighScores = 10,
        /// The original's sound options screen (screen 11): two sliders and an exit. The engine
        /// never enters it, the main menu's options button opens [`Screen::GameOptions`] instead,
        /// but takes its pieces for them.
        SoundOptions = 11,
        /// The engine's own game options screen, which takes the number of a placeholder
        /// (screen 19).
        GameOptions = 19,
        /// The score sheet (screen 20).
        ScoreSheet = 20,
        /// The credits (screen 21).
        Credits = 21,
        /// The time trial's map (screen 24).
        TimeTrialMap = 24,
    }
}

impl Screen {
    /// The index of the screen's item in chunk 28.
    pub(crate) fn index(self) -> usize {
        usize::from(self.raw())
    }

    /// The number of the screen's title string, which the status bar shows while the pointer is
    /// over it.
    pub(crate) fn title(self) -> u16 {
        match self {
            Self::MainMenu => strings::TITLE_MAIN_MENU,
            Self::CampaignMenu => strings::TITLE_CAMPAIGN_MENU,
            Self::TrainingMap => strings::TITLE_TRAINING_MAP,
            Self::StoneAgeMap => strings::TITLE_STONE_AGE_MAP,
            Self::MedievalMap => strings::TITLE_MEDIEVAL_MAP,
            Self::ModernMap => strings::TITLE_MODERN_MAP,
            Self::FutureMap => strings::TITLE_FUTURE_MAP,
            Self::Load => strings::TITLE_LOAD,
            Self::Save => strings::TITLE_SAVE,
            Self::HighScores => strings::TITLE_HIGH_SCORES,
            Self::SoundOptions => strings::TITLE_SOUND_OPTIONS,
            Self::GameOptions => strings::TITLE_GAME_OPTIONS,
            Self::ScoreSheet => strings::TITLE_SCORE_SHEET,
            Self::Credits => strings::TITLE_CREDITS,
            Self::TimeTrialMap => strings::TITLE_TIME_TRIAL_MAP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_screen_has_the_title_the_original_gives_it() {
        assert_eq!(
            Screen::ALL.map(Screen::title),
            [
                323, 324, 325, 326, 327, 328, 329, 342, 343, 333, 332, 331, 344, 334, 345
            ]
        );
    }

    #[test]
    fn a_screen_is_known_by_its_number_and_a_placeholder_is_not() {
        assert_eq!(Screen::try_from(24), Ok(Screen::TimeTrialMap));
        assert_eq!(
            Screen::ALL.map(Screen::raw),
            [0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 19, 20, 21, 24]
        );
        for placeholder in [7, 12, 13, 14, 15, 16, 17, 18, 22, 23, 25] {
            assert!(Screen::try_from(placeholder).is_err(), "{placeholder}");
        }
    }
}
