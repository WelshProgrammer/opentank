//! The liquids of a level: the pieces the water loader makes of each system's first pool,
//! and their animation.

mod ground;
mod pieces;
pub mod record;
#[cfg(test)]
mod tests;
mod waves;

use tt_formats::Fixed;
use tt_formats::level::{Pool as PoolRecord, Water};
use tt_formats::liquid::Liquid;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;
use tt_formats::waves::{WavePreset, WavePresets};

pub(crate) use ground::mark_ground;
pub use pieces::{Corner, Piece, Shape};
pub use waves::WaveTable;

/// Pixels across for each map point along x: half the width of a square.
const ACROSS_STEP: i32 = 24;

/// Rows down for each map point along x or z.
const DOWN_STEP: i32 = ACROSS_STEP / 2;

/// Rows up for each level of height.
const LEVEL_STEP: i32 = 6;

/// Rows between a point at height 0 and the top of the map's plane.
const HEIGHT_ROWS: i32 = 186;

/// The stage a pool starts at, and the most a stage can be.
const FIRST_STAGE: u8 = 8;

/// The texture frames of the first row of a liquid's strip, 2 to 7, end before this one, and
/// the step passes over it and the next.
const FIRST_ROW_END: u8 = 8;

/// The frame the step goes to from [`FIRST_ROW_END`].
const SECOND_ROW_START: u8 = 10;

/// One past the last frame, 15.
const FRAMES_END: u8 = 16;

/// The frame the step goes to from [`FRAMES_END`], and the one a pool starts at.
const FIRST_FRAME: u8 = 2;

/// The frame quicksand starts at and is put back to when it comes to rest.
const QUICKSAND_FRAME: u8 = 15;

/// A frame rate and a frame wait that stop the frames.
const STOPPED: u8 = 255;

/// The preset a pool starts with, which the first step replaces before any draw
/// reads it.
const FIRST_PRESET: u8 = 11;

/// The frame rate of quicksand at each stage, 0 to 8, from the stage tables the original fills.
/// For the other types the preset is the stage and the tables hold 0.
const QUICKSAND_RATES: [u8; FIRST_STAGE as usize + 1] = [STOPPED, 20, 15, 10, 5, 3, 2, 1, 0];

/// What is added to a stage of quicksand above 0 to give its preset: stages 1 to 8 give
/// presets 3 to 10.
const QUICKSAND_PRESET_STEP: u8 = 2;

/// The shade row of every pool.
const SHADE_ROW: u8 = 24;

/// A map point's place in a liquid, as the water loader writes it into the point's record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Wet {
    /// The system, counted from 0 in the order of the level's file.
    pub system: u8,
    /// The level of the system's pool, in the units of the height map.
    pub level: u8,
    /// Whether the point is on the pool's edge list, where the original stores the level
    /// negated.
    pub on_edge: bool,
    /// What the system holds.
    pub liquid: Liquid,
}

/// The pool a system shows: the first of its chain, which the level starts with and keeps
/// to its end: nothing that runs after the load changes a system's present pool.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Pool {
    liquid: Liquid,
    level: u8,
    pixel: (i32, i32),
    reach: (i32, i32),
    pieces: Vec<Piece>,
    frame: u8,
    frame_rate: u8,
    frame_wait: u8,
    stage: u8,
    stage_wait: u8,
    preset: u8,
    shut_out: u8,
}

impl Pool {
    /// The pool of `record` as the loader leaves it on a map `side` points along a side, with
    /// the drawing values the loader sets.
    fn new(record: &PoolRecord, side: u8) -> Self {
        let bounds = record.bounds;
        let [x0, x1, z0, z1] = [bounds.min_x, bounds.max_x, bounds.min_y, bounds.max_y].map(i32::from);
        let across = DOWN_STEP * ((x1 - x0) + (z1 - z0));
        let quicksand = record.liquid == Liquid::Quicksand;
        Self {
            liquid: record.liquid,
            level: record.level,
            pixel: (
                DOWN_STEP * (x0 + x1) - DOWN_STEP * (z0 + z1) + ACROSS_STEP * (i32::from(side) - 1),
                LEVEL_STEP * (x0 + x1 + z0 + z1) + HEIGHT_ROWS - LEVEL_STEP * i32::from(record.level),
            ),
            reach: (across, across / 2),
            pieces: pieces::of(record),
            frame: if quicksand { QUICKSAND_FRAME } else { FIRST_FRAME },
            frame_rate: if quicksand { STOPPED } else { 0 },
            frame_wait: 0,
            stage: if quicksand { 0 } else { FIRST_STAGE },
            stage_wait: 0,
            preset: if quicksand { 0 } else { FIRST_PRESET },
            shut_out: 0,
        }
    }

    /// How many steps a stage of `liquid` lasts before the next begins.
    const fn stage_steps(liquid: Liquid) -> u8 {
        match liquid {
            Liquid::Lava | Liquid::Acid | Liquid::Oil | Liquid::Quicksand => 100,
            Liquid::Water => 20,
            Liquid::Mud | Liquid::Slime => 80,
        }
    }

    /// Puts the pool at `stage` with the wave preset and the frame rate of the stage:
    /// the stage's number and 0, or for quicksand preset 0 at stage 0 and the stage plus 2
    /// above, and a rate of its own, a stopped rate also putting the frame back to 15.
    fn enter_stage(&mut self, stage: u8) {
        self.stage = stage;
        if self.liquid == Liquid::Quicksand {
            self.preset = match stage {
                0 => 0,
                stage => stage + QUICKSAND_PRESET_STEP,
            };
            self.frame_rate = QUICKSAND_RATES[usize::from(stage.min(FIRST_STAGE))];
            if self.frame_rate == STOPPED {
                self.frame = QUICKSAND_FRAME;
            }
        } else {
            self.preset = stage;
            self.frame_rate = 0;
        }
    }

    /// Raises the stage by `by`, to 8 at most: the pool enters the stage, its
    /// frame wait becomes its frame rate and its stage wait the steps a stage lasts.
    fn raise(&mut self, by: u8) {
        self.enter_stage(self.stage.saturating_add(by).min(FIRST_STAGE));
        self.frame_wait = self.frame_rate;
        self.stage_wait = Self::stage_steps(self.liquid);
    }

    /// One step of the pool's stage and then of its texture frame.
    fn step(&mut self) {
        if self.stage_wait > 0 {
            self.stage_wait -= 1;
        } else if self.stage > 0 {
            self.stage_wait = Self::stage_steps(self.liquid);
            self.enter_stage(self.stage - 1);
        }
        if self.frame_wait == STOPPED {
            return;
        }
        if self.frame_wait > 0 {
            self.frame_wait -= 1;
            return;
        }
        self.frame = match self.frame.wrapping_add(1) {
            FIRST_ROW_END => SECOND_ROW_START,
            FRAMES_END => FIRST_FRAME,
            frame => frame,
        };
        self.frame_wait = self.frame_rate;
    }

    /// What the pool holds.
    #[must_use]
    pub fn liquid(&self) -> Liquid {
        self.liquid
    }

    /// The level of the surface, in the units of the height map.
    #[must_use]
    pub fn level(&self) -> u8 {
        self.level
    }

    /// The pixel of the map's plane that shows the middle of the pool's box at its level.
    #[must_use]
    pub fn pixel(&self) -> (i32, i32) {
        self.pixel
    }

    /// How far the pool's box reaches from [`Pool::pixel`], across and down, in pixels.
    #[must_use]
    pub fn reach(&self) -> (i32, i32) {
        self.reach
    }

    /// The drawn pieces, row by row of the map with z rising, and x rising within a row.
    #[must_use]
    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// The texture frame shown: 2 to 7 on the first row of the liquid's strip and 10 to 15
    /// on the second. At 32 texels a frame, kept to 8 bits, the drawing reads only columns
    /// 64 to 255 of the strip.
    #[must_use]
    pub fn frame(&self) -> u8 {
        self.frame
    }

    /// The players shut out of the pool, one bit each: bit p shuts player p out of the pool's
    /// squares where its liquid does that by player, as the original tests it.
    #[must_use]
    pub fn shut_out(&self) -> u8 {
        self.shut_out
    }

    /// The stage of the waves, which falls from 8 to 0 as they die away.
    #[must_use]
    pub fn stage(&self) -> u8 {
        self.stage
    }

    /// The number of the wave preset the pool's corners take their heights from.
    #[must_use]
    pub fn preset(&self) -> u8 {
        self.preset
    }

    /// The row of the shade array the pool is drawn through.
    #[must_use]
    pub fn shade_row(&self) -> u8 {
        SHADE_ROW
    }
}

/// The liquids of a level in play.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Liquids {
    pools: Vec<Pool>,
    presets: [WavePreset; WavePresets::COUNT],
    heights: [WaveTable; WavePresets::COUNT],
    side: u8,
    wet: Vec<Option<Wet>>,
}

impl Liquids {
    /// The liquids of `water` on a map `side` points along a side, as the water loader
    /// leaves them: the first pool of every system with its pieces, each at the start of
    /// its animation, and the wave presets at the angles of their text. A system with no
    /// pool gives none. The points start dry, and the points of each first pool's lists
    /// take its level and its system.
    #[must_use]
    pub fn new(water: &Water, side: u8, presets: &WavePresets, trig: &TrigTable) -> Self {
        let firsts = || water.systems.iter().filter_map(|system| system.first());
        let mut wet = vec![None; usize::from(side) * usize::from(side)];
        for (system, pool) in (0..=u8::MAX).zip(firsts()) {
            let lists = [(&pool.cells, false), (&pool.edges, true)];
            for (list, on_edge) in lists {
                for point in list {
                    let at = usize::from(point.x) * usize::from(side) + usize::from(point.y);
                    if point.x < u16::from(side)
                        && point.y < u16::from(side)
                        && let Some(entry) = wet.get_mut(at)
                    {
                        *entry = Some(Wet {
                            system,
                            level: pool.level,
                            on_edge,
                            liquid: pool.liquid,
                        });
                    }
                }
            }
        }
        Self {
            pools: firsts().map(|pool| Pool::new(pool, side)).collect(),
            presets: *presets.presets(),
            heights: presets
                .presets()
                .each_ref()
                .map(|preset| WaveTable::new(preset, trig)),
            side,
            wet,
        }
    }

    /// The pool each system shows, in the order of the systems.
    #[must_use]
    pub fn pools(&self) -> &[Pool] {
        &self.pools
    }

    /// The map points that lie in or on the edge of a liquid, with what they hold.
    pub fn wet_points(&self) -> impl Iterator<Item = ((u8, u8), Wet)> + '_ {
        let side = usize::from(self.side);
        self.wet.iter().enumerate().filter_map(move |(at, wet)| {
            let (x, z) = (u8::try_from(at / side).ok()?, u8::try_from(at % side).ok()?);
            wet.map(|wet| ((x, z), wet))
        })
    }

    /// The liquid the map point (`x`, `z`) lies in or on the edge of, when it does.
    #[must_use]
    pub fn at(&self, x: u8, z: u8) -> Option<Wet> {
        if x >= self.side || z >= self.side {
            return None;
        }
        self.wet[usize::from(x) * usize::from(self.side) + usize::from(z)]
    }

    /// The liquid at the map point a position stands on, as the ground's height and a
    /// wreck's splash take it: the whole parts of `x` and `z` rounded down, so a position
    /// below 0 is on no point.
    #[must_use]
    pub fn under(&self, x: Fixed, z: Fixed) -> Option<Wet> {
        let point = |along: Fixed| u8::try_from(along.floor()).ok();
        self.at(point(x)?, point(z)?)
    }

    /// The liquid at the map point of a world position, as the liquids' own routines take
    /// it: the whole parts of `x` and `z` cut toward 0, so a position less than a map point
    /// below 0 is on point 0.
    #[must_use]
    pub fn under_cut(&self, x: i32, z: i32) -> Option<Wet> {
        let point = |along: i32| u8::try_from(along / Fixed::ONE.0).ok();
        self.at(point(x)?, point(z)?)
    }

    /// One step of the animation: every preset's angles move on by their speeds, as 16-bit
    /// values, and then each pool's stage and texture frame are stepped.
    ///
    /// A pool whose stage wait has run out and whose stage is above 0 goes down a stage,
    /// waits the steps a stage of its liquid lasts, and takes the stage's number as its wave
    /// preset. Quicksand takes preset 0 at stage 0 and presets 3 to 10 at stages 1 to 8,
    /// with a frame rate of its own for each. A pool whose frame wait has run out moves to
    /// its next texture frame, from 7 to 10 and from 15 to 2, and waits its frame rate.
    ///
    /// The original marks each preset's table of heights stale and builds it again when a
    /// pool first needs it. Here every table is built on the step.
    pub fn step(&mut self, trig: &TrigTable) {
        for (preset, heights) in self.presets.iter_mut().zip(&mut self.heights) {
            preset.x_angle = preset.x_angle.wrapping_add(preset.x_speed);
            preset.z_angle = preset.z_angle.wrapping_add(preset.z_speed);
            *heights = WaveTable::new(preset, trig);
        }
        self.pools.iter_mut().for_each(Pool::step);
    }

    /// Stirs the liquid at map point (`x`, `z`): the stage of its system's pool goes up by
    /// `by`, to 8 at most. A point in no liquid stirs nothing.
    pub fn raise(&mut self, x: u8, z: u8, by: u8) {
        if let Some(wet) = self.at(x, z)
            && let Some(pool) = self.pools.get_mut(usize::from(wet.system))
        {
            pool.raise(by);
        }
    }

    /// Shuts `player` out of the pool of `system` ([`Pool::shut_out`]). Says whether the
    /// player was not shut out before, when the original rebuilds the liquid bits of the
    /// square table.
    pub fn shut(&mut self, system: u8, player: Player) -> bool {
        const LOW_FOUR: u8 = 15;
        let Some(pool) = self.pools.get_mut(usize::from(system)) else {
            return false;
        };
        let bit = 1_u8.checked_shl(u32::from(player.raw())).unwrap_or(0) & LOW_FOUR;
        let was_clear = pool.shut_out & bit == 0;
        pool.shut_out |= bit;
        was_clear
    }

    /// The heights of preset `number` at the angles the steps have moved it to, or `None`
    /// past the last preset.
    #[must_use]
    pub fn heights(&self, number: u8) -> Option<&WaveTable> {
        self.heights.get(usize::from(number))
    }

    /// The presets as they stand, with the angles the steps have moved them to.
    #[must_use]
    pub fn presets(&self) -> &[WavePreset; WavePresets::COUNT] {
        &self.presets
    }
}
