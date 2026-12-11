use super::stack::numbers;
use super::*;
use crate::object::BubbleHolder;

const BOULDER: usize = 0;
const BUBBLE: usize = 1;
const HOLDER: usize = 2;

/// The type of boulder 0.
const BOULDER_TYPE: u16 = 575;

/// A boulder a quarter of a map point each way and half a map point high, on flat ground.
fn boulder(pack: &Pack) -> World {
    let record = placed(0, [5 * ONE, 0, 5 * ONE], [0, 0]);
    world_of(map(|_, _| 0), &[(Array::BouldersAndSheep, &[&record])], &[], pack).unwrap()
}

fn pack() -> Pack {
    Pack::new(&[(BOULDER_TYPE, [-64, 0, -64], [64, 128, 64])])
}

#[test]
fn close_object_closes_an_object_in_a_bubble_where_it_stands() {
    let pack = pack();
    let mut world = boulder(&pack);
    let stood = world.objects()[BOULDER].world.translation();
    let touchable = world.objects()[BOULDER].flags().contains(Flags::HITS);
    world.close_object(BOULDER, &pack.tables());

    let [boulder, bubble, holder] = world.objects() else {
        panic!("the boulder, the bubble and its holder");
    };
    let record = BubbleHolder {
        held: ObjectNumber::new(BOULDER),
        bubble: ObjectNumber::new(BUBBLE),
        was_invulnerable: false,
        was_touchable: touchable,
    };
    assert_eq!(holder.kind(), Kind::BubbleHolder(record));
    assert_eq!(bubble.kind(), Kind::Bubble { touched: false });
    assert_eq!(
        holder.children(),
        numbers([BUBBLE, BOULDER]),
        "the bubble comes first"
    );
    assert_eq!(boulder.parent(), ObjectNumber::new(HOLDER));
    assert_eq!(boulder.world.translation(), stood, "it stays where it stood");
    assert_eq!(bubble.world.translation(), holder.world.translation());
    assert!(boulder.flags().contains(Flags::INVULNERABLE) && !boulder.flags().contains(Flags::HITS));
    let half = 373 * 256 + ONE / 2;
    assert_eq!(
        (holder.bounds().lowest, holder.bounds().highest),
        ([Fixed(-half); 3], [Fixed(half); 3]),
        "the length of the half sizes, each with half a point added, and half a point more"
    );
    assert_eq!(bubble.bounds(), holder.bounds());
    assert_eq!(holder.reaches(), bubble.reaches(), "copied with the box");
    assert_eq!(holder.reaches().sphere, Fixed(half), "the hum's r");
    assert!(holder.is_aloft() && !bubble.is_aloft());
}

#[test]
fn a_bubble_turns_and_shows_when_its_holder_is_touched() {
    let pack = pack();
    let mut world = boulder(&pack);
    world.close_object(BOULDER, &pack.tables());
    world.step_bubble(BUBBLE, &pack.trig);
    assert_eq!(world.objects()[BUBBLE].turn().y, 193);
    world.sim.objects[HOLDER].flags.insert(Flags::TOUCHED);
    world.step_bubble(BUBBLE, &pack.trig);
    assert_eq!(world.objects()[BUBBLE].kind(), Kind::Bubble { touched: true });
    assert!(!world.objects()[HOLDER].flags().contains(Flags::TOUCHED));
    world.step_bubble(BUBBLE, &pack.trig);
    assert_eq!(
        (world.objects()[BUBBLE].kind(), world.objects()[BUBBLE].turn().y),
        (Kind::Bubble { touched: false }, 3 * 193)
    );
}

#[test]
fn open_object_lets_the_object_out_and_the_sweep_frees_the_bubble() {
    let pack = pack();
    let tables = pack.tables();
    let mut world = boulder(&pack);
    let before = world.objects()[BOULDER].flags();
    world.close_object(BOULDER, &tables);
    let stood = world.objects()[BOULDER].world.translation();
    world.open_object(BOULDER, &pack.trig);

    let boulder = &world.objects()[BOULDER];
    assert_eq!((boulder.parent(), boulder.world.translation()), (None, stood));
    let kept = Flags::INVULNERABLE | Flags::HITS;
    assert_eq!(
        boulder.flags() & kept,
        before & kept,
        "as it was before the bubble"
    );
    assert!(
        [BUBBLE, HOLDER]
            .iter()
            .all(|index| world.objects()[*index].flags().contains(Flags::DESTROYED))
    );
    world.sweep(&tables);
    let gone = [BOULDER, BUBBLE, HOLDER].map(|index| world.objects()[index].is_gone());
    assert_eq!(gone, [false, true, true]);

    world.open_object(BOULDER, &pack.trig);
    assert_eq!(
        world.objects()[BOULDER].parent(),
        None,
        "an object in no bubble is left alone"
    );
}

#[test]
fn a_second_close_object_moves_the_object_under_a_new_holder() {
    let pack = pack();
    let mut world = boulder(&pack);
    world.close_object(BOULDER, &pack.tables());
    world.close_object(BOULDER, &pack.tables());
    assert_eq!(world.objects().len(), 5);
    assert_eq!(world.objects()[BOULDER].parent(), ObjectNumber::new(4));
    assert_eq!(world.objects()[HOLDER].children(), numbers([BUBBLE]));
    let Kind::BubbleHolder(second) = world.objects()[4].kind() else {
        panic!("a holder");
    };
    assert!(
        second.was_invulnerable && !second.was_touchable,
        "as the first bubble left it"
    );
}

#[test]
fn a_freed_bubble_holder_marks_what_it_holds_and_gives_only_its_own_number_back() {
    let pack = pack();
    let mut world = boulder(&pack);
    let tables = pack.tables();
    world.close_object(BOULDER, &tables);
    world.free(HOLDER, &tables);
    assert!(world.objects()[HOLDER].is_gone());
    for held in [BOULDER, BUBBLE] {
        let object = &world.objects()[held];
        assert!(!object.is_gone(), "held {held} stays until the next sweep");
        assert!(object.flags().contains(Flags::DESTROYED));
        assert_eq!(object.parent(), ObjectNumber::new(HOLDER), "the freed number");
    }
}
