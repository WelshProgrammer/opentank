//! The game options' two sliders, the music's and the effects', taken from the sound options.
//! Here a volume moves in even steps of 5. The original's arrows step the knob by the track's
//! width over the knob's, and its three formulas for the volume disagree.

use crate::id;
use crate::options::VOLUME_STEP;
use crate::picture::button;
use crate::{FrontEnd, Request, draw};
use tt_formats::sound::FrontSound;

/// The music's slider and the effects'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slider {
    Music,
    Effects,
}

/// One of the four items of a slider, in the order of their ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SliderPart {
    Knob,
    Up,
    Down,
    Track,
}

impl SliderPart {
    const ALL: [Self; 4] = [Self::Knob, Self::Up, Self::Down, Self::Track];

    /// How far the part's id is above the knob's.
    pub(crate) fn offset(self) -> u16 {
        self as u16
    }
}

impl Slider {
    /// The slider whose four items `item` is among, and which of them it is.
    pub(crate) fn of(item: u16) -> Option<(Self, SliderPart)> {
        let (slider, first) = if id::MUSIC_SLIDER.contains(&item) {
            (Self::Music, *id::MUSIC_SLIDER.start())
        } else if id::EFFECTS_SLIDER.contains(&item) {
            (Self::Effects, *id::EFFECTS_SLIDER.start())
        } else {
            return None;
        };
        let part = SliderPart::ALL.get(usize::from(item - first))?;
        Some((slider, *part))
    }

    /// The id of `part` of the slider.
    pub(crate) fn id(self, part: SliderPart) -> u16 {
        let first = match self {
            Self::Music => id::MUSIC_SLIDER.start(),
            Self::Effects => id::EFFECTS_SLIDER.start(),
        };
        first + part.offset()
    }

    pub(crate) fn index(self) -> usize {
        match self {
            Self::Music => 0,
            Self::Effects => 1,
        }
    }
}

/// The volume a slider's knob shows at its left end and at its right.
const QUIETEST: u8 = 0;
const LOUDEST: u8 = 100;

/// The knob's x for volume `v` on a track from `tx` that leaves `span` pixels for the knob
/// to move in: `tx + round(span × v / 100)`.
fn knob_x(tx: i32, span: i32, v: u8) -> i32 {
    tx + (span * i32::from(v) + 50) / 100
}

/// The volume, a whole multiple of the step from 0 to 100, nearest the knob's left edge at
/// `offset` pixels into a `span` it moves in.
fn volume_at(offset: i32, span: i32) -> u8 {
    if span <= 0 {
        return QUIETEST;
    }
    let steps = i32::from(LOUDEST / VOLUME_STEP);
    let step = (offset.clamp(0, span) * steps * 2 + span) / (2 * span);
    u8::try_from(step).map_or(LOUDEST, |step| step * VOLUME_STEP)
}

impl FrontEnd<'_> {
    /// The knob's index and the track's of `slider`, when the screen has both.
    fn slider_parts(&self, slider: Slider) -> Option<(usize, usize)> {
        let knob = self.find(slider.id(SliderPart::Knob))?;
        let track = self.find(slider.id(SliderPart::Track))?;
        Some((knob, track))
    }

    /// The sliders set up as the screen is entered: each knob put at its volume, drawn,
    /// and the volume applied. The game options a level opens apply nothing:
    /// the volumes are the level's already, and applying the music's would set the music
    /// playing under the level to half of it.
    pub(crate) fn set_up_sliders(&mut self) {
        for slider in [Slider::Music, Slider::Effects] {
            self.place_knob(slider);
            self.draw_slider(slider);
            if !self.options_only {
                self.apply_volume(slider);
            }
        }
    }

    /// Draws both sliders again, as drawing the screen leaves them out.
    pub(crate) fn draw_sliders(&mut self) {
        for slider in [Slider::Music, Slider::Effects] {
            self.draw_slider(slider);
        }
    }

    /// The knob of `slider` put at its volume.
    fn place_knob(&mut self, slider: Slider) {
        let Some((kx, kw, tx, tw)) = self.measures(slider) else {
            return;
        };
        let x = knob_x(tx, tw - kw, self.volumes[slider.index()]);
        if let Some((knob, _)) = self.slider_parts(slider) {
            self.items[knob].place.x = u16::try_from(x).unwrap_or(u16::try_from(kx).unwrap_or(0));
        }
    }

    fn apply_volume(&mut self, slider: Slider) {
        let v = self.volumes[slider.index()];
        self.requests.push(match slider {
            Slider::Music => Request::MusicVolume(v),
            Slider::Effects => Request::EffectsVolume(v),
        });
    }

    /// Draws `slider`'s track and knob at rest on the drawing surface, colour 0 left out, and
    /// copies the track's box to the screen.
    fn draw_slider(&mut self, slider: Slider) {
        let Some((knob, track)) = self.slider_parts(slider) else {
            return;
        };
        let on_surface = |place: tt_formats::panel::Place| {
            (
                (
                    i32::from(place.x) + draw::ORIGIN.0,
                    i32::from(place.y) + draw::ORIGIN.1,
                ),
                (usize::from(place.w), usize::from(place.h)),
            )
        };
        for index in [track, knob] {
            let item = &self.items[index];
            let (at, size) = on_surface(item.place);
            if let Some(pixels) = item.picture(button::NORMAL) {
                draw::copy_onto(&mut self.surface, draw::SURFACE, at, size, pixels, true);
            }
        }
        let place = self.items[track].place;
        let (at, size) = on_surface(place);
        let area = draw::save_from(&self.surface, draw::SURFACE, at, size);
        draw::put(&mut self.picture, place, &area, (false, None));
    }

    /// The knob's x and width and the track's x and width for `slider`.
    fn measures(&self, slider: Slider) -> Option<(i32, i32, i32, i32)> {
        let (knob, track) = self.slider_parts(slider)?;
        let (knob, track) = (self.items[knob].place, self.items[track].place);
        Some((
            i32::from(knob.x),
            i32::from(knob.w),
            i32::from(track.x),
            i32::from(track.w),
        ))
    }

    /// `slider` takes `volume`: the knob moves to it, the slider is drawn and the volume
    /// applied, with the press sound for the effects when `sounded`.
    fn set_volume(&mut self, slider: Slider, volume: u8, sounded: bool) {
        self.volumes[slider.index()] = volume;
        self.place_knob(slider);
        self.draw_slider(slider);
        if sounded && slider == Slider::Effects {
            self.requests.push(Request::Sound(FrontSound::Press));
        }
        self.apply_volume(slider);
    }

    /// The up arrow, and Right: the volume gains 5, held at 100. The effects' plays the
    /// press sound, as the original's does.
    pub(crate) fn slider_up(&mut self, slider: Slider) {
        let volume = self.volumes[slider.index()]
            .saturating_add(VOLUME_STEP)
            .min(LOUDEST);
        self.set_volume(slider, volume, true);
    }

    /// The down arrow, and Left: the volume loses 5, held at 0.
    pub(crate) fn slider_down(&mut self, slider: Slider) {
        let volume = self.volumes[slider.index()].saturating_sub(VOLUME_STEP);
        self.set_volume(slider, volume, true);
    }

    /// The volume nearest the knob with its middle on the pointer.
    fn pointed_volume(&self, slider: Slider) -> Option<u8> {
        let (_, kw, tx, tw) = self.measures(slider)?;
        Some(volume_at(self.pointer.0 - (kw >> 1) - tx, tw - kw))
    }

    /// A click on the track: the volume nearest the pointer.
    pub(crate) fn slider_click(&mut self, slider: Slider) {
        if let Some(volume) = self.pointed_volume(slider) {
            self.set_volume(slider, volume, true);
        }
    }

    /// The knob dragged: the volume nearest the pointer, when it changes, with no sound.
    pub(crate) fn slider_drag(&mut self, slider: Slider) {
        let Some(volume) = self.pointed_volume(slider) else {
            return;
        };
        if volume != self.volumes[slider.index()] {
            self.set_volume(slider, volume, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_knob_stands_for_its_volume_and_a_place_for_the_nearest_step() {
        assert_eq!(knob_x(186, 208, 0), 186);
        assert_eq!(knob_x(186, 208, 75), 342);
        assert_eq!(knob_x(186, 208, 100), 394);
        assert_eq!(volume_at(156, 208), 75);
        assert_eq!(volume_at(150, 208), 70);
        assert_eq!(volume_at(-40, 208), 0);
        assert_eq!(volume_at(500, 208), 100);
        assert_eq!(volume_at(3, 0), 0);
    }
}
