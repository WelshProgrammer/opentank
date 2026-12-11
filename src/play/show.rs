//! A level's frame put on the screen: the picture at the UI scale's size, the map view
//! zoomed out as far as the wheel took it, and the text and the panel over it.

use std::error::Error;

use tt_models::Surface;
use tt_platform::Scaling;
use tt_render::{Layout, Prompting, picture, zoom};
use tt_world::Name;
use tt_world::local::view::MapView;

use super::Loop;

/// What a zoomed frame is drawn on: the larger picture, the copy of the shown one that tells
/// what the panel and the text drew ([`zoom::marked`]), and the colours of a smooth shrink.
#[derive(Debug, Clone)]
pub(super) struct Zoomed {
    pub(super) surface: Surface,
    marked: Surface,
    pub(super) rgb: Vec<u8>,
}

impl Default for Zoomed {
    fn default() -> Self {
        Self {
            surface: Surface::new(0, 0),
            marked: Surface::new(0, 0),
            rgb: Vec::new(),
        }
    }
}

impl Loop<'_> {
    /// Draws the state on a cleared surface and shows it, changing nothing in the world: the
    /// world took what this frame sees as the last pass ended ([`Loop::observe`]). The first
    /// frame that leaves a polygon out or fills a list says so in the log.
    ///
    /// The map comes first, then the pop-ups, the clock, the score, the message box and the
    /// name under the pointer, and the panel or the map view's border last. The picture's
    /// size follows the UI scale ([`Loop::layout`]). Zoomed out, the map and its pop-ups are
    /// drawn the zoom times as large ([`Layout::zoomed`]) and shrunk, each pixel the nearest
    /// one or, with smooth scaling, the mean of those it covers.
    pub(super) fn show(&mut self) -> Result<(), Box<dyn Error>> {
        let layout = self.layout();
        if Layout::of(&self.surface) != layout {
            self.surface = layout.surface();
        }
        self.window
            .set_picture_size(u32::from(layout.width()), u32::from(layout.height()))?;
        let (view, panel) = (self.game.view.position(), self.panel.is_shown());
        let zoomed = layout.zoomed(self.zoom.quarters());
        let before = self.drawn;
        let mut surface = std::mem::replace(&mut self.surface, Surface::new(0, 0));
        if zoomed == layout {
            surface.clear(0);
            self.drawn = self.frame.draw(&mut surface, self.art, &self.game.world, view);
            self.overlay
                .draw_pop_ups(&mut surface, &self.game.world, layout.map_view(view, panel));
        } else {
            let mut larger = std::mem::replace(&mut self.zoomed.surface, Surface::new(0, 0));
            if Layout::of(&larger) != zoomed {
                larger = zoomed.surface();
            }
            larger.clear(0);
            self.drawn = self.frame.draw(&mut larger, self.art, &self.game.world, view);
            self.overlay
                .draw_pop_ups(&mut larger, &self.game.world, zoomed.map_view(view, panel));
            zoom::shrink_nearest(&larger, &mut surface);
            self.zoomed.surface = larger;
        }
        let smooth = zoomed != layout && self.window.scaling() == Scaling::Smooth;
        let over = (layout.map_view(view, panel), self.game.name);
        if smooth {
            zoom::shrink_smooth(&self.zoomed.surface, self.palette, layout, &mut self.zoomed.rgb);
            let mut marked = zoom::marked(&surface);
            self.draw_over(&mut marked, over);
            self.zoomed.marked = marked;
        }
        self.draw_over(&mut surface, over);
        self.surface = surface;
        if let (None, Some(refusal)) = (before.refusal, self.drawn.refusal) {
            tracing::warn!(
                "{} polygons left out, the first for: {refusal}",
                self.drawn.refused
            );
        }
        if self.drawn.filled && !before.filled {
            tracing::warn!("a polygon list is full; the faces it has no room for are left out");
        }
        picture::copy(&self.surface, &mut self.picture);
        if smooth {
            let Zoomed { marked, rgb, .. } = &mut self.zoomed;
            zoom::compose(&self.surface, marked, self.palette, rgb);
            self.window.show_rgb(rgb)?;
        } else {
            self.window.show(&self.picture, self.palette)?;
        }
        Ok(())
    }

    /// Draws what goes over the map at the picture's own scale onto `surface`: the text of
    /// the overlay in `map_view` with the object's `name` the frame shows, then the panel or
    /// the border.
    fn draw_over(&self, surface: &mut Surface, (map_view, name): (MapView, Option<Name>)) {
        self.overlay.draw_text(
            surface,
            &self.game.world,
            map_view,
            &self.game.messages,
            name,
            Prompting {
                paused: self.game.pause.is_paused(),
                quit: self.game.prompts.quit_shown(),
                play_again: self.game.prompts.play_again_shown(),
            },
        );
        self.panel.draw(surface);
    }

    /// The picture a level draws in the window's output as it is now, at the UI scale of
    /// the options, and the original's when SDL cannot say how large the output is.
    pub(super) fn layout(&self) -> Layout {
        let original = (u32::from(picture::WIDTH), u32::from(picture::HEIGHT));
        let output = self.window.output_size().unwrap_or(original);
        self.options.ui_scale.layout(output)
    }
}
