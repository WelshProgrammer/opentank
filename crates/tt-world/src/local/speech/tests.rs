use tt_formats::StableHash;

use super::*;

fn tank(number: usize) -> ObjectNumber {
    ObjectNumber::new(number).unwrap()
}

fn messages(speech: &Speech) -> Vec<Message> {
    speech.spoken().iter().map(|spoken| spoken.message).collect()
}

#[test]
fn a_message_is_spoken_at_once_unless_another_plays() {
    let mut speech = Speech::default();
    speech.say(tank(3), Message::PartLost, 2);
    let spoken = speech.spoken()[0];
    assert_eq!((spoken.sample(), spoken.volume()), (Sample::shared(73), 88));
    assert_eq!(spoken.rate(24_000), 22_000, "a 24th lower for each rank");
    speech.set_playing(true);
    speech.say(tank(3), Message::RadarOff, 0);
    speech.say(tank(4), Message::PartLost, 0);
    speech.say(tank(4), Message::PartLost, 0);
    assert_eq!(messages(&speech), [Message::PartLost]);
    let waiting: Vec<_> = speech.waiting().collect();
    assert_eq!(
        waiting,
        [
            (Some(tank(4)), Message::PartLost),
            (Some(tank(3)), Message::RadarOff)
        ],
        "in message order, and the same tank and message once"
    );
}

#[test]
fn a_hit_is_spoken_every_fourth_time_and_then_every_tenth() {
    let mut speech = Speech::default();
    for _ in 0..3 {
        speech.say(tank(1), Message::Hit, 5);
    }
    assert_eq!(messages(&speech), []);
    speech.say(tank(1), Message::Hit, 5);
    assert_eq!(messages(&speech), [Message::Hit]);
    assert_eq!(speech.spoken()[0].volume(), 100, "with the tank's own rank");
    for _ in 0..9 {
        speech.say(tank(1), Message::Hit, 5);
    }
    assert_eq!(messages(&speech), [Message::Hit]);
    speech.say(tank(1), Message::Hit, 5);
    assert_eq!(messages(&speech), [Message::Hit; 2]);
    speech.forget(usize::MAX);
    speech.say(tank(1), Message::RadarOn, 5);
    assert_eq!(
        speech.spoken()[0].volume(),
        80,
        "a radar fitted is as loud as rank 0"
    );
}

#[test]
fn a_lost_tank_takes_its_lost_parts_out_of_the_queue() {
    let mut speech = Speech::default();
    speech.set_playing(true);
    speech.say(tank(1), Message::PartLost, 0);
    speech.say(tank(2), Message::PartLost, 0);
    speech.say(tank(1), Message::RadarOff, 0);
    speech.say(tank(1), Message::TankLost, 0);
    let waiting: Vec<_> = speech.waiting().collect();
    assert_eq!(
        waiting,
        [
            (Some(tank(1)), Message::TankLost),
            (Some(tank(2)), Message::PartLost),
            (Some(tank(1)), Message::RadarOff)
        ]
    );
}

#[test]
fn the_step_speaks_the_first_entry_and_moves_the_messages_up_under_the_tanks() {
    let mut speech = Speech::default();
    speech.set_playing(true);
    speech.say(tank(1), Message::Chosen, 1);
    speech.say(tank(2), Message::Dropped, 2);
    speech.step();
    assert_eq!(messages(&speech), [], "nothing while a message plays");
    speech.set_playing(false);
    speech.step();
    assert_eq!(messages(&speech), [Message::Chosen]);
    let waiting: Vec<_> = speech.waiting().collect();
    assert_eq!(
        waiting,
        [(Some(tank(1)), Message::Dropped)],
        "message 9 moved up to the first entry's tank"
    );
    speech.step();
    speech.step();
    assert_eq!(messages(&speech), [Message::Chosen, Message::Dropped]);
    assert_eq!(speech.spoken()[1].rank, 2);
}

#[test]
fn a_group_filled_keeps_another_away_for_15_steps() {
    let mut speech = Speech::default();
    speech.say(tank(1), Message::Grouped, 0);
    speech.say(tank(1), Message::Grouped, 0);
    for _ in 0..14 {
        speech.step();
    }
    speech.say(tank(1), Message::Grouped, 0);
    assert_eq!(messages(&speech), [Message::Grouped]);
    speech.step();
    speech.say(tank(1), Message::Grouped, 0);
    assert_eq!(messages(&speech), [Message::Grouped; 2]);
}

#[test]
fn messages_and_queue_entries_hash_as_the_numbers_the_original_keeps() {
    for message in Message::ALL {
        assert_eq!(message.stable_hash(), message.raw().stable_hash());
        assert_eq!(Message::try_from(message.raw()), Ok(message));
    }
    assert!(Message::try_from(2).is_err(), "message 2 is never spoken");
    let entry = Entry {
        tank: Some(tank(3)),
        message: Some(Message::Hit),
        rank: 2,
    };
    assert_eq!(entry.stable_hash(), (Some(tank(3)), 7_u8, 2_u8).stable_hash());
    assert_eq!(
        Entry::NONE.stable_hash(),
        (None::<ObjectNumber>, EMPTY, 0_u8).stable_hash()
    );
}
