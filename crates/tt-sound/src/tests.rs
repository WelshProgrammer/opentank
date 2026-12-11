use super::*;

#[test]
fn the_sound_starts_at_the_shipped_volumes_and_a_pause_takes_both_to_0() {
    let mut sounds = Sounds::new(Banks::default(), Settings::default());
    sounds.start_level(Some(Era::StoneAge));
    assert_eq!(sounds.music().state(), (TrackNumber(6), 37));
    assert!(!sounds.is_speaking());
    sounds.pause();
    assert_eq!(sounds.music().state(), (TrackNumber(6), 0));
    sounds.restore();
    assert_eq!(sounds.music().state(), (TrackNumber(6), 37));
    let mut frames = [[5; 2]; 4];
    sounds.fill(&mut frames, &mut (), &mut ());
    assert_eq!(frames, [[0; 2]; 4], "no track and no sample: silence");
}

/// Files of 4 frames each, which notes each file opened.
#[derive(Default)]
struct Files(Vec<StreamFile>);

impl Streams for Files {
    fn open(&mut self, file: StreamFile) -> Option<Wave> {
        self.0.push(file);
        Some(Wave {
            rate: Sounds::RATE,
            stereo: false,
            data: [1_270; 4].into(),
        })
    }
}

#[test]
fn a_level_plays_its_jingle_for_its_first_winner_and_sample_81_its_stream_over_it() {
    let clip = Clip {
        rate: 8_000,
        data: [0; 8].into(),
    };
    let banks = Banks::of(vec![vec![clip; 100]; 5]);
    let mut sounds = Sounds::new(banks, Settings::default());
    let mut files = Files::default();
    let mut frames = [[0; 2]; 3];
    sounds.start_level(Some(Era::Modern));
    sounds.start_streams(None);
    assert!(!sounds.is_stream_playing());
    assert_eq!(sounds.music().state(), (TrackNumber(8), 37));

    sounds.start_streams(Some(Player::new(1)));
    sounds.start_streams(Some(LOCAL_PLAYER));
    assert!(sounds.is_stream_playing(), "from the pass that finds the winner");
    sounds.fill(&mut frames, &mut (), &mut files);
    let lost = StreamFile::Jingle {
        era: Era::Modern,
        won: false,
    };
    assert_eq!(files.0, [lost], "once, for the first winner: another player");
    assert_eq!(frames, [[950; 2]; 3], "1,270 at 127 under a master volume of 95");
    sounds.music.pass(false, false);
    assert_eq!(
        sounds.music().state(),
        (TrackNumber(8), 36),
        "the music fades under the jingle"
    );

    let heal = Sound {
        sample: Sample::MENDED_SILENT,
        at: (Fixed::ZERO, Fixed::ZERO),
        impact: None,
    };
    let mut output = Output {
        banks: &sounds.banks,
        rand: &mut sounds.rand,
        mixer: &mut sounds.mixer,
    };
    sounds
        .singles
        .play(&heal, (Fixed::ZERO, Fixed::ZERO), &mut output);
    sounds.start_streams(Some(Player::new(1)));
    let mut two = [[0; 2]; 2];
    sounds.fill(&mut two, &mut (), &mut files);
    assert_eq!(files.0, [lost, StreamFile::Heal]);
    assert_eq!(
        two,
        [[950 + 740; 2], [740; 2]],
        "the jingle plays on to its end under the stream that took its place, at 100 of 127"
    );
    assert!(
        sounds.is_stream_playing(),
        "the level's end now waits for this one"
    );
    sounds.pause();
    sounds.fill(&mut two, &mut (), &mut files);
    assert_eq!(two, [[0; 2]; 2], "a pause silences a stream");
    assert!(!sounds.is_stream_playing());

    sounds.start_level(None);
    sounds.start_streams(Some(LOCAL_PLAYER));
    assert!(
        !sounds.is_stream_playing(),
        "the guard is cleared by a pass, and none has run"
    );
    sounds.guard = false;
    sounds.start_level(None);
    sounds.start_streams(Some(LOCAL_PLAYER));
    sounds.fill(&mut frames, &mut (), &mut files);
    let won = StreamFile::Jingle {
        era: Era::StoneAge,
        won: true,
    };
    assert_eq!(
        files.0.last(),
        Some(&won),
        "a level of no era has the stone age's"
    );
}

#[test]
fn a_time_trial_plays_the_jingle_of_its_own_era() {
    let banks = Banks::of(vec![Vec::new(); 5]);
    let mut sounds = Sounds::new(banks, Settings::default());
    let mut files = Files::default();
    sounds.start_level(Some(Era::Modern));
    sounds.start_time_trial(Some(Era::Future));
    assert_eq!(sounds.music().state(), (TrackNumber(10), 37));
    sounds.start_streams(Some(LOCAL_PLAYER));
    sounds.fill(&mut [[0; 2]; 3], &mut (), &mut files);
    let won = StreamFile::Jingle {
        era: Era::Future,
        won: true,
    };
    assert_eq!(files.0, [won]);
}

#[test]
fn a_click_takes_three_draws_for_its_sample_rate_and_volume_and_plays_on_the_speech_channel() {
    let clip = Clip {
        rate: 8_000,
        data: [0; 8].into(),
    };
    let banks = Banks::of(vec![vec![clip; 100]; 5]);
    let mut sounds = Sounds::new(banks, Settings::default());
    sounds.click();
    let play = Play {
        rate: 21_467,
        volume: 89,
        pan: 64,
    };
    assert_eq!(
        sounds.mixer.playing(Channel::Speech),
        Some(play),
        "draws of 41, 18,467 and 6,334: sample 93"
    );
    assert!(sounds.is_speaking());
    let mut again = Rand::default();
    (0..3).for_each(|_| _ = again.draw());
    assert_eq!(sounds.rand, again);
}

#[test]
fn a_front_end_hover_is_sample_3_fifty_times_then_now_and_then_another_that_holds_the_rest_back() {
    let clip = |rate| Clip {
        rate,
        data: [0; 8].into(),
    };
    let mut sounds = Sounds::new(Banks::default(), Settings::default());
    sounds.set_front_end((0..7).map(|sample| clip(1_000 + sample)).collect());
    let rate = |sounds: &Sounds| sounds.mixer.playing(Channel::Speech).map(|play| play.rate);
    sounds.front_end(FrontSound::Refused);
    assert_eq!(rate(&sounds), Some(1_002));
    for _ in 0..50 {
        sounds.front_end(FrontSound::Hover);
        assert_eq!(rate(&sounds), Some(1_003));
    }
    assert_eq!(sounds.rand, Rand::default(), "no draws for the first 50");
    let mut draws = Rand::default();
    let mut hovers = 0;
    while !draws.draw().is_multiple_of(75) {
        hovers += 1;
    }
    let swapped = 1_004 + draws.draw() % 3;
    for _ in 0..hovers {
        sounds.front_end(FrontSound::Hover);
    }
    assert_eq!(rate(&sounds), Some(1_003));
    sounds.front_end(FrontSound::Hover);
    assert_eq!(rate(&sounds), Some(swapped));
    assert_eq!(
        sounds
            .mixer
            .playing(Channel::Speech)
            .map(|play| (play.volume, play.pan)),
        Some((100, 64))
    );
    sounds.front_end(FrontSound::Press);
    assert_eq!(rate(&sounds), Some(swapped), "held back while it plays");
}

/// A track that never ends, every frame of it 1,000.
#[derive(Debug)]
struct Endless;

impl Track for Endless {
    fn read(&mut self, frames: &mut [Frame]) -> usize {
        frames.fill([1_000; 2]);
        frames.len()
    }
}

/// A disc of endless tracks.
struct EndlessDisc;

impl Tracks for EndlessDisc {
    fn open(&mut self, _number: DiscTrack) -> Option<Box<dyn Track>> {
        Some(Box::new(Endless))
    }
}

#[test]
fn shutting_the_sound_down_stops_everything_until_the_front_end_starts_its_music() {
    let clip = Clip {
        rate: Sounds::RATE,
        data: [3_000; 64].into(),
    };
    let mut sounds = Sounds::new(Banks::default(), Settings::default());
    sounds.set_front_end(vec![clip; 8]);
    sounds.start_level(Some(Era::Future));
    sounds.front_end(FrontSound::Release);
    let mut frames = [[0; 2]; 4];
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert!(frames.iter().all(|frame| frame[0] != 0));
    assert!(sounds.is_front_end_playing());

    sounds.shut_down();
    assert!(!sounds.is_front_end_playing() && !sounds.is_stream_playing());
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert_eq!(frames, [[0; 2]; 4], "no sample and no track");
    sounds.menus_pass();
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert_eq!(frames, [[0; 2]; 4], "the menus' pass starts no track");

    sounds.start_menu_music(MenuMusic::Menus);
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert!(frames.iter().all(|frame| frame[0] != 0));
}

#[test]
fn stopping_every_sound_cuts_the_samples_and_the_track_at_once() {
    let clip = Clip {
        rate: Sounds::RATE,
        data: [3_000; 64].into(),
    };
    let mut sounds = Sounds::new(Banks::default(), Settings::default());
    sounds.set_front_end(vec![clip; 8]);
    sounds.start_level(Some(Era::Future));
    sounds.front_end(FrontSound::Release);
    let mut frames = [[0; 2]; 4];
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert!(frames.iter().all(|frame| frame[0] != 0));

    sounds.stop_every_sound();
    assert!(!sounds.is_front_end_playing());
    assert_eq!(sounds.music().state().0, TrackNumber(13));
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert_eq!(frames, [[0; 2]; 4], "no sample and no track, with no fade");
}

#[test]
fn the_sound_opened_again_is_at_full_volume_until_the_settings_are_applied() {
    let clip = Clip {
        rate: Sounds::RATE,
        data: [3_000; 64].into(),
    };
    let mut sounds = Sounds::new(Banks::default(), Settings::default());
    sounds.set_front_end(vec![clip; 8]);
    let click = |sounds: &mut Sounds| {
        sounds.front_end(FrontSound::Release);
        let mut frames = [[0; 2]; 1];
        sounds.fill(&mut frames, &mut (), &mut Files::default());
        frames[0][0]
    };
    let shipped = click(&mut sounds);
    sounds.start_menu_music(MenuMusic::Menus);
    assert_eq!(
        sounds.music().state(),
        (TrackNumber(1), 75),
        "the first menus of a run"
    );

    sounds.shut_down();
    sounds.open_again();
    assert_eq!(sounds.music().state().0, TrackNumber(13));
    let louder = click(&mut sounds);
    assert!(louder > shipped, "{louder} at 127 against {shipped} at 95");
    sounds.start_menu_music(MenuMusic::Menus);
    assert_eq!(sounds.music().state(), (TrackNumber(11), 127));
    sounds.start_level(Some(Era::Modern));
    assert_eq!(sounds.music().state(), (TrackNumber(8), 63));
    assert_eq!(
        sounds.settings(),
        Settings::default(),
        "the settings are written as they were"
    );

    sounds.pause();
    sounds.restore();
    assert_eq!(sounds.music().state(), (TrackNumber(8), 37));
    assert_eq!(click(&mut sounds), shipped);

    sounds.shut_down();
    sounds.open_again();
    sounds.set_effects_volume(75);
    assert_eq!(
        click(&mut sounds),
        shipped,
        "the sound options apply the effects volume"
    );
}

#[test]
fn a_level_loads_the_banks_of_its_era_and_the_shared_bank() {
    let clip = Clip {
        rate: 8_000,
        data: [0; 8].into(),
    };
    let mut banks = Banks::of(vec![vec![clip; 2]; Banks::COUNT]);
    let loaded = |banks: &Banks| (0..6).map(|bank| banks.is_loaded(Bank(bank))).collect::<Vec<_>>();
    assert_eq!(loaded(&banks), [true, true, true, true, true, false]);
    for (era, wanted) in [
        (Era::StoneAge, [true, true, false, false, true]),
        (Era::Medieval, [false, true, true, false, true]),
        (Era::Modern, [false, false, true, true, true]),
        (Era::Future, [false, false, false, true, true]),
    ] {
        banks.load_for(Some(era));
        assert_eq!(loaded(&banks)[..5], wanted, "{era:?}");
    }
    assert!(banks.clip(Sample::CATAPULT_LOB).is_none() && banks.clip(Sample::RIPPER_HIT).is_some());
    banks.speech_only();
    assert_eq!(loaded(&banks)[..5], [false, false, false, false, true]);
    assert!(banks.clip(Sample::shared(0)).is_some());
    let mut sounds = Sounds::new(Banks::of(vec![vec![]; Banks::COUNT]), Settings::default());
    assert_eq!(
        (0..5)
            .map(|bank| sounds.banks.is_loaded(Bank(bank)))
            .collect::<Vec<_>>(),
        [false, false, false, false, true],
        "the game's start loads bank 4 alone"
    );
    sounds.start_level(None);
    assert!(
        !sounds.banks.is_loaded(Bank::STONE_AGE) && sounds.banks.is_loaded(Bank::SHARED),
        "no era bank for no era"
    );
}

#[test]
fn the_music_switches_off_at_once_and_starts_again_and_the_effects_start_nothing_while_off() {
    let clip = Clip {
        rate: Sounds::RATE,
        data: [3_000; 64].into(),
    };
    let mut sounds = Sounds::new(Banks::default(), Settings::default());
    sounds.set_front_end(vec![clip; 8]);
    sounds.start_level(Some(Era::Future));
    let mut frames = [[0; 2]; 4];
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert!(frames.iter().all(|frame| frame[0] != 0), "the track plays");

    sounds.set_music(false);
    assert!(!sounds.settings().music);
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert_eq!(frames, [[0; 2]; 4], "no track");
    sounds.set_music(true);
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert!(frames.iter().all(|frame| frame[0] != 0), "the track again");

    sounds.set_music(false);
    sounds.front_end(FrontSound::Release);
    sounds.set_effects(false);
    assert!(!sounds.settings().effects);
    assert!(sounds.is_front_end_playing(), "the speech channel plays on");
    sounds.stop_every_sound();
    sounds.front_end(FrontSound::Release);
    assert!(!sounds.is_front_end_playing(), "no sample starts");
    sounds.set_effects(true);
    sounds.front_end(FrontSound::Release);
    assert!(sounds.is_front_end_playing());
}

#[test]
fn a_held_level_keeps_its_speech_where_it_was_while_the_front_end_plays_on_its_own_channel() {
    let clip = Clip {
        rate: Sounds::RATE,
        data: [2_000; 64].into(),
    };
    let banks = Banks::of(vec![vec![clip.clone(); 100]; 5]);
    let mut sounds = Sounds::new(banks, Settings::default());
    sounds.set_front_end(vec![clip; 8]);
    sounds.click();
    let spoken = sounds.mixer.playing(Channel::Speech);
    assert!(sounds.is_speaking());

    sounds.hold_level(true);
    sounds.front_end(FrontSound::Release);
    assert!(sounds.is_front_end_playing(), "on the menu's channel");
    assert_eq!(
        sounds.mixer.playing(Channel::Speech),
        spoken,
        "the speech is kept"
    );
    let mut frames = [[0; 2]; 200];
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert!(
        frames[..32].iter().all(|frame| frame[0] != 0),
        "the click is heard"
    );
    assert!(!sounds.mixer.is_playing(Channel::Menu), "and ends");
    assert!(sounds.is_speaking(), "the held speech does not move on");

    sounds.hold_level(false);
    sounds.fill(&mut frames, &mut EndlessDisc, &mut Files::default());
    assert!(!sounds.is_speaking(), "let go, the speech plays to its end");
}
