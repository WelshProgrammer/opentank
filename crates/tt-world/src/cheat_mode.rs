//! Cheat mode, which the original does not have: the cheat the cycle key has reached, how long
//! its name still shows, and the cheats that stay on until they are switched off. The world's
//! key handler reads the two cheat keys only while cheat mode is on for the game.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

/// A cheat, in the order the cycle key reaches them. Each acts for the player at the
/// keyboard, and each is the engine's own routine for what it names, so a cheat plays as the
/// pickup or the trigger action does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Cheat {
    /// The player wins the level, as [`TriggerAction::DeclareWinner`] has a player win. The movie
    /// the level's triggers set beside that win with [`TriggerAction::SetEraMovie`] is due too.
    ///
    /// [`TriggerAction::DeclareWinner`]: tt_formats::level::TriggerAction::DeclareWinner
    /// [`TriggerAction::SetEraMovie`]: tt_formats::level::TriggerAction::SetEraMovie
    #[default]
    InstantWin,
    /// The chosen tanks are repaired, as [`PickupType::IncreaseTankHealth`] repairs a tank.
    ///
    /// [`PickupType::IncreaseTankHealth`]: tt_formats::pickup::PickupType::IncreaseTankHealth
    RepairTank,
    /// Every live tank of the player is repaired the same way.
    RepairAllTanks,
    /// The hopper, the ring and the funnel of the player's part-o-matic each get back the
    /// strength it has in a new part-o-matic.
    RepairPartOMatic,
    /// Every live tank of the player goes up a rank, as [`PickupType::GainExperience`] has it, to 5
    /// at most.
    ///
    /// [`PickupType::GainExperience`]: tt_formats::pickup::PickupType::GainExperience
    PromoteAllTanks,
    /// A switch: while it is on, [`TriggerAction::BeamTankIn`] beams no tank in.
    ///
    /// [`TriggerAction::BeamTankIn`]: tt_formats::level::TriggerAction::BeamTankIn
    DisableBeamIn,
    /// A switch: while it is on, a hit from a shot of a tank of the player takes twice as
    /// much off what it hits.
    Stronks,
    /// A switch: while it is on, a hit on a part of an enemy's tank takes twice as much off
    /// it. With Stronks on as well, the player's shots take 4 times as much off an enemy.
    Babanks,
    /// A switch: while it is on, the player's part-o-matic builds whatever its stock and
    /// spends none.
    InfiniteResources,
    /// A switch: turned on, the player's part-o-matic starts a frenzy, as
    /// [`PickupType::PartoFrenzy`] does, whose count of 360 steps is held while the switch is on.
    /// Turned off, the count runs down from where it is and the frenzy ends as any other.
    ///
    /// [`PickupType::PartoFrenzy`]: tt_formats::pickup::PickupType::PartoFrenzy
    InfiniteFrenzy,
    /// The chosen tanks get the power-up of [`PickupType::TripleDamage`]: its flag, its count of
    /// 400 steps and its shade.
    ///
    /// [`PickupType::TripleDamage`]: tt_formats::pickup::PickupType::TripleDamage
    PowerUp,
    /// Every part of each chosen tank gets the shield of 1,024 that
    /// [`PickupType::TankShield`](tt_formats::pickup::PickupType::TankShield) gives.
    Shield,
}

impl Cheat {
    /// Every cheat, in the cycle's order.
    pub const ALL: [Self; 12] = [
        Self::InstantWin,
        Self::RepairTank,
        Self::RepairAllTanks,
        Self::RepairPartOMatic,
        Self::PromoteAllTanks,
        Self::DisableBeamIn,
        Self::Stronks,
        Self::Babanks,
        Self::InfiniteResources,
        Self::InfiniteFrenzy,
        Self::PowerUp,
        Self::Shield,
    ];

    /// The name shown on screen.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::InstantWin => "Instant Win",
            Self::RepairTank => "Repair Tank",
            Self::RepairAllTanks => "Repair All Tanks",
            Self::RepairPartOMatic => "Repair Part-o-Matic",
            Self::PromoteAllTanks => "Promote All Tanks",
            Self::DisableBeamIn => "Toggle Beam-in",
            Self::Stronks => "Stronks",
            Self::Babanks => "Babanks",
            Self::InfiniteResources => "Toggle Inf. Resources",
            Self::InfiniteFrenzy => "Toggle Part-o-Frenzy",
            Self::PowerUp => "Power-up",
            Self::Shield => "Shield",
        }
    }
    /// The switch the cheat turns on and off, `None` for a cheat that acts once.
    #[must_use]
    pub const fn switch(self) -> Option<Switches> {
        match self {
            Self::DisableBeamIn => Some(Switches::NO_BEAM_IN),
            Self::Stronks => Some(Switches::STRONKS),
            Self::Babanks => Some(Switches::BABANKS),
            Self::InfiniteResources => Some(Switches::INFINITE_RESOURCES),
            Self::InfiniteFrenzy => Some(Switches::INFINITE_FRENZY),
            Self::InstantWin
            | Self::RepairTank
            | Self::RepairAllTanks
            | Self::RepairPartOMatic
            | Self::PromoteAllTanks
            | Self::PowerUp
            | Self::Shield => None,
        }
    }

    /// The cheat after this one, the first after the last.
    #[must_use]
    pub fn next(self) -> Self {
        let at = Self::ALL.iter().position(|cheat| *cheat == self).unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()]
    }
}

bitflags::bitflags! {
    /// The cheats that stay on until they are switched off.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
    pub struct Switches: u8 {
        /// [`Cheat::DisableBeamIn`].
        const NO_BEAM_IN = 1;
        /// [`Cheat::Stronks`].
        const STRONKS = 1 << 1;
        /// [`Cheat::Babanks`].
        const BABANKS = 1 << 2;
        /// [`Cheat::InfiniteResources`].
        const INFINITE_RESOURCES = 1 << 3;
        /// [`Cheat::InfiniteFrenzy`].
        const INFINITE_FRENZY = 1 << 4;
    }
}

/// Cheat mode as a game holds it, which a quicksave keeps. A game starts with it off, and
/// nothing turns it off once it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct CheatMode {
    on: bool,
    reached: Cheat,
    /// The steps the name of the cheat reached still shows for.
    showing: u8,
    switches: Switches,
}

impl CheatMode {
    /// The steps a cheat's name shows for after either key: three seconds at the normal
    /// speed, long enough to read a name before the line goes back to [`CheatMode::ENABLED`].
    pub const SHOWN_STEPS: u8 = 60;

    /// What the line reads while no cheat's name shows.
    pub const ENABLED: &str = "Cheat Mode Enabled";

    /// Whether cheat mode is on for the game.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Turns cheat mode on, keeping the cheat reached and the switches.
    pub fn turn_on(&mut self) {
        self.on = true;
    }

    /// The cheat the cycle key has reached, which the other key makes.
    #[must_use]
    pub fn reached(&self) -> Cheat {
        self.reached
    }

    /// Whether cheat mode is on and `switch` is on in it.
    #[must_use]
    pub fn has(&self, switch: Switches) -> bool {
        self.on && self.switches.contains(switch)
    }

    /// The line shown above the name of the object under the pointer: `None` with cheat mode
    /// off, the name of the cheat reached for [`CheatMode::SHOWN_STEPS`] after either key,
    /// with "ON" or "OFF" after a switch's, and [`CheatMode::ENABLED`] the rest of the time.
    #[must_use]
    pub fn line(&self) -> Option<String> {
        if !self.on {
            return None;
        }
        if self.showing == 0 {
            return Some(Self::ENABLED.to_owned());
        }
        let name = self.reached.name();
        Some(match self.reached.switch() {
            Some(switch) if self.switches.contains(switch) => format!("{name} ON"),
            Some(_) => format!("{name} OFF"),
            None => name.to_owned(),
        })
    }

    /// The cycle key: the name of the cheat reached shows when it was not showing, and the
    /// next cheat is reached and shown when it was.
    pub(crate) fn cycle(&mut self) {
        if self.showing > 0 {
            self.reached = self.reached.next();
        }
        self.showing = Self::SHOWN_STEPS;
    }

    /// The other key, before the cheat reached is made: its name shows, and a switch is turned
    /// over. Gives the switch's new state, `None` for a cheat that acts once.
    pub(crate) fn make(&mut self) -> Option<bool> {
        self.showing = Self::SHOWN_STEPS;
        let switch = self.reached.switch()?;
        self.switches.toggle(switch);
        Some(self.switches.contains(switch))
    }

    /// One step: the name shows for one step fewer.
    pub(crate) fn count_down(&mut self) {
        self.showing = self.showing.saturating_sub(1);
    }
}
