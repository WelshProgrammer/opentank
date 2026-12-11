use super::*;
use crate::drive::SquareBits;
use crate::sound::ImpactRoutine;
use crate::sound::Sample;
use tt_formats::liquid::Liquid;

/// A world of flat ground with a sprite of type 16 on map point (2, 5) and a loose part at
/// `position`.
fn beside_sprite(pack: &Pack, position: [i32; 3]) -> World {
    let sprites = [sprite(2, 5, 16)];
    let sprites: Vec<&[u8]> = sprites.iter().map(Vec::as_slice).collect();
    let part = loose_part(Flags::empty(), position, [0; 3], 0, 0);
    let arrays = [
        (Array::TerrainSprites, &sprites[..]),
        (Array::LooseParts, &[&part[..]][..]),
    ];
    world_of(map(|_, _| 0), &arrays, &[], pack).unwrap()
}

const MIDDLE: [i32; 3] = [2 * ONE + ONE / 2, ONE / 4, 5 * ONE + ONE / 2];

#[test]
fn a_map_point_gives_the_number_of_the_sprite_in_use_on_it() {
    let pack = Pack::new(&[]);
    let sprites = [sprite(2, 5, 16), sprite(35, 0, 16), sprite(33, 1, 16)];
    let sprites: Vec<&[u8]> = sprites.iter().map(Vec::as_slice).collect();
    let arrays = [(Array::TerrainSprites, &sprites[..])];
    let mut world = world_of(map_of(40, |_, _| 0), &arrays, &[], &pack).unwrap();
    assert_eq!(world.sprite_number_at((35, 0)), 1);
    assert_eq!(world.sprite_number_at((33, 0)), 65_535);
    world.sim.sprites[1].harm(i16::MAX);
    world.sim.sprites[1].free_destroyed();
    assert_eq!(world.sprite_number_at((35, 0)), 65_535, "freed");
}

#[test]
fn a_mover_finds_a_sprite_under_its_box_that_is_near_and_tall_enough() {
    let pack = Pack::new(&[]);
    let world = beside_sprite(&pack, MIDDLE);
    assert_eq!(world.sprite_hit(0), Some(0));
    let top = world.sprites()[0].heights().1.0;
    let above = [MIDDLE[0], top + ONE, MIDDLE[2]];
    assert_eq!(beside_sprite(&pack, above).sprite_hit(0), None, "above its top");
    let away = [4 * ONE + ONE / 2, ONE / 4, 5 * ONE + ONE / 2];
    assert_eq!(beside_sprite(&pack, away).sprite_hit(0), None, "two points away");
}

#[test]
fn a_part_that_meets_a_sprite_goes_back_and_bounces_off_it_with_half_its_speed() {
    let pack = Pack::new(&[]);
    let mut world = beside_sprite(&pack, MIDDLE);
    let start = [MIDDLE[0] - ONE / 4, MIDDLE[1], MIDDLE[2]];
    world.sim.objects[0].copy.position = start.map(Fixed);
    world.sim.objects[0].velocity = [ONE, 0, 0].map(Fixed);
    world.local.sounds.clear();
    world.meet_sprite(0, 0, &pack.tables());
    let object = &world.objects()[0];
    assert_eq!(object.position().map(|part| part.0), start);
    assert!(object.flags().contains(Flags::TOUCHED));
    let [x, y, z] = object.velocity().map(|part| part.0);
    let speed = f64::from(x).hypot(f64::from(y)).hypot(f64::from(z));
    assert!(x < 0, "back the way it came: {x}");
    assert!(
        (speed - f64::from(ONE / 2)).abs() < 256.0,
        "at half the speed: {speed}"
    );
    assert!(z.abs() < 64);
    let heard: Vec<_> = world
        .sounds()
        .iter()
        .map(|sound| (sound.sample, sound.impact.map(|impact| impact.routine)))
        .collect();
    assert_eq!(heard, [(Sample::DROP_ON_STONE, Some(ImpactRoutine::Bounce))]);
}

#[test]
fn a_freed_sprite_leaves_its_square_open_and_cannot_be_hit() {
    let pack = Pack::new(&[]);
    let mut world = beside_sprite(&pack, MIDDLE);
    let marked = |world: &World| world.sim.driving.squares.at((2, 5)).contains(SquareBits::SPRITE);
    world.sim.driving.squares.set_sprite((2, 5));
    assert!(marked(&world));
    assert!(world.sim.sprites[0].harm(i16::MAX));
    let record = world.sprites()[0].record().unwrap();
    world.step_sprites();
    assert!(!marked(&world));
    assert_eq!(world.sprite_hit(0), None);
    assert!(
        world.sim.effects.get(record).is_some(),
        "the effect stays until the effects pass"
    );
    world.step(&pack.tables());
    assert!(world.sim.effects.get(record).is_none(), "and is freed by it");
    assert_eq!(
        world.sprites()[0].record(),
        Some(record),
        "the sprite keeps the number"
    );
}

/// A pack in which every projectile hits for 100 in the seventh place and 40 in the third,
/// with the blast radius `blast`.
fn shots_pack(blast: i32) -> Pack {
    super::shots::pack_of(|_| (ONE / 2, blast, [0, 0, 40, 0, 0, 0, 100]))
}

/// A tank with a weapon on (2, 2) and a sprite of type 50 on (0, 7), and projectile `n`
/// thrown by the tank at the sprite's point, moving at a quarter of a point a step in x.
fn shot_at_sprite(pack: &Pack, n: u8) -> (World, usize) {
    let mut world = super::weapons::armed_among(pack, &[(NEAR_CORNER, 3)], &[(0, 7, 50)]);
    let at = [ONE / 2, ONE / 4, 7 * ONE + ONE / 2];
    let shot = super::shots::shot_at(&mut world, pack, n, at);
    world.sim.objects[shot].velocity = [ONE / 4, 0, 0].map(Fixed);
    world.local.sounds.clear();
    (world, shot)
}

fn freed(world: &World, index: usize) -> bool {
    world.objects()[index].flags().contains(Flags::DESTROYED) || world.objects()[index].is_gone()
}

#[test]
fn a_projectile_with_no_blast_is_freed_hits_the_sprite_and_bounces() {
    let pack = shots_pack(0);
    let (mut world, shot) = shot_at_sprite(&pack, 1);
    world.meet_sprite(shot, 0, &pack.tables());
    assert!(freed(&world, shot));
    assert_eq!(
        world.sprites()[0].strength(),
        1_024 - 100,
        "the seventh value alone"
    );
    let (pack, (mut world, shot)) = {
        let pack = shots_pack(ONE);
        let made = shot_at_sprite(&pack, 1);
        (pack, made)
    };
    world.meet_sprite(shot, 0, &pack.tables());
    assert!(freed(&world, shot));
    assert_eq!(
        world.sprites()[0].strength(),
        1_024,
        "a blast does the harm instead"
    );
}

#[test]
fn a_slab_sets_the_sprite_alight_by_its_strength_over_the_third_value_or_hits_one_that_burns() {
    let pack = shots_pack(0);
    let (mut world, shot) = shot_at_sprite(&pack, 14);
    let effects = world.sim.effects.iter().count();
    world.meet_sprite(shot, 0, &pack.tables());
    assert!(freed(&world, shot));
    assert!(world.sprites()[0].is_burning());
    assert_eq!(world.sprites()[0].fire(), (26, 20, 40), "1,024 over 40, plus 1");
    assert_eq!(world.sprites()[0].strength(), 1_024, "set alight and not hit");
    let rising = world
        .sim
        .effects
        .iter()
        .filter(|(_, effect)| effect.velocity == [0, 6_553, 0])
        .count();
    assert!(
        world.sim.effects.iter().count() > effects && rising == 1,
        "smoke rising at 6,553"
    );

    let (mut world, shot) = shot_at_sprite(&pack, 14);
    assert!(world.light_sprite(0, 1, 0, 0));
    world.meet_sprite(shot, 0, &pack.tables());
    assert_eq!(
        world.sprites()[0].strength(),
        1_024 - 100,
        "a burning sprite is hit"
    );
}

#[test]
fn a_ripper_shot_passes_through_with_a_sound_and_hits_the_sprite() {
    let pack = shots_pack(0);
    let (mut world, shot) = shot_at_sprite(&pack, 36);
    let before = world.objects()[shot].position()[0].0;
    world.meet_sprite(shot, 0, &pack.tables());
    assert!(!freed(&world, shot));
    let back = world.objects()[shot].copy.position[0].0;
    assert_eq!(
        world.objects()[shot].position()[0].0,
        back + ONE / 4,
        "on by its velocity"
    );
    assert_ne!(before, back + ONE / 4);
    let heard: Vec<_> = world.sounds().iter().map(|sound| sound.sample).collect();
    assert_eq!(heard, [Sample::RIPPER_HIT]);
    assert_eq!(world.sprites()[0].strength(), 1_024 - 100);
}

#[test]
fn a_drop_of_any_liquid_but_lava_puts_a_burning_sprite_out() {
    let pack = shots_pack(0);
    for (liquid, burns) in [
        (Some(Liquid::Water), false),
        (Some(Liquid::Lava), true),
        (None, false),
    ] {
        let (mut world, shot) = shot_at_sprite(&pack, 1);
        world.sim.objects[shot].kind = Kind::Drop(crate::object::Drop {
            liquid,
            shedder_parent: None,
        });
        assert!(world.light_sprite(0, 3, 0, 0));
        world.meet_sprite(shot, 0, &pack.tables());
        assert!(freed(&world, shot));
        assert_eq!(world.sprites()[0].is_burning(), burns, "{liquid:?}");
    }
}
