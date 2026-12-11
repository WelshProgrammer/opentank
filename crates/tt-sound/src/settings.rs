//! The sound settings, which the original keeps in the `[SOUND]` section of `tank.ini`.

/// The four sound settings, named by their keys in `tank.ini`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Settings {
    /// `SFX`: the sound effects play.
    pub effects: bool,
    /// `FXVOL`: the effects volume, 0 to 100.
    pub effects_volume: u8,
    /// `CD`: the music plays.
    pub music: bool,
    /// `AUDIOVOL`: the music volume, 0 to 100.
    pub music_volume: u8,
}

impl Default for Settings {
    /// The settings the game ships with.
    fn default() -> Self {
        Self {
            effects: true,
            effects_volume: 75,
            music: true,
            music_volume: 75,
        }
    }
}

impl Settings {
    /// The section the settings are in.
    const SECTION: &'static str = "[SOUND]";

    /// The settings in the text of a `tank.ini`, read a word at a time into sections of keys
    /// as the original reads it. A key that is missing, or whose value is no whole number,
    /// keeps the value the game ships with.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        let mut in_section = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_section = line.eq_ignore_ascii_case(Self::SECTION);
                continue;
            }
            let Some((key, value)) = line.split_once('=').filter(|_| in_section) else {
                continue;
            };
            let Ok(value) = value.trim().parse::<u8>() else {
                continue;
            };
            match key.trim().to_ascii_uppercase().as_str() {
                "SFX" => settings.effects = value != 0,
                "FXVOL" => settings.effects_volume = value,
                "CD" => settings.music = value != 0,
                "AUDIOVOL" => settings.music_volume = value,
                _ => {}
            }
        }
        settings
    }

    /// The master volume of the samples: the effects volume times 127 over 100, rounded down,
    /// and 127 for a volume above 100.
    #[must_use]
    pub fn master(self) -> u8 {
        let scaled = u16::from(self.effects_volume) * 127 / 100;
        u8::try_from(scaled).unwrap_or(u8::MAX).min(127)
    }

    /// The music volume as the original keeps it: itself, or 127 above 100.
    #[must_use]
    pub fn music_level(self) -> u8 {
        if self.music_volume > 100 {
            127
        } else {
            self.music_volume
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_section_is_read_and_what_is_missing_keeps_the_shipped_value() {
        let text = "[WORLD]\nLANGUAGE = 3\nFXVOL = 1\n[SOUND]\nSFX = 0\nFXVOL = 40\nAUDIOVOL = x\n";
        let settings = Settings::parse(text);
        assert_eq!(
            settings,
            Settings {
                effects: false,
                effects_volume: 40,
                music: true,
                music_volume: 75,
            }
        );
        assert_eq!(settings.master(), 50, "40 × 127 / 100 rounded down");
        assert_eq!(Settings::default().master(), 95);
        let loud = Settings {
            effects_volume: 101,
            music_volume: 101,
            ..Settings::default()
        };
        assert_eq!((loud.master(), loud.music_level()), (127, 127));
        assert_eq!(Settings::parse(""), Settings::default());
    }
}
