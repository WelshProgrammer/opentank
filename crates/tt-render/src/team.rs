//! The colours of the players: the palette entries the original finds for them.

use tt_formats::palette::Palette;
use tt_world::{MarkerColour, TeamColour, World};

/// A strong and a weak part of a player's colour, as the display has them.
const STRONG: u8 = 255;
const WEAK: u8 = 32;

/// The colours of the four colour numbers: red, green, blue and yellow.
const COLOURS: [[u8; 3]; 4] = [
    [STRONG, WEAK, WEAK],
    [WEAK, STRONG, WEAK],
    [WEAK, WEAK, STRONG],
    [STRONG, STRONG, WEAK],
];

/// The colours the pointer's set-up finds for its marker: R, and after G the
/// three paler greens of a click's flash.
const MARKER_RED: [u8; 3] = [STRONG, 0, 0];
const FLASH: [[u8; 3]; 3] = [[128, STRONG, 128], [192, STRONG, 192], [STRONG; 3]];

/// The 16 colours a turret's middle piece pulses through: dark red up to
/// white and back down.
const PULSE: [[u8; 3]; 16] = [
    [128, 0, 0],
    [144, 32, 32],
    [160, 64, 64],
    [176, 96, 96],
    [192, 128, 128],
    [208, 160, 160],
    [224, 192, 192],
    [240, 224, 224],
    [STRONG; 3],
    [240, 224, 224],
    [224, 192, 192],
    [208, 160, 160],
    [192, 128, 128],
    [176, 96, 96],
    [160, 64, 64],
    [144, 32, 32],
];

/// Which of [`FLASH`] each of the twelve colours of a flash is, with `None` for G.
const FLASH_ORDER: [Option<usize>; 12] = [
    None,
    Some(0),
    Some(1),
    Some(2),
    Some(2),
    Some(2),
    Some(2),
    Some(2),
    Some(2),
    Some(1),
    Some(0),
    None,
];

/// The entry of `shown`, a palette on the display's scale, nearest to `wanted`:
/// by the sum of the squares of the three differences, the first entry winning a tie, with no
/// entry passed over.
pub(crate) fn nearest(shown: &[[u8; 3]], wanted: [i32; 3]) -> u8 {
    let distance = |colour: &[u8; 3]| -> i64 {
        colour
            .iter()
            .zip(wanted)
            .map(|(part, wanted)| (i64::from(*part) - i64::from(wanted)).pow(2))
            .sum()
    };
    let found = (0..=u8::MAX)
        .zip(shown)
        .min_by_key(|(_, colour)| distance(colour));
    found.map_or(0, |(entry, _)| entry)
}

/// The palette entry of each colour number a player can have, and those of the pointer's
/// marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerColours {
    players: [u8; COLOURS.len()],
    marker_red: u8,
    flash: [u8; FLASH.len()],
    pulse: [u8; PULSE.len()],
}

impl PlayerColours {
    /// The entries of `palette` nearest to red, green, blue and yellow, each a colour with
    /// 255 in its strong parts and 32 in the rest, and to the colours of the pointer's
    /// marker and of a turret's pulse. Nearest is by the sum of the squares of
    /// the three differences on the display's scale, and the first entry wins a tie.
    #[must_use]
    pub fn of(palette: &Palette) -> Self {
        let shown = palette.to_display();
        let nearest = |wanted: [u8; 3]| nearest(&shown, wanted.map(i32::from));
        Self {
            players: COLOURS.map(nearest),
            marker_red: nearest(MARKER_RED),
            flash: FLASH.map(nearest),
            pulse: PULSE.map(nearest),
        }
    }

    /// The entry of a colour of the pointer's marker, found as the players' are. G is the
    /// colour of colour number 1.
    #[must_use]
    pub fn marker(&self, colour: MarkerColour) -> Option<u8> {
        let green = self.players[1];
        match colour {
            MarkerColour::Green => Some(green),
            MarkerColour::Red => Some(self.marker_red),
            MarkerColour::Flash(index) => {
                let paler = FLASH_ORDER.get(usize::from(index))?;
                Some(paler.map_or(green, |paler| self.flash[paler]))
            }
        }
    }

    /// The entry of colour number `number`, or `None` above 3.
    #[must_use]
    pub fn entry(&self, number: u8) -> Option<u8> {
        self.players.get(usize::from(number)).copied()
    }

    /// The palette entry `colour` stands for in `world`: itself, the entry of its player's
    /// colour number, or the entry of a marker's or a pulse's colour. `None` for a player the
    /// level does not have or a colour number above 3.
    #[must_use]
    pub fn resolve(&self, world: &World, colour: TeamColour) -> Option<u8> {
        match colour {
            TeamColour::Entry(entry) => Some(entry),
            TeamColour::Player(player) => self.entry(world.colour_number(player)?),
            TeamColour::Marker(colour) => self.marker(colour),
            TeamColour::Pulse(place) => self.pulse.get(usize::from(place)).copied(),
        }
    }
}

#[cfg(test)]
mod tests {
    use tt_formats::Parse as _;

    use super::*;

    #[test]
    fn a_players_colour_is_the_nearest_entry_and_the_first_of_equals() {
        let mut bytes = vec![0; 768];
        let mut set =
            |entry: usize, colour: [u8; 3]| bytes[entry * 3..entry * 3 + 3].copy_from_slice(&colour);
        set(5, [63, 8, 8]);
        set(6, [63, 8, 8]);
        set(9, [8, 60, 9]);
        set(200, [10, 10, 63]);
        set(255, [63, 63, 0]);
        set(254, [63, 63, 63]);
        let colours = PlayerColours::of(&Palette::parse(&bytes).unwrap());
        assert_eq!(
            [0, 1, 2, 3, 4].map(|number| colours.entry(number)),
            [Some(5), Some(9), Some(200), Some(255), None]
        );
        assert_eq!(colours.pulse[8], 254, "the white at the top of the pulse");
        assert_eq!(colours.pulse[1], colours.pulse[15], "and the same way back down");
    }
}
