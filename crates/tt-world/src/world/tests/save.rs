use super::*;
use crate::order::{Action, Order};

/// A crane for player 0 and a terrain sprite, on a flat map, as the set-up leaves them.
fn set_up() -> (Pack, World) {
    let pack = Pack::round(&[(575, [-300, 0, -300], [300, 600, 300])]);
    let crane = crane(5 * ONE, 3 * ONE, 0);
    let sprite = sprite(2, 5, 16);
    let arrays: [(Array, &[&[u8]]); 2] = [(Array::Cranes, &[&crane]), (Array::TerrainSprites, &[&sprite])];
    let world = world_of(map(|_, _| 2), &arrays, &[player(0)], &pack).unwrap();
    (pack, world)
}

/// `saving`'s save, through its bytes, put over `fresh`.
fn loaded(saving: &World, mut fresh: World) -> World {
    let bytes = postcard::to_stdvec(&saving.save()).unwrap();
    fresh.load(postcard::from_bytes(&bytes).unwrap());
    fresh
}

/// `saving` with what a save leaves out as a load over `fresh` leaves it.
fn as_loaded(saving: &World, fresh: &World) -> World {
    let mut world = saving.clone();
    world.sim.colour_numbers.clone_from(&fresh.sim.colour_numbers);
    world.sim.player_eras.clone_from(&fresh.sim.player_eras);
    world.sim.setting = fresh.sim.setting;
    world.sim.white_sheep_made = fresh.sim.white_sheep_made;
    world.local.pop_ups = vec![None; score::POP_UPS];
    world.local.sounds.clear();
    world.local.panel_calls.clear();
    world.local.warnings.clear();
    world.local.speech = fresh.local.speech.clone();
    world.local.bolts.clear();
    world.local.naming = crate::world::name::Naming::default();
    world.local.pointed = crate::world::pointed::Pointed::default();
    world.local.radar_blinks = crate::world::radar::Blinks::default();
    world.local.heard = (0, world.local.speech.spoken().len());
    world
}

/// Changes the world of [`set_up`] with `change`, which has to change a value the save
/// holds, and checks that a load into a world of the same set-up gives it back.
fn round_trip(change: impl FnOnce(&mut World, &Pack)) {
    let (pack, fresh) = set_up();
    let mut saving = fresh.clone();
    change(&mut saving, &pack);
    assert_ne!(saving.save(), fresh.save(), "the change reaches the save");
    let expected = as_loaded(&saving, &fresh);
    assert_eq!(loaded(&saving, fresh), expected);
}

fn first_live(world: &World) -> ObjectNumber {
    world.sim.live[0]
}

#[test]
fn a_load_brings_back_the_objects_and_their_numbers() {
    round_trip(|world, _| {
        world.sim.objects[1].velocity[0] = Fixed(77);
        let number = first_live(world);
        world.sim.freed.push(number);
        world.sim.last_numbers.push(number);
        world.sim.free_numbers.reverse();
    });
}

#[test]
fn a_load_brings_back_the_map_and_the_terrain_sprites() {
    round_trip(|world, _| {
        world.sim.map.set_no_ground(1, 1, true);
        world.sim.sprites.clear();
    });
}

#[test]
fn a_load_brings_back_the_orders_and_the_driving() {
    round_trip(|world, _| {
        world.sim.orders.give(Order {
            player: Player::new(0),
            object: 1,
            action: Action::MoveCrane { first: 3, second: 4 },
        });
        world.sim.driving.engine_powers.push(9);
    });
}

#[test]
fn a_load_brings_back_the_random_numbers_and_the_shakes() {
    round_trip(|world, _| {
        world.sim.random.below(10);
        world.sim.shakes.queue(100, 3, 4);
    });
}

#[test]
fn a_load_brings_back_the_triggers_state() {
    round_trip(|world, _| {
        world.sim.script.variables[5] = -3;
        world.sim.script.flags[2] = 1;
    });
}

#[test]
fn a_load_brings_back_the_lists_of_tanks_and_the_selection() {
    round_trip(|world, _| {
        let number = first_live(world);
        world.sim.tank_lists[0].push(number);
        world.local.groups[1].push(number);
        world.local.selection.add(number);
    });
}

#[test]
fn a_load_brings_back_the_crane_the_pointer_and_the_cheats() {
    round_trip(|world, _| {
        world.sim.cranes[0].frozen = true;
        world.local.pointer.marker = None;
        world.sim.cheats.shares.double_stone_age();
    });
}

#[test]
fn a_load_brings_back_the_counters() {
    round_trip(|world, _| {
        world.sim.score = 5;
        world.sim.builds = 3;
        world.sim.turret_pulse = 7;
        world.sim.rock = 341;
        world.sim.in_play = true;
        world.sim.pulse_angle = 163;
        world.sim.instances_made += 2;
    });
}

#[test]
fn a_load_brings_back_the_effects_and_the_grid_of_a_world_that_has_stepped() {
    round_trip(|world, pack| {
        world.sim.orders.give(Order {
            player: Player::new(0),
            object: 1,
            action: Action::MoveCrane {
                first: 40,
                second: -20,
            },
        });
        for _ in 0..30 {
            world.step(&pack.tables());
        }
    });
}

#[test]
fn a_load_keeps_the_set_up_s_own_values_and_starts_the_screen_s_as_the_set_up_does() {
    let (_, fresh) = set_up();
    let mut saving = fresh.clone();
    saving.sim.colour_numbers = vec![9];
    saving.sim.white_sheep_made = 4;
    saving.sim.setting = Setting::Standard;
    saving.local.panel_calls.push(PanelCall::Stock(3));
    saving.local.heard = (5, 5);
    let world = loaded(&saving, fresh.clone());
    assert_eq!(world.sim.colour_numbers, fresh.sim.colour_numbers);
    assert_eq!(world.sim.white_sheep_made, fresh.sim.white_sheep_made);
    assert_eq!(world.sim.setting, TOUGH);
    assert_eq!(world.local.panel_calls, []);
    assert_eq!(world.local.heard, fresh.local.heard);
}

#[test]
fn a_world_loaded_from_a_save_steps_on_as_the_world_saved() {
    let (pack, mut saving) = set_up();
    let fresh = saving.clone();
    let push = |world: &mut World, first: i16| {
        world.sim.orders.give(Order {
            player: Player::new(0),
            object: 1,
            action: Action::MoveCrane { first, second: 25 },
        });
    };
    for step in 0..20 {
        push(&mut saving, step);
        saving.step(&pack.tables());
    }
    let mut world = loaded(&saving, fresh);
    for step in 0..20 {
        push(&mut saving, -step);
        saving.step(&pack.tables());
        push(&mut world, -step);
        world.step(&pack.tables());
    }
    assert_eq!(world.save(), saving.save());
}
