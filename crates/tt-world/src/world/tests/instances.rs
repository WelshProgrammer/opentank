use tt_formats::era::EraSet;

use super::chrome::{FACES, faced};
use super::machine::{X, Z, machine_among, record};
use super::*;
use crate::effect::{EffectNumber, Explosion, Frames, Picture, Sort};
use crate::local::keys::{KeyCode, Modifiers, Taken};
use crate::material::MaterialNumber;
use crate::sound::Sample;
use crate::world::Instance;
use tt_formats::pickup::PickupType;

fn names(world: &World) -> Vec<&'static str> {
    let name = |instance: &Instance<'_>| match instance {
        Instance::Object(object) if matches!(object.kind(), Kind::Boulder(_)) => "boulder",
        Instance::Object(_) => "transmitter",
        Instance::Sprite(..) => "sprite",
        Instance::Effect(_) => "effect",
    };
    world.instances().iter().map(name).collect()
}

#[test]
fn the_instances_are_walked_from_the_newest_made_with_the_sprites_before_the_transmitters() {
    let pack = Pack::round(&[(575, [-300, 0, -300], [300, 600, 300])]);
    let at = [2 * ONE, ONE, 4 * ONE];
    let (first, second) = (placed(8_192, at, [0, 0]), placed(8_192, at, [0, 0]));
    let sprites = [sprite(2, 5, 16), sprite(7, 7, 50)];
    let transmitter = transmitter_or_receiver(at, 0, 2);
    let arrays: [(Array, &[&[u8]]); 3] = [
        (Array::TransmittersAndReceivers, &[&transmitter]),
        (Array::TerrainSprites, &[&sprites[0], &sprites[1]]),
        (Array::BouldersAndSheep, &[&first, &second]),
    ];
    let mut world = world_of(map(|_, _| 0), &arrays, &[], &pack).unwrap();
    let made = names(&world);
    let transmitters = made.iter().filter(|name| **name == "transmitter").count();
    assert!(transmitters > 0);
    let mut expected = vec!["transmitter"; transmitters];
    expected.extend(["sprite", "sprite", "boulder", "boulder"]);
    expected.extend(["effect"; POINTER_RECORDS]);
    assert_eq!(
        made, expected,
        "array 16 is read after array 2 and before array 17, and the pointer's set-up is the oldest"
    );
    let Instance::Sprite(newest, _) = world.instances()[transmitters] else {
        panic!("a sprite");
    };
    assert_eq!(newest.point(), (7, 7), "the sprite made last is met first");

    let explosion = world.make_explosion(Explosion(0)).unwrap();
    assert_eq!(names(&world)[0], "effect");
    world.sim.effects.free(explosion);

    world.destroy(1);
    world.sweep(&pack.tables());
    world.close_object(0, &pack.tables());
    assert!(
        matches!(world.objects()[1].kind(), Kind::Bubble { .. }),
        "in the number just freed"
    );
    let after = names(&world);
    assert_eq!(after.len(), expected.len(), "the bubble's holder has no instance");
    assert_eq!(
        after[0], "transmitter",
        "the bubble's model is the newest, whatever its number"
    );
    let level = after.len() - POINTER_RECORDS;
    assert_eq!(
        after[level - 1],
        "boulder",
        "and the oldest of the level is met last of it"
    );
}

#[test]
fn only_a_maker_that_sets_bit_0_lets_its_picture_animation_show() {
    let pack = Pack::new(&[]);
    let mut world = world_of(map(|_, _| 0), &[], &[], &pack).unwrap();
    let explosion = world.make_explosion(Explosion(0)).unwrap();
    let model = world.make_model(575, 5, None).unwrap();
    world.change_effect(model, |effect| effect.picture = Picture::start(3));
    let frame = |world: &World, number: EffectNumber| world.effects().get(number).unwrap().frame();
    assert_eq!(
        frame(&world, explosion),
        Some(142),
        "animation 3 starts at frame 142"
    );
    assert_eq!(
        frame(&world, model),
        None,
        "`make_model` alone leaves the bit clear"
    );
    world.change_effect(model, |effect| effect.show_picture(3));
    assert_eq!(frame(&world, model), Some(142));
    world.change_effect(model, |effect| effect.picture = None);
    let effect = world.effects().get(model).unwrap();
    assert_eq!((effect.frames, effect.frame()), (Frames::Shown, None));
}

#[test]
fn every_pickup_turns_in_the_frames_of_the_repeating_animation_of_its_type() {
    let pack = Pack::round(&[]);
    let at = [6 * ONE, 4 * ONE, 6 * ONE];
    let records: Vec<Vec<u8>> = (0..12).map(|kind| tanks::placed_pickup(kind, at)).collect();
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 2), &[(Array::Pickups, &records)], &[], &pack).unwrap();
    let started: Vec<_> = world
        .objects()
        .iter()
        .map(|object| object.picture().map(|picture| picture.number))
        .collect();
    let numbers = [72, 73, 74, 75, 76, 77, 94, 78, 79, 80, 81, 82];
    assert_eq!(started, numbers.map(Some));
    let firsts = [491, 501, 506, 516, 526, 536, 546, 556, 566, 576, 586, 596];
    let frames = |world: &World| world.objects().iter().map(Object::frame).collect::<Vec<_>>();
    assert_eq!(frames(&world), firsts.map(Some));
    world.step(&pack.tables());
    let one_step = [492, 502, 506, 516, 526, 537, 546, 557, 567, 577, 586, 596];
    assert_eq!(frames(&world), one_step.map(Some), "a frame lasts 1 or 2 steps");
    world.step(&pack.tables());
    assert_eq!(frames(&world)[2], Some(507));
    for _ in 2..20 {
        world.step(&pack.tables());
    }
    assert_eq!(
        frames(&world),
        firsts.map(Some),
        "each starts again after 5, 10 or 20 steps"
    );

    let dropped = create::pickup(PickupType::Freeze, &pack.tables()).unwrap();
    assert_eq!(
        dropped.frame(),
        Some(536),
        "a pickup no record places turns as well"
    );
}

#[test]
fn pickups_switches_and_some_projectiles_are_made_with_bit_0() {
    let pack = Pack::round(&[]);
    let at = [6 * ONE, 4 * ONE, 6 * ONE];
    let (pickup, switch, boulder) = (
        tanks::placed_pickup(4, at),
        switch(0, at, 0),
        placed(8_192, at, [0, 0]),
    );
    let arrays: [(Array, &[&[u8]]); 3] = [
        (Array::BouldersAndSheep, &[&boulder]),
        (Array::Pickups, &[&pickup]),
        (Array::Switches, &[&switch]),
    ];
    let world = world_of(map(|_, _| 2), &arrays, &[], &pack).unwrap();
    let shown: Vec<_> = world
        .objects()
        .iter()
        .map(|object| (matches!(object.kind(), Kind::Boulder(_)), object.frames))
        .collect();
    assert_eq!(
        shown,
        [
            (true, Frames::Hidden),
            (false, Frames::Shown),
            (false, Frames::Shown)
        ]
    );
    let frames: Vec<_> = world.objects().iter().map(Object::frame).collect();
    assert_eq!(
        frames,
        [None, Some(526), Some(606)],
        "the pickup starts animation 76 for its type 4, and the switch 83, the off one of kind 0"
    );

    let mut world = shots::two_tanks(&pack, 3);
    let mut made = |number: u8| {
        let shot = shots::shot_at(&mut world, &pack, number, NEAR_CORNER);
        let object = &world.objects()[shot];
        (object.frames, object.frame().is_some())
    };
    assert_eq!(
        made(3),
        (Frames::Shown, true),
        "the makers with a picture animation start animation 18"
    );
    assert_eq!(
        made(29),
        (Frames::Shown, true),
        "the maker of projectile 29 starts animation 19"
    );
    assert_eq!(made(1), (Frames::Hidden, false));
}

#[test]
fn home_sends_the_crane_to_its_part_o_matic_and_leaves_a_copy_of_the_flyer() {
    let crane = crane(X + 6 * ONE, Z + 3 * ONE, 0);
    let others: [(Array, &[&[u8]]); 1] = [(Array::Cranes, &[&crane])];
    let mut made = machine_among(&record(0, 1, &[]), &others);
    made.pack.models = faced().models;
    let tables = made.pack.tables();
    let ours = made.world.sim.cranes[0];
    let [flyer, carrier, magnet] = [ours.flyer, ours.carrier, ours.magnet].map(ObjectNumber::index);
    let flyer_world = made.world.objects()[flyer].world;

    let plain = |code: KeyCode| Taken {
        code,
        modifiers: Modifiers::empty(),
    };
    made.world.key(plain(KeyCode::Other), &tables);
    for modifiers in [Modifiers::SHIFT, Modifiers::CTRL, Modifiers::LEFT_ALT] {
        let code = KeyCode::Home;
        made.world.key(Taken { code, modifiers }, &tables);
    }
    assert!(
        since_set_up(&made.world).is_empty(),
        "a modifier bit makes another code"
    );
    made.world.key(plain(KeyCode::Home), &tables);

    let [x, _, z] = made.world.objects()[made.machine].world.translation();
    let [cx, _, cz] = made.world.objects()[carrier].world.translation();
    assert_eq!((cx, cz), (x, z), "the carrier stands over the part-o-matic");
    for object in [flyer, carrier, magnet] {
        assert_eq!(
            made.world.objects()[object].material().number(),
            Some(MaterialNumber::GROWS_BACK)
        );
    }
    let (_, copy) = since_set_up(&made.world)
        .into_iter()
        .next()
        .expect("the flyer's copy");
    assert_eq!(
        Some(copy.model),
        made.world.objects()[flyer].type_number().map(TypeNumber::get)
    );
    assert_eq!(copy.matrix, flyer_world);
    let Sort::Model(model) = copy.sort else {
        panic!("a model effect");
    };
    assert_eq!((model.life, model.growth.is_some()), (5, true));
    assert_eq!(
        copy.retexture.covered(),
        None,
        "no chrome for a player of the stone age"
    );
    let sounds: Vec<_> = made.world.sounds().iter().map(|sound| sound.sample).collect();
    assert_eq!(sounds, [Sample::WARP_OUT]);

    made.world.sim.player_eras[0] = Some(EraSet::Future);
    assert!(made.world.return_crane(&tables));
    let (_, chromed) = since_set_up(&made.world).into_iter().next().unwrap();
    assert_eq!(chromed.retexture.covered(), Some(FACES), "every face at once");
}

#[test]
fn a_crane_with_no_part_o_matic_stays_where_it_is() {
    let pack = Pack::new(&[]);
    let record = crane(5 * ONE, 3 * ONE, 0);
    let mut world = world_of(map(|_, _| 2), &[(Array::Cranes, &[&record])], &[player(0)], &pack).unwrap();
    let before = world.clone();
    assert!(!world.return_crane(&pack.tables()));
    assert_eq!(world, before);
}

/// The effect record of sprite `index`.
fn record_of(world: &World, index: usize) -> &crate::effect::Effect {
    let record = world.sprites()[index].record().expect("a sprite has a record");
    world.effects().get(record).unwrap()
}

#[test]
fn a_sprite_of_type_112_plays_its_animation_from_its_first_step_and_one_of_type_88_under_a_flyer() {
    let pack = Pack::new(&[(349, [-300, -100, -300], [300, 150, 300])]);
    let sprites = [
        sprite(5, 3, 112),
        sprite(5, 3 + 1, 88),
        sprite(20, 20, 88),
        sprite(1, 1, 16),
    ];
    let sprites: Vec<&[u8]> = sprites.iter().map(Vec::as_slice).collect();
    let crane = crane(5 * ONE, 3 * ONE, 0);
    let arrays: [(Array, &[&[u8]]); 2] = [(Array::Cranes, &[&crane]), (Array::TerrainSprites, &sprites)];
    let mut world = world_of(super::machine::wide_map(), &arrays, &[player(0)], &pack).unwrap();
    let running = |world: &World| -> Vec<_> {
        (0..4)
            .map(|index| {
                let record = record_of(world, index);
                (record.picture.map(|picture| picture.number), record.frame())
            })
            .collect()
    };
    assert_eq!(running(&world), [(None, None); 4]);
    world.step(&pack.tables());
    assert_eq!(
        running(&world),
        [
            (Some(53), Some(382)),
            (Some(52), Some(377)),
            (None, None),
            (None, None)
        ],
        "the flyer is over the point beside its own and far from the third sprite"
    );
}

#[test]
fn a_sprite_of_type_78_throws_an_effect_off_at_the_last_frame_of_its_animation() {
    let pack = Pack::new(&[]);
    let records = [sprite(2, 5, 78)];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 0), &[(Array::TerrainSprites, &records)], &[], &pack).unwrap();
    let mut starts = 0;
    for _ in 0..600 {
        let was_idle = record_of(&world, 0).picture.is_none();
        world.step(&pack.tables());
        let record = record_of(&world, 0);
        if was_idle && record.picture.is_some() {
            starts += 1;
            assert_eq!(record.frame(), Some(371), "animation 51 and bit 0");
        }
    }
    assert!((5..60).contains(&starts), "34 steps in 1,000 start it: {starts}");

    while record_of(&world, 0).frame() != Some(375) {
        world.step(&pack.tables());
    }
    let made = since_set_up(&world).len();
    world.step(&pack.tables());
    assert_eq!(record_of(&world, 0).frame(), Some(376));
    assert_eq!(
        since_set_up(&world).len(),
        made + 1,
        "one effect at the last frame"
    );
    let at = record_of(&world, 0).position();
    let (_, thrown) = since_set_up(&world).into_iter().next().unwrap();
    assert_eq!(thrown.sort, Sort::Explosion(5));
    assert_eq!(thrown.position(), [at[0], at[1] + 32_768, at[2]]);
    assert_eq!((thrown.velocity, thrown.drawing), ([0, 32_768, 0], 24_585));
    assert!([5, 2, 3].contains(&thrown.shade_row));
    let sounds: Vec<_> = world.sounds().iter().map(|sound| sound.sample).collect();
    assert_eq!(sounds, [Sample::SPRITE_BURST]);
}

#[test]
fn a_sprite_set_alight_takes_its_hits_with_a_fire_beside_it_until_the_last() {
    let pack = Pack::new(&[]);
    let records = [sprite(2, 5, 16)];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 0), &[(Array::TerrainSprites, &records)], &[], &pack).unwrap();
    assert!(world.light_sprite(0, 3, 2, 100));
    let fires = |world: &World| {
        let fire =
            |(_, effect): (EffectNumber, &crate::effect::Effect)| matches!(effect.sort, Sort::Fire { .. });
        since_set_up(world)
            .into_iter()
            .filter(|entry| fire(*entry))
            .count()
    };
    assert_eq!(fires(&world), 1);
    let mut strengths = Vec::new();
    for _ in 0..11 {
        world.step(&pack.tables());
        strengths.push(world.sprites()[0].strength());
    }
    assert_eq!(
        strengths,
        [1_024, 1_024, 924, 924, 924, 824, 824, 824, 724, 724, 724],
        "a hit of 100 every 3 steps, 3 times"
    );
    assert!(
        !world.sprites()[0]
            .bits()
            .contains(crate::sprite::SpriteBits::BURNING)
    );
    assert!(
        world.sprites()[0].is_see_through(),
        "a burn is a hit like any other"
    );
    for _ in 0..3 {
        world.step(&pack.tables());
    }
    assert_eq!(fires(&world), 0, "the fire goes once the sprite stops burning");
}
