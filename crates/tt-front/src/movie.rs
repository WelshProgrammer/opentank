//! The movies the game plays.

use tt_formats::raw_enum;

raw_enum! {
    /// A movie the game can play. The number is the one a request names and the one a level's
    /// trigger gives for an era's movie (2 to 5, on the last level of each era). The
    /// original plays nothing for a number of 8 or more.
    pub enum Movie(u8) as "movie" {
        /// `gamelogo` (movie 0): not on the disc, and nothing in the game plays it.
        GameLogo = 0,
        /// `intro` (movie 1), played last of the opening movies.
        Intro = 1,
        /// `dragon` (movie 2), after the stone age's last level.
        Dragon = 2,
        /// `heli` (movie 3), after the medieval era's last level.
        Heli = 3,
        /// `saucer` (movie 4), after the modern era's last level.
        Saucer = 4,
        /// `end` (movie 5), after the future era's last level; not on the disc.
        End = 5,
        /// `dmaman` (movie 6), played second of the opening movies.
        DmaMan = 6,
        /// `inter` (movie 7), played first of the opening movies.
        Inter = 7,
    }
}

impl Movie {
    /// The movie's file name without its extension.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GameLogo => "gamelogo",
            Self::Intro => "intro",
            Self::Dragon => "dragon",
            Self::Heli => "heli",
            Self::Saucer => "saucer",
            Self::End => "end",
            Self::DmaMan => "dmaman",
            Self::Inter => "inter",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_movie_is_named_by_its_number_and_a_number_past_7_has_none() {
        assert_eq!(
            Movie::ALL.map(Movie::name),
            [
                "gamelogo", "intro", "dragon", "heli", "saucer", "end", "dmaman", "inter"
            ]
        );
        assert_eq!(Movie::try_from(2), Ok(Movie::Dragon));
        assert!((8..=u8::MAX).all(|number| Movie::try_from(number).is_err()));
    }
}
