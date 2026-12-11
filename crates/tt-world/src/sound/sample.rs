//! The sound banks and the one catalogue of the samples the engine plays by name.
//!
//! The game data names no sample. A sample with one use has a name for that use, and one
//! with several is named for what it sounds like, with its doc listing where it plays. One
//! nothing asks for is `UNUSED`, by its number where nobody knows what it is, and one that
//! holds silence ends in `SILENT`.

use tt_formats::era::Era;

/// A sound bank by its number. Banks 0 to 3 are the eras' in era order, 4 is the bank
/// every level shares, which holds the spoken messages too, and 5 is the front end's. A
/// number past them, which the game data may give, is carried as it is so the sound layer
/// can warn of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Bank(pub u8);

impl Bank {
    /// The stone age's bank (bank 0).
    pub const STONE_AGE: Self = Self(0);
    /// The medieval era's bank (bank 1).
    pub const MEDIEVAL: Self = Self(1);
    /// The modern era's bank (bank 2).
    pub const MODERN: Self = Self(2);
    /// The future's bank (bank 3).
    pub const FUTURE: Self = Self(3);
    /// The bank every level shares, with the spoken messages (bank 4).
    pub const SHARED: Self = Self(4);
    /// The front end's bank (bank 5), which no level loads.
    pub const FRONT_END: Self = Self(5);

    /// The bank of `era`.
    #[must_use]
    pub fn of_era(era: Era) -> Self {
        Self(era.raw())
    }
}

/// A sample of a bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Sample {
    /// The bank.
    pub bank: Bank,
    /// The sample's number in the bank.
    pub number: u8,
}

impl Sample {
    /// The sample number that plays nothing, in any bank.
    pub const NO_NUMBER: u8 = 100;

    /// Sample `number` of `bank`.
    #[must_use]
    pub const fn new(bank: Bank, number: u8) -> Self {
        Self { bank, number }
    }

    /// Sample `number` of the shared bank.
    #[must_use]
    pub const fn shared(number: u8) -> Self {
        Self::new(Bank::SHARED, number)
    }

    /// Whether this is the number that plays nothing.
    #[must_use]
    pub const fn plays_nothing(self) -> bool {
        self.number == Self::NO_NUMBER
    }

    /// The stone age Catapult lobbing its shot (sample 1 of bank 0), which the weapon's record
    /// names. The sound layer plays it at most once a pass.
    pub const CATAPULT_LOB: Self = Self::new(Bank::STONE_AGE, 1);
    /// The hit of the Ice Blaster's shot (sample 6 of bank 0).
    pub const ICE_BLASTER_HIT: Self = Self::new(Bank::STONE_AGE, 6);
    /// The pterodactyl's wingbeat (sample 7 of bank 0).
    pub const PTERODACTYL_WINGBEAT: Self = Self::new(Bank::STONE_AGE, 7);
    /// Silence that nothing asks for (sample 9 of bank 0).
    pub const UNUSED_STONE_AGE_9_SILENT: Self = Self::new(Bank::STONE_AGE, 9);
    /// Either command of a stone age transmitter (sample 10 of bank 0), which is silence.
    pub const STONE_AGE_TRMTR_COMMAND_SILENT: Self = Self::new(Bank::STONE_AGE, 10);
    /// Silence that nothing asks for (sample 11 of bank 0).
    pub const UNUSED_STONE_AGE_11_SILENT: Self = Self::new(Bank::STONE_AGE, 11);
    /// A clock's tick (sample 17 of bank 0). Nothing asks for it.
    pub const UNUSED_CLOCK_TICK: Self = Self::new(Bank::STONE_AGE, 17);
    /// An alarm bell (sample 18 of bank 0), which the scripts of the last eight levels play by
    /// number as they show a text at a set time on the clock. The sound layer plays it at its
    /// own rate.
    pub const ALARM_BELL: Self = Self::new(Bank::STONE_AGE, 18);
    /// What a terrain sprite that bursts throws off (sample 19 of bank 0).
    pub const SPRITE_BURST: Self = Self::new(Bank::STONE_AGE, 19);
    /// The hit of the Lightning Rod's shot and the Electro Beam's (sample 4 of bank 1).
    pub const ZAP: Self = Self::new(Bank::MEDIEVAL, 4);
    /// The dragon's wingbeat (sample 5 of bank 1).
    pub const DRAGON_WINGBEAT: Self = Self::new(Bank::MEDIEVAL, 5);
    /// Silence that nothing asks for (sample 7 of bank 1).
    pub const UNUSED_MEDIEVAL_7_SILENT: Self = Self::new(Bank::MEDIEVAL, 7);
    /// Either command of a medieval transmitter (sample 8 of bank 1), which is silence.
    pub const MEDIEVAL_TRMTR_COMMAND_SILENT: Self = Self::new(Bank::MEDIEVAL, 8);
    /// Silence that nothing asks for (sample 9 of bank 1).
    pub const UNUSED_MEDIEVAL_9_SILENT: Self = Self::new(Bank::MEDIEVAL, 9);
    /// The second sound of a tank on wheels 8 going forwards (sample 18 of bank 1).
    pub const SQUEAK: Self = Self::new(Bank::MEDIEVAL, 18);
    /// Silence that nothing asks for (sample 19 of bank 1).
    pub const UNUSED_MEDIEVAL_19_SILENT: Self = Self::new(Bank::MEDIEVAL, 19);
    /// A modern carrier (sample 3 of bank 2).
    pub const MODERN_CARRIER: Self = Self::new(Bank::MODERN, 3);
    /// Silence that nothing asks for (sample 5 of bank 2).
    pub const UNUSED_MODERN_5_SILENT: Self = Self::new(Bank::MODERN, 5);
    /// Either command of a modern transmitter (sample 6 of bank 2), which is silence.
    pub const MODERN_TRMTR_COMMAND_SILENT: Self = Self::new(Bank::MODERN, 6);
    /// Silence that nothing asks for (sample 7 of bank 2).
    pub const UNUSED_MODERN_7_SILENT: Self = Self::new(Bank::MODERN, 7);
    /// The Ripper's shot hitting an object or passing through a terrain sprite (sample 1 of bank
    /// 3).
    pub const RIPPER_HIT: Self = Self::new(Bank::FUTURE, 1);
    /// The hit of the Plasma Cannon's shot (sample 5 of bank 3), which is silence.
    pub const PLASMA_HIT_SILENT: Self = Self::new(Bank::FUTURE, 5);
    /// A future carrier (sample 7 of bank 3).
    pub const FUTURE_CARRIER: Self = Self::new(Bank::FUTURE, 7);
    /// A gate of kind 3 starting to open or close (sample 8 of bank 3), and what the sound layer plays
    /// before [`Sample::TURRET_OPENS`].
    pub const GATE_MOVE: Self = Self::new(Bank::FUTURE, 8);
    /// Silence that nothing asks for (sample 9 of bank 3).
    pub const UNUSED_FUTURE_9_SILENT: Self = Self::new(Bank::FUTURE, 9);
    /// Either command of a future transmitter (sample 10 of bank 3), which is silence.
    pub const FUTURE_TRMTR_COMMAND_SILENT: Self = Self::new(Bank::FUTURE, 10);
    /// Silence that nothing asks for (sample 11 of bank 3).
    pub const UNUSED_FUTURE_11_SILENT: Self = Self::new(Bank::FUTURE, 11);
    /// The Blast Cannon's shot in flight (sample 15 of bank 3).
    pub const BLAST_CANNON_SHOT: Self = Self::new(Bank::FUTURE, 15);

    /// A Rubber Dart Gun's dart sticking to a part (sample 1 of bank 4).
    pub const STUCK: Self = Self::shared(1);
    /// An explosion (sample 3 of bank 4): the end of the Persuader Beam's shot.
    pub const EXPLOSION: Self = Self::shared(3);
    /// The Hunter Killer turning by more than 90 degrees (sample 5 of bank 4).
    pub const HUNTER_KILLER_WHINES: Self = Self::shared(5);
    /// The Hunter Killer shooting (sample 6 of bank 4).
    pub const HUNTER_KILLER_SHOOTS: Self = Self::shared(6);
    /// The hit of the Hunter Killer's shot (sample 7 of bank 4).
    pub const HUNTER_KILLER_SHOT_HIT: Self = Self::shared(7);
    /// A tank flattened by the Vortex Cannon's shot (sample 8 of bank 4).
    pub const FLATTENED: Self = Self::shared(8);
    /// A flamethrower firing (sample 12 of bank 4), which the Incendiary Cannon's shot plays too as it
    /// breaks into fragments.
    pub const FLAMETHROWER_FIRES: Self = Self::shared(12);
    /// The ricochet a machine gun's hit plays 8 times in 10 (sample 13 of bank 4).
    pub const RICOCHET: Self = Self::shared(13);
    /// The ricochet a machine gun's hit plays the other 2 times in 10 (sample 14 of bank 4).
    pub const OTHER_RICOCHET: Self = Self::shared(14);
    /// The hit of the Pinball Gun's shot (sample 16 of bank 4).
    pub const PINBALL_HIT: Self = Self::shared(16);
    /// A magnet going on or off (sample 18 of bank 4).
    pub const MAGNET_SWITCHED: Self = Self::shared(18);
    /// A gloop (sample 19 of bank 4): a part destroyed over quicksand, and an object going into mud,
    /// slime, oil or quicksand.
    pub const GLOOP: Self = Self::shared(19);
    /// Something burning in acid (sample 20 of bank 4): an object going into lava or acid, and the
    /// looping sound of an object throwing off pieces of acid.
    pub const ACID_BURN: Self = Self::shared(20);
    /// A splash (sample 21 of bank 4): an object going into water.
    pub const WATER_SPLASH: Self = Self::shared(21);
    /// A landing on surface 2, the band drawn as dirt (sample 22 of bank 4).
    pub const DROP_ON_DIRT: Self = Self::shared(22);
    /// A landing on surface 1, the band drawn as grass (sample 23 of bank 4).
    pub const DROP_ON_GRASS: Self = Self::shared(23);
    /// A landing on surface 0, the lowest band, drawn as sand (sample 24 of bank 4).
    pub const DROP_ON_SAND: Self = Self::shared(24);
    /// A landing on surface 4, the highest band, drawn as snow or ice, and a boulder's bounce (sample
    /// 25 of bank 4).
    pub const DROP_ON_SNOW: Self = Self::shared(25);
    /// A landing on surface 3, the band drawn as stone, and the bounce of a part or a shot (sample 26
    /// of bank 4).
    pub const DROP_ON_STONE: Self = Self::shared(26);
    /// A part fitted (sample 27 of bank 4): a part stacked on a tank, and a Mine armed.
    pub const PART_FITTED: Self = Self::shared(27);
    /// An object going into a part-o-matic, as its effect is freed (sample 28 of bank 4).
    pub const GOES_IN: Self = Self::shared(28);
    /// A part-o-matic putting out what it built (sample 29 of bank 4).
    pub const BUILT: Self = Self::shared(29);
    /// A soft explosion (sample 30 of bank 4).
    pub const EXPLODE_SOFT: Self = Self::shared(30);
    /// The first of two loud explosions (sample 31 of bank 4).
    pub const EXPLODE_LOUD_1: Self = Self::shared(31);
    /// The second of two loud explosions (sample 32 of bank 4).
    pub const EXPLODE_LOUD_2: Self = Self::shared(32);
    /// The end of the Heap Launcher's shot (sample 33 of bank 4).
    pub const HEAP_SHOT_END: Self = Self::shared(33);
    /// A sample nothing asks for (sample 34 of bank 4).
    pub const UNUSED_34: Self = Self::shared(34);
    /// The end of the Ballista's shot (sample 35 of bank 4).
    pub const BALLISTA_SHOT_END: Self = Self::shared(35);
    /// A crash of rock (sample 36 of bank 4).
    pub const ROCK_CRASH: Self = Self::shared(36);
    /// A sheep landing other than in a hop (sample 37 of bank 4).
    pub const SHEEP_LANDING: Self = Self::shared(37);
    /// A sheep's baa (sample 38 of bank 4): a sheep landing in a hop, a sheep's bounce, a sheep
    /// swallowed by a part-o-matic, and a turret's top piece taken by a hopper.
    pub const SHEEP_BAA: Self = Self::shared(38);
    /// A sheep's sneeze (sample 39 of bank 4).
    pub const SHEEP_SNEEZE: Self = Self::shared(39);
    /// A sheep's cry (sample 40 of bank 4): a sheep turning black, and the end of the turret's side
    /// shot.
    pub const SHEEP_CRY: Self = Self::shared(40);
    /// A sheep cured by the dip (sample 41 of bank 4).
    pub const SHEEP_CURED: Self = Self::shared(41);
    /// A sheep's pant on frame 5 of the panting animation (sample 42 of bank 4).
    pub const SHEEP_PANT_ON_FRAME_5: Self = Self::shared(42);
    /// A sheep's pant on frame 1 of the panting animation (sample 43 of bank 4).
    pub const SHEEP_PANT_ON_FRAME_1: Self = Self::shared(43);
    /// Silence that nothing asks for (sample 44 of bank 4). The sound layer would play it as it plays
    /// a sheep's landing.
    pub const UNUSED_44_SILENT: Self = Self::shared(44);
    /// A fire going out on a sheep (sample 45 of bank 4).
    pub const SHEEP_PUT_OUT: Self = Self::shared(45);
    /// A sheep's boing (sample 46 of bank 4): a sheep running on a part-o-matic's ring, and what every
    /// landing and knock starts with, which the sound layer calls the thud.
    pub const SHEEP_BOING: Self = Self::shared(46);
    /// A sheep grazing (sample 47 of bank 4).
    pub const SHEEP_GRAZES: Self = Self::shared(47);
    /// The part-o-matic watch's warning (sample 48 of bank 4).
    pub const MACHINE_WARNING: Self = Self::shared(48);
    /// Another player's tank beaming in (sample 49 of bank 4).
    pub const BEAMING_WARNING: Self = Self::shared(49);
    /// Something squashed or flattened (sample 50 of bank 4).
    pub const SQUASHED: Self = Self::shared(50);
    /// The Roton's shot in flight (sample 51 of bank 4).
    pub const ROTON_SHOT: Self = Self::shared(51);
    /// The Roton's shot in flight once it has touched something (sample 52 of bank 4).
    pub const ROTON_SHOT_FLAGGED: Self = Self::shared(52);
    /// The Vortex Cannon's shot in flight (sample 53 of bank 4).
    pub const VORTEX_CANNON_SHOT: Self = Self::shared(53);
    /// A magnet that is on (sample 54 of bank 4).
    pub const MAGNET: Self = Self::shared(54);
    /// A fire (sample 55 of bank 4).
    pub const FIRE: Self = Self::shared(55);
    /// The looping sound of transmitter 0 when loose and of a receiver of era 0 or 4 when raised
    /// (sample 56 of bank 4). Sample 58 is the same sound otherwise.
    pub const TRMTR_LOOP_LOOSE: Self = Self::shared(56);
    /// A receiver of era 4 changing state (sample 57 of bank 4).
    pub const TRMTR_OPEN_CLOSE: Self = Self::shared(57);
    /// The holder of a bubble whose reach is above 0 and below 11 map points (sample 63 of
    /// bank 4).
    pub const BUBBLE_HOLDER: Self = Self::shared(63);
    /// A switch turning on (sample 64 of bank 4).
    pub const SWITCH_TURNS_ON: Self = Self::shared(64);
    /// A tank loading cargo (sample 65 of bank 4).
    pub const LOADED: Self = Self::shared(65);
    /// The load sign starting on the pointer's marker (sample 66 of bank 4).
    pub const LOAD_SIGN: Self = Self::shared(66);
    /// The first spoken message, whose rate the others are spoken at (sample 67 of bank 4).
    /// Messages 0 to 10 are samples 67 to 77.
    pub const FIRST_MESSAGE: Self = Self::shared(67);
    /// The spoken message nothing asks for, message 2 (sample 69 of bank 4).
    pub const UNUSED_69: Self = Self::shared(69);
    /// A tank throwing off a part it is overloaded with (sample 78 of bank 4).
    pub const BOINGS: Self = Self::shared(78);
    /// A part that water or slime washes the mud off (sample 79 of bank 4).
    pub const WASHED: Self = Self::shared(79);
    /// A frenzy pickup dropped into a part-o-matic (sample 80 of bank 4).
    pub const FRENZY: Self = Self::shared(80);
    /// A mend pickup dropped into a part-o-matic (sample 81 of bank 4). The sample is silence: what is
    /// heard is the stream `PRTHEAL.WAV` it starts.
    pub const MENDED_SILENT: Self = Self::shared(81);
    /// What sounds like armour going onto a tank (sample 82 of bank 4). Nothing asks for it.
    pub const UNUSED_ARMOUR: Self = Self::shared(82);
    /// A keyboard player's tank going up a rank (sample 83 of bank 4).
    pub const RANK_UP: Self = Self::shared(83);
    /// A keyboard player's tank going down a rank (sample 84 of bank 4).
    pub const RANK_DOWN: Self = Self::shared(84);
    /// A stun pickup dropped into a part-o-matic (sample 85 of bank 4).
    pub const STUN: Self = Self::shared(85);
    /// A `SlowDown`, `IncreaseTankHealth`, `TripleDamage`, `Pacify` or `RepairAll` pickup
    /// used by a tank (sample 86 of bank 4).
    pub const PICKUP_USED: Self = Self::shared(86);
    /// Silence that nothing asks for (sample 87 of bank 4).
    pub const UNUSED_87_SILENT: Self = Self::shared(87);
    /// Silence that nothing asks for (sample 88 of bank 4).
    pub const UNUSED_88_SILENT: Self = Self::shared(88);
    /// A turret opening (sample 89 of bank 4).
    pub const TURRET_OPENS: Self = Self::shared(89);
    /// A turret's main gun firing (sample 90 of bank 4).
    pub const TURRET_MAIN_GUN: Self = Self::shared(90);
    /// A bell (sample 91 of bank 4), which every level's script plays by number, as when the player
    /// gains control of the flyer. No code asks for it by name.
    pub const BELL_RING: Self = Self::shared(91);
    /// A warp out (sample 92 of bank 4): a flyer leaving its copy behind, and a part that runs out.
    pub const WARP_OUT: Self = Self::shared(92);
    /// The click of a message typing out when the first draw is odd (sample 93 of bank 4).
    pub const TYPEWRITER_A: Self = Self::shared(93);
    /// The click of a message typing out when the first draw is even (sample 94 of bank 4).
    pub const TYPEWRITER_B: Self = Self::shared(94);
    /// A turret's top piece in flight (sample 95 of bank 4).
    pub const TURRET_TOP_FLYING: Self = Self::shared(95);
    /// A turret's top piece coming near its goal (sample 96 of bank 4).
    pub const TURRET_TOP_COMES_NEAR: Self = Self::shared(96);
    /// A turret's top piece arriving (sample 97 of bank 4).
    pub const TURRET_TOP_ARRIVES: Self = Self::shared(97);
    /// Something burning (sample 98 of bank 4): the end of the Lava Thrower's shot and of an
    /// Incendiary Cannon's fragment.
    pub const BURN: Self = Self::shared(98);
    /// The sample of bank 4 that plays nothing (sample 100).
    pub const NONE: Self = Self::shared(Self::NO_NUMBER);
}
