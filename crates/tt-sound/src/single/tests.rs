use std::sync::Arc;

use tt_world::sound::REACH;

use tt_world::sound::Bank;

use super::*;
use crate::bank::Clip;

const RATE: i32 = 8_000;
const HERE: (Fixed, Fixed) = (Fixed(0), Fixed(0));
const FAR: (Fixed, Fixed) = (Fixed(REACH), Fixed(0));

/// The numbers a generator seeded with 1 gives first.
const DRAWS: [i32; 6] = [41, 18_467, 6_334, 26_500, 19_169, 15_724];

/// Five banks of 100 samples each, all at 8,000 Hz.
fn banks() -> Banks {
    let clip = Clip {
        rate: 8_000,
        data: Arc::from([100_i16; 64]),
    };
    Banks::of(vec![vec![clip; 100]; 5])
}

/// What plays the sounds of a test: every sound goes to a mixer of its own, so it takes
/// channel 0.
struct Player {
    banks: Banks,
    rand: Rand,
    singles: Singles,
    mixer: Mixer,
}

impl Player {
    fn new() -> Self {
        Self {
            banks: banks(),
            rand: Rand::default(),
            singles: Singles::default(),
            mixer: Mixer::new(8_000),
        }
    }

    fn sound(&mut self, sound: &Sound) {
        let mut output = Output {
            banks: &self.banks,
            rand: &mut self.rand,
            mixer: &mut self.mixer,
        };
        self.singles.play(sound, HERE, &mut output);
    }

    /// Plays `sample` at `at` on a mixer with nothing playing and gives how each channel
    /// then plays.
    fn play_at(&mut self, sample: Sample, at: (Fixed, Fixed)) -> Vec<Play> {
        self.mixer = Mixer::new(8_000);
        self.sound(&Sound {
            sample,
            at,
            impact: None,
        });
        self.heard()
    }

    fn play(&mut self, sample: Sample) -> Vec<Play> {
        self.play_at(sample, HERE)
    }

    fn knock(&mut self, routine: ImpactRoutine, sample: Sample, strength: i32) -> Vec<Play> {
        self.mixer = Mixer::new(8_000);
        self.sound(&Sound {
            sample,
            at: HERE,
            impact: Some(Impact {
                routine,
                strength: Fixed(strength),
            }),
        });
        self.heard()
    }

    fn heard(&self) -> Vec<Play> {
        (0..Mixer::SINGLES)
            .filter_map(|channel| self.mixer.playing(Channel::Single(channel)))
            .collect()
    }
}

fn plain(rate: i32, volume: u8) -> Play {
    Play {
        rate: u32::try_from(rate).unwrap(),
        volume,
        pan: 63,
    }
}

#[test]
fn a_sound_at_the_listener_is_full_and_its_rate_is_varied_up_then_down() {
    let mut player = Player::new();
    assert_eq!(
        player.play(Sample::new(Bank::MODERN, 0)),
        [plain(RATE + DRAWS[0] % 250, 127)]
    );
    assert_eq!(
        player.play(Sample::new(Bank::MODERN, 0)),
        [plain(RATE - DRAWS[1] % 250, 127)]
    );
    assert_eq!(
        player.play(Sample::new(Bank::MODERN, Sample::NO_NUMBER)),
        [],
        "sample 100 plays nothing"
    );
    assert_eq!(
        player.play(Sample::new(Bank::FRONT_END, 0)),
        [],
        "there is no bank 5"
    );
    assert_eq!(
        player.play_at(Sample::new(Bank::MODERN, 0), FAR),
        [],
        "2,097,151 away is too far"
    );
    let east = (Fixed(REACH / 2), Fixed(0));
    let heard = player.play_at(Sample::new(Bank::MODERN, 0), east);
    assert_eq!(
        (heard[0].volume, heard[0].pan),
        (64, 95),
        "half way out, to the right"
    );
}

#[test]
fn the_cases_of_banks_0_and_1_and_the_samples_that_keep_their_rate() {
    let mut player = Player::new();
    assert_eq!(
        player.play(Sample::ALARM_BELL),
        [plain(RATE, 127)],
        "sample 18 keeps its own rate"
    );
    assert_eq!(player.play(Sample::MAGNET_SWITCHED), [plain(RATE, 63)]);
    assert_eq!(player.play(Sample::PART_FITTED), [plain(RATE, 63)]);
    assert_eq!(player.play(Sample::GOES_IN), [plain(RATE, 127)]);
    assert_eq!(player.rand, Rand::default(), "and draws nothing");

    assert_eq!(player.play(Sample::CATAPULT_LOB).len(), 1);
    assert_eq!(player.play(Sample::CATAPULT_LOB), [], "once a pass");
    player.singles.pass();
    assert_eq!(player.play(Sample::CATAPULT_LOB).len(), 1);
    let volumes = |heard: Vec<Play>| heard.iter().map(|play| play.volume).collect::<Vec<_>>();
    assert_eq!(volumes(player.play(Sample::PTERODACTYL_WINGBEAT)), [15]);
    assert_eq!(volumes(player.play(Sample::DRAGON_WINGBEAT)), [15]);
    assert_eq!(
        volumes(player.play(Sample::SPRITE_BURST)),
        [14],
        "15, less a quarter of what is above 10"
    );
}

#[test]
fn the_cases_of_bank_4() {
    let mut player = Player::new();
    let volumes = |heard: Vec<Play>| heard.iter().map(|play| play.volume).collect::<Vec<_>>();
    assert_eq!(volumes(player.play(Sample::WATER_SPLASH)), [63]);
    assert_eq!(volumes(player.play(Sample::SWITCH_TURNS_ON)), [63]);
    assert_eq!(volumes(player.play(Sample::ACID_BURN)), [31]);
    assert_eq!(volumes(player.play(Sample::LOAD_SIGN)), [31]);
    for sample in [
        Sample::EXPLODE_SOFT,
        Sample::EXPLODE_LOUD_1,
        Sample::EXPLODE_LOUD_2,
        Sample::ROCK_CRASH,
    ] {
        assert_eq!(player.play(sample).len(), 1);
        assert_eq!(player.play(sample), [], "{sample:?} once a pass");
    }
    let pants = [Sample::SHEEP_PANT_ON_FRAME_5, Sample::SHEEP_PANT_ON_FRAME_1];
    let pairs: Vec<usize> = [pants; 3]
        .as_flattened()
        .iter()
        .map(|sample| player.play(*sample).len())
        .collect();
    assert_eq!(
        pairs,
        [1, 1, 1, 1, 0, 0],
        "the two pants four times a pass between them"
    );
    player.singles.pass();
    assert_eq!(volumes(player.play(Sample::SHEEP_PANT_ON_FRAME_5)), [63]);

    assert_eq!(
        volumes(player.play(Sample::SHEEP_LANDING)),
        [110],
        "held to 110 with no flag"
    );
    assert_eq!(
        volumes(player.play(Sample::GLOOP)),
        [0],
        "the byte c is 0 until an impact sets it"
    );
    let always = player.play_at(Sample::RANK_UP, FAR);
    assert_eq!((always[0].volume, always[0].pan), (100, 64));
    let near = player.play_at(Sample::TURRET_TOP_COMES_NEAR, FAR);
    assert_eq!(
        (near[0].volume, near[0].pan),
        (127, 127),
        "distance 0, wherever it is"
    );
    assert_eq!(
        player.play(Sample::TURRET_OPENS).len(),
        2,
        "sample 8 of bank 3 plays first"
    );
}

#[test]
fn a_sheep_grazing_plays_one_time_in_three() {
    let mut player = Player::new();
    let volumes: Vec<Vec<u8>> = (0..4)
        .map(|_| {
            player
                .play(Sample::SHEEP_GRAZES)
                .iter()
                .map(|play| play.volume)
                .collect()
        })
        .collect();
    assert_eq!(
        volumes,
        [vec![], vec![], vec![], vec![31]],
        "each try draws for its rate and then for the case: 18,467, 26,500 and 15,724 leave 2, 1 and 1, \
         and 29,358 leaves 0"
    );
}

#[test]
fn the_thud_is_quieter_and_lower_when_one_played_lately_and_plays_once_in_four_passes() {
    let mut player = Player::new();
    for _ in 0..200 {
        player.singles.pass();
    }
    let first = player.play(Sample::SHEEP_BOING);
    let varied = RATE + DRAWS[0] % 250;
    assert_eq!(
        first,
        [plain(varied - 8 * 110, 2)],
        "(127 − 110) / 8 after 110 passes or more"
    );
    assert_eq!(player.play(Sample::SHEEP_BOING), [], "the wait is 4");
    for _ in 0..3 {
        player.singles.pass();
        assert_eq!(player.play(Sample::SHEEP_BOING), []);
    }
    player.singles.pass();
    let again = player.play(Sample::SHEEP_BOING);
    assert_eq!(again[0].volume, 15, "one pass since the last try: (127 − 1) / 8");
}

#[test]
fn the_impact_routines_set_c_and_play_the_thud_before_their_sample() {
    let mut player = Player::new();
    assert_eq!(
        player.knock(ImpactRoutine::Landing, Sample::SHEEP_LANDING, 7_499),
        []
    );
    let landed = player.knock(ImpactRoutine::Landing, Sample::SHEEP_LANDING, 2 * 65_536);
    let volumes: Vec<u8> = landed.iter().map(|play| play.volume).collect();
    assert_eq!(
        volumes,
        [31, 64],
        "the thud at a quarter, and c is 64 at full strength"
    );
    assert_eq!(
        landed[1].rate,
        u32::try_from(RATE - DRAWS[1] % 250 - 8 * 64).unwrap()
    );
    assert_eq!(
        player
            .knock(ImpactRoutine::Landing, Sample::SHEEP_LANDING, 20_000)
            .len(),
        1,
        "a c of 19 is below 30: the thud alone"
    );
    let knocked = player.knock(ImpactRoutine::Knock, Sample::SHEEP_BAA, 100);
    assert_eq!(knocked[1].volume, 35, "held to 35 at least");
    assert_eq!(
        player.knock(ImpactRoutine::Bounce, Sample::DROP_ON_STONE, 7_499),
        []
    );
    let bounced = player.knock(ImpactRoutine::Bounce, Sample::DROP_ON_STONE, 9 * 65_536);
    assert_eq!(bounced.len(), 1, "no thud");
    assert_eq!(bounced[0].volume, 80, "c is raised to 80");
    let sheep = player.knock(ImpactRoutine::Bounce, Sample::SHEEP_BAA, 9 * 65_536);
    assert_eq!(sheep[0].volume, 80, "the landing's flag with c at 80");

    let surface = Sound {
        sample: Sample::DROP_ON_DIRT,
        at: HERE,
        impact: Some(Impact {
            routine: ImpactRoutine::Surface,
            strength: Fixed(32_768),
        }),
    };
    player.mixer = Mixer::new(8_000);
    player.sound(&surface);
    assert_eq!(player.heard()[0].volume, 64, "c is 64 at half strength");
    assert_eq!(
        player.play(Sample::DROP_ON_DIRT)[0].volume,
        64,
        "and stays for the sounds that follow"
    );
}

#[test]
fn a_sound_takes_the_first_free_channel_or_that_of_the_farthest_sound() {
    let mut player = Player::new();
    let mut output = Output {
        banks: &player.banks,
        rand: &mut player.rand,
        mixer: &mut player.mixer,
    };
    let at = |distance: i32| Sound {
        sample: Sample::new(Bank::MODERN, 0),
        at: (Fixed(distance), Fixed(0)),
        impact: None,
    };
    for channel in 0..7 {
        player
            .singles
            .play(&at(16_384 * (channel + 1)), HERE, &mut output);
    }
    let volumes = |mixer: &Mixer| -> Vec<u8> {
        (0..Mixer::SINGLES)
            .map(|channel| mixer.playing(Channel::Single(channel)).unwrap().volume)
            .collect()
    };
    assert_eq!(volumes(output.mixer), [126, 125, 124, 123, 122, 121, 120]);
    player.singles.play(&at(16_384 * 20), HERE, &mut output);
    assert_eq!(
        volumes(output.mixer)[6],
        120,
        "a sound farther than all seven is dropped"
    );
    player.singles.play(&at(0), HERE, &mut output);
    assert_eq!(volumes(output.mixer), [126, 125, 124, 123, 122, 121, 127]);
}

#[test]
fn a_cry_plays_sample_46_at_the_place_the_last_part_o_matic_stored() {
    let far = (Fixed(10 * 65_536), Fixed(-6 * 65_536));
    let cry = |player: &mut Player| {
        player.mixer = Mixer::new(8_000);
        player.sound(&Sound {
            sample: Sample::SHEEP_BOING,
            at: far,
            impact: Some(Impact {
                routine: ImpactRoutine::Cry,
                strength: Fixed::ZERO,
            }),
        });
        player.heard()
    };
    assert_eq!(
        cry(&mut Player::new()),
        Player::new().play(Sample::SHEEP_BOING),
        "at 0 to start with"
    );
    let mut player = Player::new();
    player
        .singles
        .store_cry_place((Fixed(-20 * 65_536), Fixed(3 * 65_536)));
    let heard = cry(&mut player);
    assert_eq!(
        heard,
        Player::new().play_at(Sample::SHEEP_BOING, (Fixed(-20 * 65_536), Fixed(3 * 65_536)))
    );
    assert_ne!(
        heard,
        Player::new().play_at(Sample::SHEEP_BOING, far),
        "the sound's own place is not used"
    );
}

#[test]
fn a_sample_its_bank_lacks_and_a_bank_past_the_five_are_each_warned_of_once() {
    let mut player = Player::new();
    let ((), logs) = tt_formats::testutil::logged(|| {
        for _ in 0..2 {
            player.play(Sample::new(Bank::MODERN, 150));
            player.play(Sample::new(Bank::FRONT_END, 0));
        }
    });
    let warnings: Vec<_> = logs
        .iter()
        .filter(|log| log.level == tracing::Level::WARN)
        .collect();
    let fields = |at: usize| ["message", "bank"].map(|name| warnings[at].field(name));
    assert_eq!(warnings.len(), 2, "{warnings:#?}");
    assert_eq!(
        fields(0),
        [
            Some("An unknown sample ID: 150 was wanted but is not implemented"),
            Some("2")
        ]
    );
    assert_eq!(
        fields(1),
        [
            Some("An unknown sample ID: 0 was wanted but is not implemented"),
            Some("5")
        ]
    );
}
