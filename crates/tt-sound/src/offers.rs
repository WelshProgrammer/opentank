//! The sounds a pass offers the looping channels: what the objects and the fires of a level
//! sound like from where the listener is.

use std::collections::BTreeMap;

use tt_formats::Fixed;
use tt_formats::era::{Era, EraNumber, EraSet};
use tt_formats::liquid::Liquid;
use tt_formats::objects::{Part, Projectile};
use tt_formats::trig::TrigTable;
use tt_world::effect::Sort;
use tt_world::sound::{Bank, Heard, REACH, Sample, heard, pan};
use tt_world::{Flags, Kind, LOCAL_PLAYER, Object, Receiver, TopBits, Transmitter, TurretTop, World};

use crate::Rand;
use crate::bank::Banks;
use crate::loops::{Looped, Wanted};
use crate::single::Singles;

/// The source of an effect's sound is its number plus this.
const EFFECT_SOURCE: u16 = 512;

/// The rate a new tank's engine starts at, the least it idles down to, and what it loses a
/// pass once the engines have stopped.
const NEW_RATE: i32 = 7_000;
const LEAST_RATE: i32 = 1_500;
const RUN_DOWN: i32 = 800;

/// The passes an engine is heard for after its last pass with the engines running.
const RUN_ON: u8 = 15;

/// The count a turret's top piece in flight sounds by, 2 at the start of each level.
const TOP_COUNT: u32 = 2;

/// The reach of a bubble below which its holder sounds, 11 map points.
const HOLDER_REACH: i32 = 720_896;

/// What a transmitter adds to its sample's rate.
const TRANSMITTER_RATE: i32 = 2_500;

/// The first of the two samples of a transmitter or a receiver of era `era`. The second,
/// two numbers on, plays for one that is not loose or raised.
fn transmitter_or_receiver_sound(era: EraNumber) -> Option<Sample> {
    match era.set()? {
        EraSet::StoneAge => Some(Sample::TRMTR_LOOP_LOOSE),
        EraSet::Medieval => Some(Sample::new(Bank::MEDIEVAL, 10)),
        EraSet::Modern => Some(Sample::new(Bank::MODERN, 8)),
        EraSet::Future | EraSet::Shared => Some(Sample::new(Bank::FUTURE, 12)),
    }
}

/// The second of the two samples of `first`'s sound, two numbers on, unless `first_of_two`.
fn first_or_second(first: Sample, first_of_two: bool) -> Sample {
    let number = if first_of_two {
        first.number
    } else {
        first.number + 2
    };
    Sample::new(first.bank, number)
}

/// The sound of a set of wheels numbered `n`: sample 12 + n of bank 0 for 0 to 3, 9 + n
/// of bank 1 for 4 to 8, n + 2 of bank 2 for 9 to 14, n + 1 of bank 3 for 15 to 20 and
/// n + 38 of bank 4 for 21 to 24.
fn wheels_sound(n: u8) -> Option<Sample> {
    match n {
        0..=3 => Some(Sample::new(Bank::STONE_AGE, 12 + n)),
        4..=8 => Some(Sample::new(Bank::MEDIEVAL, 9 + n)),
        9..=14 => Some(Sample::new(Bank::MODERN, n + 2)),
        15..=20 => Some(Sample::new(Bank::FUTURE, n + 1)),
        21..=24 => Some(Sample::shared(n + 38)),
        _ => None,
    }
}

/// An engine's `rate`, stepped toward a target the `thrust` sets.
///
/// With a the size of the thrust, plus 20 when it is below 100, the target is
/// (a mod 250) × 400 + 5,500. A rate below 4,000 rises by 6,000 or falls by 70, and one of
/// 4,000 or more rises by 5,050 or falls by 2,500. It stops at the target when it would
/// pass it, and is held to 28,400 at most.
#[must_use]
pub fn engine_rate(thrust: i32, rate: i32) -> i32 {
    const MOST: i32 = 28_400;
    let size = thrust.wrapping_abs();
    let size = if size < 100 { size + 20 } else { size };
    let target = size.rem_euclid(250) * 400 + 5_500;
    let (rise, fall) = if rate < 4_000 { (6_000, 70) } else { (5_050, 2_500) };
    let stepped = if rate < target {
        (rate + rise).min(target)
    } else {
        (rate - fall).max(target)
    };
    stepped.min(MOST)
}

/// A part-o-matic's `rate` for its ring's `speed`: doubled above speed 7, and otherwise
/// raised by 1,000 for each step of speed.
fn machine_rate(rate: i32, speed: u8) -> i32 {
    if speed > 7 {
        rate * 2
    } else {
        rate + 1_000 * i32::from(speed)
    }
}

/// A tank's engine sound: its rate, and the passes it runs on for after the engines stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Engine {
    rate: i32,
    run_on: u8,
}

/// What the offers keep between passes: each tank's engine, by when the tank was made, and
/// the count a turret's top piece sounds by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Engines {
    tanks: BTreeMap<u64, Engine>,
    top_count: u32,
}

impl Default for Engines {
    fn default() -> Self {
        Self {
            tanks: BTreeMap::new(),
            top_count: TOP_COUNT,
        }
    }
}

/// What an offer reads: the world, where the listener is, the banks and the trig tables.
pub(crate) struct Pass<'a> {
    pub(crate) world: &'a World,
    pub(crate) listener: (Fixed, Fixed),
    pub(crate) banks: &'a Banks,
    pub(crate) trig: &'a TrigTable,
}

/// The random numbers an offer draws: the sound's generator and the flip of [`Singles::varied`].
pub(crate) struct Draws<'a> {
    pub(crate) singles: &'a mut Singles,
    pub(crate) rand: &'a mut Rand,
}

/// A sound an object sets: its sample, its rate and its volume.
type Set = Option<(Sample, i32, u8)>;

impl Engines {
    /// Offers the sounds of `pass.world` for a listener at `pass.listener` to `wanted`.
    ///
    /// The sounds offered: an object throwing off pieces of acid, the shots of the Blast
    /// Cannon, the Roton and the Vortex Cannon, a tank's engine and wheels with the squeak of
    /// wheels 8, a magnet that is on, the crane's carrier, a part-o-matic by its player's era,
    /// transmitters, bubble holders, receivers, a turret's top piece in flight and the fires.
    pub(crate) fn offer(&mut self, pass: &Pass<'_>, wanted: &mut Wanted, draws: &mut Draws<'_>) {
        let (world, listener, banks) = (pass.world, pass.listener, pass.banks);
        let mut seen = Vec::new();
        for (index, object) in world.objects().iter().enumerate() {
            if object.is_gone() {
                continue;
            }
            let [x, _, z] = object.matrix().translation();
            let at = (Fixed(x), Fixed(z));
            if object.kind() == Kind::Tank {
                seen.push(object.made());
                if self.run_down(object.made()) {
                    continue;
                }
            }
            let heard = if matches!(object.kind(), Kind::TurretTop(_)) {
                Some(Heard {
                    distance: 0,
                    volume: u8::MAX >> 1,
                    pan: pan(listener, at),
                })
            } else {
                heard(listener, at)
            };
            let Some(heard) = heard else {
                continue;
            };
            if matches!(object.kind(), Kind::Machine(_)) {
                draws.singles.store_cry_place(at);
            }
            let soak = object.soak();
            let sizzles = soak.pieces != 0 && soak.liquid == Some(Liquid::Acid);
            let pieces = sizzles.then(|| {
                let rate = draws.singles.varied(banks.rate(Sample::ACID_BURN), draws.rand);
                (Sample::ACID_BURN, rate, heard.volume >> 4)
            });
            let volume = if sizzles { heard.volume >> 4 } else { heard.volume };
            let set = self.sound_of(pass, (index, object), (heard, volume), wanted, draws.rand);
            let source = u16::try_from(index).unwrap_or(u16::MAX);
            Self::give(wanted, banks, source, set.or(pieces), heard);
        }
        self.tanks.retain(|made, _| seen.contains(made));
        for (number, effect) in world.effects().iter() {
            let [x, _, z] = effect.position();
            let fire = matches!(effect.sort, Sort::Fire { .. });
            let Some(heard) = heard(listener, (Fixed(x), Fixed(z))).filter(|_| fire) else {
                continue;
            };
            let set = Some((Sample::FIRE, banks.rate(Sample::FIRE), heard.volume));
            Self::give(
                wanted,
                banks,
                EFFECT_SOURCE.wrapping_add(number.raw()),
                set,
                heard,
            );
        }
    }

    /// The sound an object's kind sets, from `volume`: the volume its distance gives, or a 16th
    /// of that for an object throwing off pieces of acid.
    fn sound_of(
        &mut self,
        pass: &Pass<'_>,
        (index, object): (usize, &Object),
        (heard, volume): (Heard, u8),
        wanted: &mut Wanted,
        rand: &mut Rand,
    ) -> Set {
        let (world, banks) = (pass.world, pass.banks);
        let at_own_rate = |sound: Sample, volume: u8| (sound, banks.rate(sound), volume);
        match object.kind() {
            Kind::Shot(shot) => {
                let sound = match shot.projectile() {
                    Projectile::BlastCannon => Some(Sample::BLAST_CANNON_SHOT),
                    Projectile::Roton if object.flags().contains(Flags::TOUCHED) => {
                        Some(Sample::ROTON_SHOT_FLAGGED)
                    }
                    Projectile::Roton => Some(Sample::ROTON_SHOT),
                    Projectile::VortexCannon => Some(Sample::VORTEX_CANNON_SHOT),
                    _ => None,
                };
                sound.map(|sound| at_own_rate(sound, volume))
            }
            Kind::Tank => self.tank(pass, (index, object), (heard, volume), wanted),
            Kind::Magnet => {
                let on = object.owner().and_then(|owner| world.magnet(owner));
                let quieter = volume / 2;
                let volume = if quieter >= 16 { quieter - 15 } else { quieter };
                on.filter(|magnet| magnet.is_on())
                    .map(|_| at_own_rate(Sample::MAGNET, volume))
            }
            Kind::Carrier => carrier(pass, object, volume),
            Kind::Machine(machine) => {
                let era = world.player_era(machine.owner).and_then(EraSet::era);
                let (sound, volume) = match era? {
                    Era::StoneAge => (Sample::new(Bank::STONE_AGE, 16), volume / 10),
                    Era::Medieval => (Sample::new(Bank::MEDIEVAL, 20), volume / 8),
                    Era::Modern => (Sample::new(Bank::MODERN, 17), volume / 10),
                    Era::Future => (Sample::new(Bank::FUTURE, 22), volume / 4),
                };
                Some((sound, machine_rate(banks.rate(sound), machine.speed), volume))
            }
            Kind::Transmitter(Transmitter { era, loose }) => {
                transmitter_or_receiver_sound(era).map(|first| {
                    let sound = first_or_second(first, loose);
                    let volume = if era.set() == Some(EraSet::Medieval) {
                        volume >> 3
                    } else {
                        volume >> 4
                    };
                    (sound, banks.rate(sound) + TRANSMITTER_RATE, volume)
                })
            }
            Kind::BubbleHolder(_) => {
                let reach = object.reaches().sphere.0;
                (reach > 0 && reach < HOLDER_REACH).then(|| {
                    let rate = banks.rate(Sample::BUBBLE_HOLDER) + 1_100 - 100 * (reach >> 16);
                    (Sample::BUBBLE_HOLDER, rate, volume >> 3)
                })
            }
            Kind::Receiver(Receiver { era, raised, .. }) => {
                let first = match era.set() {
                    Some(EraSet::Medieval | EraSet::Modern | EraSet::Future) => {
                        transmitter_or_receiver_sound(era)
                    }
                    Some(EraSet::Shared) => transmitter_or_receiver_sound(EraSet::StoneAge.into()),
                    _ => None,
                };
                first.map(|first| {
                    let sound = first_or_second(first, raised);
                    at_own_rate(sound, u8::try_from(u32::from(volume) * 6 / 10).unwrap_or(0))
                })
            }
            Kind::TurretTop(TurretTop { bits, .. }) => {
                let flying = TopBits::ARRIVED | TopBits::LET_FALL | TopBits::NEAR;
                (object.parent().is_none() && !bits.intersects(flying)).then(|| self.top(rand))
            }
            _ => None,
        }
    }

    /// The sound of a turret's top piece in flight, which rises and fades as the count c grows
    /// by 1 a pass: a rate of (c + 901) × 10, at least 15,000, plus a random number modulo
    /// c + 1, and a volume of 100 less the least of c + 1 and 48, less a random number modulo
    /// the least of c + 1 and 20.
    fn top(&mut self, rand: &mut Rand) -> (Sample, i32, u8) {
        const LEAST_RATE: i32 = 15_000;
        const LOUDEST: u32 = 100;
        let count = self.top_count;
        let rate = i32::try_from((count + 901) * 10)
            .unwrap_or(i32::MAX)
            .max(LEAST_RATE);
        self.top_count = count + 1;
        let rate = rate + i32::try_from(rand.below(self.top_count)).unwrap_or(0);
        let fade = self.top_count.min(48) + rand.below(self.top_count.min(20));
        let volume = u8::try_from(LOUDEST.saturating_sub(fade)).unwrap_or(0);
        (Sample::TURRET_TOP_FLYING, rate, volume)
    }

    /// Offers a sound that is set, unless its volume or rate is 0 or its bank lacks the
    /// sample.
    fn give(wanted: &mut Wanted, banks: &Banks, source: u16, set: Set, heard: Heard) {
        let Some((sample, rate, volume)) = set else {
            return;
        };
        if volume == 0 || rate == 0 || banks.clip(sample).is_none() {
            return;
        }
        wanted.offer(Looped {
            source,
            sample,
            rate,
            distance: heard.distance.min(REACH),
            volume,
            pan: i32::from(heard.pan),
        });
    }

    /// Runs a tank's engine down after its engines stop, and says whether the tank offers
    /// nothing this pass. While the run-on count lasts, each pass takes 1 from it and 800 from
    /// the rate, down to 1,500, and a tank at 1,500 is silent. A tank whose count is 0 goes on
    /// whatever its rate, so one that ran down out of hearing sounds again once it is back in
    /// hearing with its engines running.
    fn run_down(&mut self, made: u64) -> bool {
        let engine = self.tanks.entry(made).or_insert(Engine {
            rate: NEW_RATE,
            run_on: 0,
        });
        if engine.run_on == 0 {
            return false;
        }
        engine.run_on -= 1;
        engine.rate = (engine.rate - RUN_DOWN).max(LEAST_RATE);
        engine.rate == LEAST_RATE
    }

    /// A tank's engine and wheels, at seven eighths of `volume`. While the engines run the
    /// run-on count goes back to 15, and a tank on wheels has its rate follow the thrust. A
    /// tank on wheels 8 throwing off no pieces also offers [`Sample::SQUEAK`] while it goes
    /// forwards, and its own volume loses 15 when above 25. While the engines run or the count
    /// lasts, the wheels sound at the engine's rate if it is above 1,500, with a volume above
    /// 30 losing half of what it has over 20.
    fn tank(
        &mut self,
        pass: &Pass<'_>,
        (index, tank): (usize, &Object),
        (heard, volume): (Heard, u8),
        wanted: &mut Wanted,
    ) -> Set {
        const SQUEAKS: u8 = 8;
        const SQUEAK_RATE: i32 = 15_025;
        let driver = pass.world.driver_of(index)?;
        let engine = self.tanks.get_mut(&tank.made())?;
        let bottom = tank
            .parts()
            .first()
            .map(|part| pass.world.objects()[part.index()].kind());
        let wheels = match bottom {
            Some(Kind::Part(Part::Wheels(number))) => Some(number.get()),
            _ => None,
        };
        let running = driver.engines_started();
        if running {
            engine.run_on = RUN_ON;
            if wheels.is_some() {
                engine.rate = engine_rate(driver.thrust, engine.rate);
            }
        }
        let mut volume = volume - volume / 8;
        let squeaks =
            wheels == Some(SQUEAKS) && pass.banks.is_loaded(Sample::SQUEAK.bank) && tank.soak().pieces == 0;
        if squeaks {
            if pass.world.speed_ahead(index, pass.trig) > 0 {
                wanted.offer(Looped {
                    source: 0,
                    sample: Sample::SQUEAK,
                    rate: engine.rate / 2 + SQUEAK_RATE,
                    distance: heard.distance.min(REACH),
                    volume: volume >> 2,
                    pan: i32::from(heard.pan),
                });
            }
            if volume > 25 {
                volume -= 15;
            }
        }
        if !running && engine.run_on == 0 {
            return None;
        }
        let sound = wheels_sound(wheels?)?;
        let volume = if volume > 30 {
            volume - (volume - 20) / 2
        } else {
            volume
        };
        (engine.rate > LEAST_RATE).then_some((sound, engine.rate, volume))
    }
}

/// The sound of the crane carrier of a player with a structure, through [`carried`], with
/// the distance along x plus along z from the listener to where the keyboard player's flyer
/// was as the step began. Only modern and future carriers sound, and none does while the
/// keyboard player has no flyer.
fn carrier(pass: &Pass<'_>, carrier: &Object, volume: u8) -> Set {
    let player = carrier.owner().filter(|player| player.is_player())?;
    let era = pass.world.player_era(player)?;
    let flyer = pass.world.flyer(LOCAL_PLAYER).filter(|flyer| !flyer.is_gone())?;
    let [x, _, z] = flyer.step_start();
    let (listener_x, listener_z) = pass.listener;
    let away =
        (i64::from(listener_x.0) - i64::from(x)).abs() + (i64::from(listener_z.0) - i64::from(z)).abs();
    let (sound, faster, volume) = carried(era.era()?, away, volume)?;
    Some((sound, pass.banks.rate(sound) + faster, volume))
}

/// A carrier's sound in `era` for a listener `away` from the flyer: the sample, what it adds
/// to the sample's rate and its volume from `volume`. A modern carrier adds `away` / 64, at
/// most 1,800, at half the volume; a future one adds `away` / 128, at most 1,000, at four
/// tenths. At `away` 0 the volume drops again, to two thirds for modern and a fifth for
/// future.
fn carried(era: Era, away: i64, volume: u8) -> Option<(Sample, i32, u8)> {
    let volume = u32::from(volume);
    let (sound, most, shift, volume) = match era {
        Era::Modern => (Sample::MODERN_CARRIER, 1_800, 6, volume * 6 / 12),
        Era::Future => (Sample::FUTURE_CARRIER, 1_000, 7, volume * 4 / 10),
        _ => return None,
    };
    let volume = match (away, sound.bank) {
        (0, Bank::MODERN) => volume * 8 / 12,
        (0, _) => volume * 2 / 10,
        _ => volume,
    };
    let faster = i32::try_from((away >> shift).min(most)).unwrap_or(0);
    Some((sound, faster, u8::try_from(volume).unwrap_or(u8::MAX)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tank_offers_nothing_only_while_its_count_runs_down_to_the_least_rate() {
        let mut engines = Engines::default();
        assert!(!engines.run_down(1), "a new tank's count is 0");
        engines.tanks.insert(
            1,
            Engine {
                rate: 9_500,
                run_on: RUN_ON,
            },
        );
        let silent: Vec<bool> = (0..20).map(|_| engines.run_down(1)).collect();
        let expected: Vec<bool> = (1..=20).map(|pass| (10..=15).contains(&pass)).collect();
        assert_eq!(silent, expected, "a count of 0 goes on whatever the rate");
        assert_eq!(
            engines.tanks[&1],
            Engine {
                rate: LEAST_RATE,
                run_on: 0
            }
        );
    }

    #[test]
    fn an_engines_rate_steps_toward_the_target_its_thrust_sets() {
        assert_eq!(
            engine_rate(0, 7_000),
            12_050,
            "20 × 400 + 5,500 is 13,500, and 5,050 at a time"
        );
        assert_eq!(engine_rate(0, 13_000), 13_500, "it stops at the target");
        assert_eq!(engine_rate(0, 15_000), 13_500);
        assert_eq!(engine_rate(0, 20_000), 17_500, "2,500 down at a time");
        assert_eq!(engine_rate(-100, 1_500), 7_500, "a low rate rises by 6,000");
        assert_eq!(engine_rate(-100, 3_990), 9_990);
        assert_eq!(engine_rate(249, 28_000), 28_400, "held to 28,400");
        assert_eq!(engine_rate(250, 5_600), 5_500, "the thrust counts modulo 250");
        assert_eq!(engine_rate(250, 3_000), 5_500);
    }

    #[test]
    fn each_set_of_wheels_has_a_sample_of_its_eras_bank() {
        let sounds: Vec<_> = [0, 3, 4, 8, 9, 14, 15, 20, 21, 24, 25]
            .map(|n| wheels_sound(n).map(|sample| (sample.bank.0, sample.number)))
            .into();
        assert_eq!(
            sounds,
            [
                Some((0, 12)),
                Some((0, 15)),
                Some((1, 13)),
                Some((1, 17)),
                Some((2, 11)),
                Some((2, 16)),
                Some((3, 16)),
                Some((3, 21)),
                Some((4, 59)),
                Some((4, 62)),
                None
            ]
        );
        assert_eq!((machine_rate(8_000, 7), machine_rate(8_000, 8)), (15_000, 16_000));
    }

    #[test]
    fn a_transmitter_or_receiver_sounds_by_its_era() {
        let sounds = [0, 1, 2, 3, 4, 5].map(|era| {
            transmitter_or_receiver_sound(EraNumber::from(era)).map(|sample| (sample.bank.0, sample.number))
        });
        assert_eq!(
            sounds,
            [
                Some((4, 56)),
                Some((1, 10)),
                Some((2, 8)),
                Some((3, 12)),
                Some((3, 12)),
                None
            ]
        );
        let first = Sample::TRMTR_LOOP_LOOSE;
        assert_eq!(
            [true, false].map(|first_of_two| first_or_second(first, first_of_two)),
            [first, Sample::shared(58)]
        );
    }

    #[test]
    fn the_top_piece_climbs_in_pitch_and_fades_as_its_count_grows() {
        let mut engines = Engines::default();
        let mut rand = Rand::default();
        let mut expected = Rand::default();
        let first = engines.top(&mut rand);
        let rate = 15_000 + i32::try_from(expected.below(3)).unwrap();
        let volume = 100 - 3 - u8::try_from(expected.below(3)).unwrap();
        assert_eq!(
            first,
            (Sample::TURRET_TOP_FLYING, rate, volume),
            "a count of 2 to start, 3 once it has sounded"
        );
        for _ in 0..600 {
            engines.top(&mut rand);
        }
        let count = engines.top_count;
        let (_, rate, volume) = engines.top(&mut rand);
        let least = i32::try_from((count + 901) * 10).unwrap();
        assert!((least..least + i32::try_from(count + 1).unwrap()).contains(&rate));
        assert!((100 - 48 - 19..=100 - 48).contains(&volume));
    }

    #[test]
    fn a_carrier_sounds_faster_and_louder_away_from_the_flyer() {
        assert_eq!(
            carried(Era::Modern, 0, 120),
            Some((Sample::MODERN_CARRIER, 0, 40))
        );
        assert_eq!(
            carried(Era::Modern, 64 * 100, 120),
            Some((Sample::MODERN_CARRIER, 100, 60))
        );
        assert_eq!(
            carried(Era::Modern, i64::from(i32::MAX), 120),
            Some((Sample::MODERN_CARRIER, 1_800, 60))
        );
        assert_eq!(carried(Era::Future, 0, 120), Some((Sample::FUTURE_CARRIER, 0, 9)));
        assert_eq!(
            carried(Era::Future, 128 * 5_000, 120),
            Some((Sample::FUTURE_CARRIER, 1_000, 48))
        );
        assert_eq!(carried(Era::StoneAge, 10, 120), None);
        assert_eq!(carried(Era::Medieval, 10, 120), None);
    }
}
