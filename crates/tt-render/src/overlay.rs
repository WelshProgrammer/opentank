//! What is drawn over the map once the polygon lists are (step 4 of a frame): the score
//! pop-ups, the clock and the score, the message box and the name of the object under the
//! pointer, from the three sheets of explosion frames and in the messages, hud and typing
//! fonts.

use tt_formats::clock::ClockTime;
use tt_formats::era::Era;
use tt_formats::font;
use tt_formats::kali::{Chunk, FrontEndBitmap, ItemError, Language, Pack};
use tt_formats::text::{self, NameList, StringTable, TextItem};
use tt_map::ScreenPoint;
use tt_models::Surface;
use tt_world::local::view::MapView;
use tt_world::{Explosion, LOCAL_PLAYER, Name, PopUp, World};

use crate::messages::{Line, Messages};
use crate::picture;
use crate::text::{Cursor, Fonts, GameFont, put_row, units};

/// The width and height of a sheet of explosion frames.
const SHEET_WIDTH: usize = 640;
const SHEET_HEIGHT: usize = 480;

/// Where the clock and the score start, from the top left of the picture.
const CLOCK_AT: (i32, i32) = (180, 440);
const SCORE_AT: (i32, i32) = (400, 440);

/// Where the name of the object under the pointer starts, from the top left of the picture.
const NAME_AT: (i32, i32) = (180, 420);

/// The message box's place from the top left of the picture: its origin is this far in
/// along both axes, and 160 more across with the panel shown, and its room ends this far
/// from the picture's right edge and at this bottom.
const MESSAGES_IN: i32 = 10;
const MESSAGES_PANEL: i32 = 160;
const MESSAGES_RIGHT: i32 = 10;
const MESSAGES_BOTTOM: i32 = 250;

/// The cursor drawn after the character being typed.
const TYPING_CURSOR: u16 = b'_' as u16;

/// The strings of the in-game status text, by their number in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusText {
    /// "PAUSE" (string 0).
    Pause = 0,
    /// "YOU WIN" (string 1).
    YouWin = 1,
    /// "YOU LOSE" (string 2).
    YouLose = 2,
    /// "LOADING" (string 3). Nothing draws it.
    #[allow(dead_code, reason = "the string is named though nothing draws it")]
    Loading = 3,
    /// "Quit Level? Y/N" (string 4).
    QuitLevel = 4,
    /// "Play Again? Y/N" (string 5).
    PlayAgain = 5,
}

/// The right and bottom of the map view, from the top left of the picture: its last column
/// and row, 639 and 479 in the original's.
fn edges(view: MapView) -> (i32, i32) {
    (i32::from(view.picture.0) - 1, i32::from(view.picture.1) - 1)
}

/// `at`, from the top left of the original's picture, as far from the bottom of the picture
/// of `view`.
fn from_bottom(at: (i32, i32), view: MapView) -> (i32, i32) {
    let lower = i32::from(view.picture.1) - i32::from(MapView::ORIGINAL.1);
    (at.0, at.1 + lower)
}

/// Why what is drawn over the map could not be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// An item the pack does not hold.
    #[error("item {item} of chunk {chunk:?} is missing")]
    Missing {
        /// The chunk.
        chunk: Chunk,
        /// The item.
        item: usize,
    },
    /// A font that does not read.
    #[error(transparent)]
    Font(#[from] font::Error),
    /// The in-game status text does not read.
    #[error(transparent)]
    Status(#[from] ItemError<text::Error>),
    /// A list of names does not read.
    #[error(transparent)]
    Names(#[from] ItemError<text::NamesError>),
    /// A sheet of explosion frames of the wrong size.
    #[error("item {item} of chunk 35 is {len} bytes long; a sheet of explosions is 307,200")]
    Sheet {
        /// The item.
        item: usize,
        /// Its length.
        len: usize,
    },
}

/// The prompts the level loop has up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Prompting {
    /// Whether the game is paused.
    pub paused: bool,
    /// Whether "Quit Level? Y/N" is up.
    pub quit: bool,
    /// Whether "Play Again? Y/N" is up.
    pub play_again: bool,
}

/// The fonts drawn over the map and the explosion frames of the score pop-ups.
#[derive(Debug, Clone)]
pub struct Overlay<'a> {
    fonts: Fonts<'a>,
    sheets: [&'a [u8]; 3],
    /// The in-game status text.
    status: Vec<Vec<u16>>,
    /// The names of objects: the shared list and each era's weapon names.
    names: Names,
}

/// The lists of names the level's set-up builds from items 42 to 46, each item
/// loaded and made a table.
#[derive(Debug, Clone, Default)]
struct Names {
    shared: Vec<Vec<u16>>,
    weapons: [Vec<Vec<u16>>; 4],
}

impl Names {
    /// Reads the lists of language 3.
    fn read(pack: &Pack<'_>) -> Result<Self, ItemError<text::NamesError>> {
        let list = |item: TextItem| -> Result<Vec<Vec<u16>>, ItemError<text::NamesError>> {
            let list: NameList = pack.parse_item(Language::UsEnglish.chunk(), item.index())?;
            Ok(list.names.iter().map(|name| units(name)).collect())
        };
        let [stone, medieval, modern, future] = Era::ALL.map(|era| list(TextItem::WeaponNames(era)));
        Ok(Self {
            shared: list(TextItem::SharedNames)?,
            weapons: [stone?, medieval?, modern?, future?],
        })
    }

    /// The text of `name`, empty for an entry the list does not hold.
    fn text(&self, name: Name) -> &[u16] {
        let entry = match name {
            Name::Shared(index) => self.shared.get(usize::from(index)),
            Name::Weapon { era, index } => self
                .weapons
                .get(usize::from(era))
                .and_then(|list| list.get(usize::from(index))),
        };
        entry.map_or(&[], Vec::as_slice)
    }
}

impl<'a> Overlay<'a> {
    /// Reads the messages, hud, banner and typing fonts, the three sheets of explosions, and
    /// the status text of US English and its lists of names from `pack`.
    ///
    /// # Errors
    ///
    /// [`Error`] when an item is missing, a font, the status text or a list of names does
    /// not read or a sheet is not 640 by 480 bytes.
    pub fn read(pack: &Pack<'a>) -> Result<Self, Error> {
        let item = |chunk: Chunk, item: usize| pack.item(chunk, item).ok_or(Error::Missing { chunk, item });
        let sheet = |bitmap: FrontEndBitmap| {
            let at = bitmap.index();
            let pixels = item(Chunk::FrontEndBitmaps, at)?;
            if pixels.len() == SHEET_WIDTH * SHEET_HEIGHT {
                Ok(pixels)
            } else {
                Err(Error::Sheet {
                    item: at,
                    len: pixels.len(),
                })
            }
        };
        let status: StringTable = pack.parse_item(Language::UsEnglish.chunk(), TextItem::Status.index())?;
        Ok(Self {
            fonts: Fonts::read(pack)?,
            sheets: [
                sheet(FrontEndBitmap::SmallExplosions)?,
                sheet(FrontEndBitmap::MediumExplosions)?,
                sheet(FrontEndBitmap::LargeExplosions)?,
            ],
            status: status.strings.iter().map(|text| units(text)).collect(),
            names: Names::read(pack)?,
        })
    }

    /// Draws what goes over the map onto `surface`, in the order of step 4 of a frame: the
    /// score pop-ups of `world` the view at `view` shows, the lines of `messages`, the clock
    /// and the score, the object's `name`, the `prompts` that are up, and last the end of the
    /// game.
    ///
    /// A pop-up is drawn with its top left on the screen position of the map point under it,
    /// x and z rounded toward 0, when [`MapView::test`] takes the point and the frame ends
    /// left of column 639 and above row 479 of the picture. Its bytes of 0 are left out. Its
    /// points follow in the hud font, centred across the frame with their top at its middle,
    /// the halves rounded down. A coordinate of the points' place outside the 639 columns and
    /// 479 rows becomes 0. A pop-up off the map is not drawn.
    ///
    /// The clock, as hours, minutes and seconds of 20 steps with two figures or more each,
    /// goes at (180, 440) and the score at (400, 440), both in the hud font from the picture's
    /// top left. The name goes at (180, 420), without the carriage returns and other units the
    /// game's parser leaves on the end of each name. With cheat mode on, which the original
    /// does not have, its line ([`tt_world::cheat_mode::CheatMode::line`]) goes one hud line
    /// above the name.
    ///
    /// The prompts are centred in the map view: "PAUSE" in the banner font, then "Quit Level?
    /// Y/N" while the level has no winner and "Play Again? Y/N", both in the hud font. The end
    /// of the game shows "YOU WIN" when the keyboard player wins and "YOU LOSE" otherwise, in
    /// the banner font, from the step a winner is declared until a lost level's count runs
    /// out.
    ///
    /// With the panel shown the pop-ups' view test narrows, the message box moves 160 pixels
    /// right, and the prompts and the end are centred in the narrower map view. In a picture
    /// larger than the original's, the clock, the score and the name keep their distance from
    /// its bottom, the message box's room ends 10 short of its right edge, and 639 and 479
    /// become its last column and row.
    pub fn draw(
        &self,
        surface: &mut Surface,
        world: &World,
        view: MapView,
        messages: &Messages,
        name: Option<Name>,
        prompts: Prompting,
    ) {
        self.draw_pop_ups(surface, world, view);
        self.draw_text(surface, world, view, messages, name, prompts);
    }

    /// Draws the score pop-ups of [`Overlay::draw`] alone: on a zoomed map view they go on
    /// the larger picture the map is drawn in, with that picture's `view`.
    pub fn draw_pop_ups(&self, surface: &mut Surface, world: &World, view: MapView) {
        for pop_up in world.pop_ups() {
            self.draw_pop_up(surface, world, view, pop_up);
        }
    }

    /// Draws all of [`Overlay::draw`] but the score pop-ups.
    pub fn draw_text(
        &self,
        surface: &mut Surface,
        world: &World,
        view: MapView,
        messages: &Messages,
        name: Option<Name>,
        prompts: Prompting,
    ) {
        self.draw_messages(surface, messages, view);
        let mut cursor = Cursor::new(corner(), edges(view));
        let (clock, _) = world.script().clock();
        cursor.move_to(from_bottom(CLOCK_AT, view));
        self.fonts
            .write(surface, &mut cursor, GameFont::Hud, &units(&clock_text(clock)));
        cursor.move_to(from_bottom(SCORE_AT, view));
        self.fonts.write(
            surface,
            &mut cursor,
            GameFont::Hud,
            &units(&world.score().to_string()),
        );
        if let Some(name) = name {
            self.draw_name(surface, name, view);
        }
        if let Some(line) = world.cheat_mode().line() {
            self.draw_cheat(surface, &line, view);
        }
        let script = world.script();
        let lost_and_over = script
            .ending()
            .is_some_and(|ending| ending.over && ending.winner != LOCAL_PLAYER);
        if prompts.paused {
            self.prompt(surface, view, GameFont::Banner, StatusText::Pause);
        }
        if prompts.quit && script.winner().is_none() {
            self.prompt(surface, view, GameFont::Hud, StatusText::QuitLevel);
        }
        if prompts.play_again {
            self.prompt(surface, view, GameFont::Hud, StatusText::PlayAgain);
        }
        if let Some(winner) = script.winner().filter(|_| !lost_and_over) {
            let won = winner == LOCAL_PLAYER;
            self.draw_end(
                surface,
                view,
                if won {
                    StatusText::YouWin
                } else {
                    StatusText::YouLose
                },
            );
        }
    }

    /// The cursor of the prompts and the end of the game: from the map view's top left on
    /// the surface to surface column 639 and row 479, which leaves room for 583 by 435
    /// without the panel.
    fn in_view(view: MapView) -> Cursor {
        let origin = corner();
        let at = (
            origin.0 + i32::from(view.left()),
            origin.1 + i32::from(view.top()),
        );
        Cursor::new(at, edges(view))
    }

    /// Draws `name` in the hud font at (180, 420) from the map view's corner.
    fn draw_name(&self, surface: &mut Surface, name: Name, view: MapView) {
        let mut cursor = Cursor::new(corner(), edges(view));
        cursor.move_to(from_bottom(NAME_AT, view));
        self.fonts
            .write(surface, &mut cursor, GameFont::Hud, self.names.text(name));
    }

    /// Draws cheat mode's `line` in the hud font a line above the name's place.
    fn draw_cheat(&self, surface: &mut Surface, line: &str, view: MapView) {
        let mut cursor = Cursor::new(corner(), edges(view));
        let above = (NAME_AT.0, NAME_AT.1 - self.fonts.line_height(GameFont::Hud));
        cursor.move_to(from_bottom(above, view));
        self.fonts
            .write(surface, &mut cursor, GameFont::Hud, &units(line));
    }

    fn string(&self, text: StatusText) -> &[u16] {
        self.status.get(text as usize).map_or(&[], Vec::as_slice)
    }

    /// Draws `status` in font `font` centred in the map view, the halves rounded down.
    fn prompt(&self, surface: &mut Surface, view: MapView, font: GameFont, status: StatusText) {
        let text = self.string(status);
        let width = i32::from(self.fonts.width(font, text));
        let height = self.fonts.line_height(font);
        let mut cursor = Self::in_view(view);
        let (view_width, view_height) = (i32::from(view.width()), i32::from(view.height()));
        cursor.move_to(((view_width - width) >> 1, (view_height - height) >> 1));
        self.fonts.write(surface, &mut cursor, font, text);
    }

    /// Draws `status` in the banner font centred in the map view, the halves of its width and
    /// height rounded down. A text as wide as the room or wider goes on two lines, each
    /// centred the same way: the characters before the first space, then those after it a
    /// line lower.
    fn draw_end(&self, surface: &mut Surface, view: MapView, status: StatusText) {
        let font = GameFont::Banner;
        let text = self.string(status);
        let height = self.fonts.line_height(font);
        let mut cursor = Self::in_view(view);
        let (view_width, view_height) = (i32::from(view.width()), i32::from(view.height()));
        let mut centred = |cursor: &mut Cursor, part: &[u16], down: i32| {
            let half = i32::from(self.fonts.width(font, part) >> 1);
            cursor.move_to((view_width / 2 - half, view_height / 2 - (height >> 1) + down));
            self.fonts.write(surface, cursor, font, part);
        };
        if i32::from(self.fonts.width(font, text)) < cursor.room.0 {
            centred(&mut cursor, text, 0);
        } else {
            let space = text.iter().position(|character| *character == u16::from(b' '));
            let (first, rest) = space.map_or((text, &[][..]), |at| (&text[..at], &text[at + 1..]));
            centred(&mut cursor, first, 0);
            centred(&mut cursor, rest, height);
        }
    }

    fn draw_pop_up(&self, surface: &mut Surface, world: &World, view: MapView, pop_up: &PopUp) {
        let point = |at: tt_formats::Fixed| usize::try_from(at.0 / tt_formats::Fixed::ONE.0).ok();
        let map = world.map();
        let (Some(x), Some(z)) = (point(pop_up.at.0), point(pop_up.at.1)) else {
            return;
        };
        if x >= usize::from(map.width()) || z >= usize::from(map.height()) {
            return;
        }
        let Some((left, top)) = placed(map.record(x, z).screen(), view, pop_up.explosion.side()) else {
            return;
        };
        self.draw_explosion(surface, (pop_up, view), (left, top));
    }

    /// The frame of `pop_up` with its top left at the surface pixel (`left`, `top`), and
    /// its points over it.
    fn draw_explosion(
        &self,
        surface: &mut Surface,
        (pop_up, view): (&PopUp, MapView),
        (left, top): (i32, i32),
    ) {
        let sheet = self.sheets[match pop_up.explosion {
            Explosion::Small => 0,
            Explosion::Medium => 1,
            Explosion::Large => 2,
        }];
        let (fx, fy) = pop_up.explosion.frame_at(pop_up.frame);
        let side = usize::from(pop_up.explosion.side());
        let rows = sheet
            .as_chunks::<SHEET_WIDTH>()
            .0
            .iter()
            .skip(usize::from(fy))
            .take(side)
            .map(|row| {
                row.get(usize::from(fx)..usize::from(fx) + side)
                    .unwrap_or_default()
            });
        for (row, pixels) in (top..).zip(rows) {
            put_row(surface, (left, row), pixels);
        }
        let origin = corner();
        let (right, bottom) = edges(view);
        let mut cursor = Cursor::new(origin, (origin.0 + right, origin.1 + bottom));
        let text = units(&pop_up.points.to_string());
        let half = |value: u16| i32::from(value >> 1);
        let side = pop_up.explosion.side();
        cursor.move_to((
            left - origin.0 - half(self.fonts.width(GameFont::Hud, &text)) + half(side),
            top - origin.1 + half(side),
        ));
        self.fonts.write(surface, &mut cursor, GameFont::Hud, &text);
    }

    /// Draws the lines of the message box as the last pass of `messages` left them, from a
    /// cursor 10 pixels in from the top left of the map view. In the original's picture the
    /// room is 620 by 240 pixels, or 460 by 240 from 160 pixels further right with the panel
    /// shown, and a wider `view` widens it. A line done is drawn whole in the messages font.
    /// The line being typed shows its first characters in the messages font, then the next one
    /// and `_` in the typing font. Each line is followed by a new line of the messages font's
    /// height unless its last text was broken.
    fn draw_messages(&self, surface: &mut Surface, messages: &Messages, view: MapView) {
        let origin = corner();
        let left = MESSAGES_IN + if view.panel { MESSAGES_PANEL } else { 0 };
        let left_top = (origin.0 + left, origin.1 + MESSAGES_IN);
        let right = i32::from(view.picture.0) - MESSAGES_RIGHT;
        let mut cursor = Cursor::new(left_top, (origin.0 + right, origin.1 + MESSAGES_BOTTOM));
        for line in messages.drawn() {
            match line {
                Line::Whole(text) => self.fonts.write(surface, &mut cursor, GameFont::Messages, text),
                Line::Typing { typed, next } => {
                    self.fonts.write(surface, &mut cursor, GameFont::Messages, typed);
                    if let Some(next) = next {
                        self.fonts
                            .write(surface, &mut cursor, GameFont::Typing, &[*next, TYPING_CURSOR]);
                    }
                }
            }
            if !cursor.wrapped {
                cursor.new_line(self.fonts.line_height(GameFont::Messages));
            }
        }
    }
}

/// The top left of the map view on the surface, which the text of the clock, the score and
/// the pop-ups is placed from.
fn corner() -> (i32, i32) {
    (i32::from(picture::LEFT), i32::from(picture::TOP))
}

/// The surface pixel of the top left of a pop-up frame `side` pixels square on a map point
/// at `screen`, seen from `view`, or `None` when it is not drawn. It is drawn when
/// [`MapView::test`] takes the point and the frame ends left of column 639 and above row 479
/// of the picture.
fn placed(screen: ScreenPoint, view: MapView, side: u16) -> Option<(i32, i32)> {
    let (accepted, (sx, sy)) = view.test(screen);
    let (p, q) = (sx + i32::from(view.left()), sy + i32::from(view.top()));
    let side = i32::from(side);
    let (right, bottom) = edges(view);
    let shown = accepted && p + side < right && q + side < bottom;
    shown.then(|| (p + i32::from(picture::LEFT), q + i32::from(picture::TOP)))
}

/// The clock text of the triggers' clock `steps`: hours, minutes and seconds of
/// 20 steps, the steps taken as unsigned, each in decimal with a 0 in front of one below
/// 10, joined by colons.
fn clock_text(steps: i32) -> String {
    let (hours, minutes, seconds) = ClockTime(steps).hms();
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

#[cfg(test)]
mod tests;
