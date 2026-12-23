use liar_protocol::rooms::{RoomPhase, RoomVisibility};
use liar_server::{
    auth::Nickname,
    room_code::RoomCode,
    rooms::{RoomError, RoomPolicy, RoomSettings, RoundKey},
};
use uuid::Uuid;

const GRACE: u64 = 60_000;
const NOTICE: u64 = 600_000;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}
fn nick(n: u128) -> Nickname {
    Nickname::parse(&format!("Player {n}")).unwrap()
}
fn code(n: u8) -> RoomCode {
    RoomCode::parse(&format!("ABCDEFG{}", char::from(b'2' + n))).unwrap()
}

/// Room 11 with host 1 and guest 2, both ready.
fn ready_room(rooms: &mut RoomPolicy, title: &str) -> String {
    rooms
        .create(
            id(1),
            nick(1),
            id(11),
            code(0),
            RoomSettings::new(title, RoomVisibility::Public, 4).unwrap(),
            0,
        )
        .unwrap();
    let joined = rooms.join_public(id(2), nick(2), id(11), 0).unwrap();
    let ready = rooms
        .ready(id(1), id(11), &joined.revision, true, 0)
        .unwrap();
    rooms
        .ready(id(2), id(11), &ready.revision, true, 0)
        .unwrap()
        .revision
}

fn start(rooms: &mut RoomPolicy, at: u64) -> RoundKey {
    let revision = ready_room(rooms, "Rude room");
    rooms
        .start(id(1), id(11), &revision, id(99), at)
        .unwrap()
        .key
}

fn playing(rooms: &mut RoomPolicy, at: u64) -> RoundKey {
    let key = start(rooms, at);
    rooms.admit(key, at).unwrap();
    rooms.begin_round(key, at).unwrap();
    key
}

#[test]
fn a_waiting_room_closes_at_once_and_each_member_is_told_once() {
    let mut rooms = RoomPolicy::new(8).unwrap();
    ready_room(&mut rooms, "Rude room");
    assert_eq!(rooms.close_by_operator(id(11), 5), Some(true));
    assert_eq!(rooms.status(id(1), 5).unwrap(), None);
    assert!(rooms.list(None, 5).unwrap().rooms.is_empty());
    assert!(rooms.take_closed_notice(id(1), 6));
    assert!(!rooms.take_closed_notice(id(1), 6));
    // Someone who was never in it, or a room that is gone, has nothing.
    assert!(!rooms.take_closed_notice(id(3), 6));
    assert_eq!(rooms.close_by_operator(id(11), 6), None);
    assert_eq!(rooms.close_by_operator(id(12), 6), None);
    // The notice lasts ten minutes, and making or joining a room clears it.
    assert!(!rooms.take_closed_notice(id(2), 5 + NOTICE));
    let mut again = RoomPolicy::new(8).unwrap();
    ready_room(&mut again, "Rude room");
    again.close_by_operator(id(11), 5);
    again
        .create(
            id(2),
            nick(2),
            id(12),
            code(1),
            RoomSettings::new("Fresh", RoomVisibility::Public, 4).unwrap(),
            6,
        )
        .unwrap();
    assert!(!again.take_closed_notice(id(2), 7));
    again.join_public(id(1), nick(1), id(12), 7).unwrap();
    assert!(!again.take_closed_notice(id(1), 7));
}

#[test]
fn a_room_preparing_its_round_closes_at_once_and_its_reservation_ends() {
    let mut rooms = RoomPolicy::new(8).unwrap();
    let key = start(&mut rooms, 1);
    assert_eq!(
        rooms.status(id(1), 1).unwrap().unwrap().phase,
        RoomPhase::Preparing
    );
    assert_eq!(rooms.close_by_operator(id(11), 2), Some(true));
    assert_eq!(rooms.admit(key, 3), Err(RoomError::Stale));
    assert!(rooms.take_closed_notice(id(2), 3));
}

#[test]
fn a_playing_room_takes_no_one_new_and_closes_a_minute_after_its_round_ends() {
    let mut rooms = RoomPolicy::new(8).unwrap();
    let key = playing(&mut rooms, 1);
    assert_eq!(rooms.close_by_operator(id(11), 2), Some(true));
    assert_eq!(rooms.close_by_operator(id(11), 2), Some(false));
    let view = rooms.status(id(1), 2).unwrap().unwrap();
    assert!(view.closing);
    // Operators still see it, marked as closing, until it goes.
    let live = rooms.live_page(None);
    assert_eq!(live.rooms.len(), 1);
    assert!(live.rooms[0].closing);
    assert_eq!(view.phase, RoomPhase::Playing);
    assert!(rooms.list(None, 2).unwrap().rooms.is_empty());
    assert_eq!(
        rooms.join_public(id(3), nick(3), id(11), 2),
        Err(RoomError::NotFound)
    );
    assert_eq!(
        rooms.join_invite(id(3), nick(3), code(0), 2),
        Err(RoomError::NotFound)
    );
    rooms.finish(key, 10).unwrap();
    let results = rooms.status(id(1), 10).unwrap().unwrap();
    assert_eq!(results.phase, RoomPhase::Results);
    assert!(results.closing);
    let revision = results.revision.clone();
    assert_eq!(
        rooms.ready(id(1), id(11), &revision, true, 10),
        Err(RoomError::Closing)
    );
    assert_eq!(
        rooms.kick(id(1), id(11), &revision, 1, 10),
        Err(RoomError::Closing)
    );
    assert_eq!(
        rooms.configure(
            id(1),
            id(11),
            &revision,
            RoomSettings::new("Other", RoomVisibility::Public, 4).unwrap(),
            10
        ),
        Err(RoomError::Closing)
    );
    assert_eq!(
        rooms.start(id(1), id(11), &revision, id(98), 10),
        Err(RoomError::Closing)
    );
    // Leaving still works, and someone who left is not told it closed.
    rooms.leave(id(2), id(11), &revision, 11).unwrap();
    assert!(rooms.status(id(1), 10 + GRACE - 1).unwrap().is_some());
    assert_eq!(rooms.status(id(1), 10 + GRACE).unwrap(), None);
    assert!(rooms.take_closed_notice(id(1), 10 + GRACE));
    assert!(!rooms.take_closed_notice(id(2), 10 + GRACE));
}

#[test]
fn a_cancelled_countdown_or_old_results_close_a_closing_room_at_once() {
    let mut rooms = RoomPolicy::new(8).unwrap();
    let key = start(&mut rooms, 1);
    rooms.admit(key, 2).unwrap();
    assert_eq!(rooms.close_by_operator(id(11), 3), Some(true));
    assert!(rooms.status(id(1), 3).unwrap().unwrap().closing);
    rooms.cancel_countdown(key, 4).unwrap();
    assert_eq!(rooms.status(id(1), 4).unwrap(), None);
    assert!(rooms.take_closed_notice(id(2), 4));

    let mut rooms = RoomPolicy::new(8).unwrap();
    let key = playing(&mut rooms, 1);
    rooms.finish(key, 10).unwrap();
    // Results seen for less than a minute stay up until the minute is over.
    assert_eq!(rooms.close_by_operator(id(11), 20), Some(true));
    assert!(rooms.status(id(2), 20).unwrap().is_some());
    assert_eq!(rooms.status(id(2), 10 + GRACE).unwrap(), None);

    let mut rooms = RoomPolicy::new(8).unwrap();
    let key = playing(&mut rooms, 1);
    rooms.finish(key, 10).unwrap();
    assert_eq!(rooms.close_by_operator(id(11), 10 + GRACE), Some(true));
    assert_eq!(rooms.status(id(2), 10 + GRACE).unwrap(), None);
    assert!(rooms.take_closed_notice(id(2), 10 + GRACE));
}

#[test]
fn a_room_name_resets_to_its_hosts_nickname_as_a_settings_change_would() {
    let mut rooms = RoomPolicy::new(8).unwrap();
    let before = ready_room(&mut rooms, "Rude room");
    assert_eq!(rooms.reset_name(id(11), 1), Some(true));
    let view = rooms.status(id(2), 1).unwrap().unwrap();
    assert_eq!(view.options.title, "Player 1");
    assert_ne!(view.revision, before);
    assert!(view.members.iter().all(|member| !member.ready));
    assert_eq!(rooms.reset_name(id(11), 2), Some(false));
    assert_eq!(rooms.reset_name(id(12), 2), None);
    assert_eq!(rooms.list(None, 2).unwrap().rooms[0].title, "Player 1");

    // A reservation in preparation is called off, as a host's change would.
    let mut rooms = RoomPolicy::new(8).unwrap();
    let key = start(&mut rooms, 1);
    assert_eq!(rooms.reset_name(id(11), 2), Some(true));
    assert_eq!(
        rooms.status(id(1), 2).unwrap().unwrap().phase,
        RoomPhase::Waiting
    );
    assert_eq!(rooms.admit(key, 3), Err(RoomError::Stale));

    // A round already counting down or playing goes on; only the name changes.
    for countdown in [true, false] {
        let mut rooms = RoomPolicy::new(8).unwrap();
        let key = start(&mut rooms, 1);
        rooms.admit(key, 1).unwrap();
        if !countdown {
            rooms.begin_round(key, 1).unwrap();
        }
        assert_eq!(rooms.reset_name(id(11), 2), Some(true));
        let view = rooms.status(id(1), 2).unwrap().unwrap();
        assert_eq!(view.options.title, "Player 1");
        assert_eq!(
            view.phase,
            if countdown {
                RoomPhase::Countdown
            } else {
                RoomPhase::Playing
            }
        );
        assert!(view.round.is_some());
    }
}

#[test]
fn a_room_view_mentions_closing_only_when_it_is_closing() {
    let mut rooms = RoomPolicy::new(8).unwrap();
    ready_room(&mut rooms, "Rude room");
    let view = rooms.status(id(1), 1).unwrap().unwrap();
    assert!(!view.closing);
    assert!(!serde_json::to_string(&view).unwrap().contains("closing"));
    let mut rooms = RoomPolicy::new(8).unwrap();
    playing(&mut rooms, 1);
    rooms.close_by_operator(id(11), 2);
    let view = rooms.status(id(1), 2).unwrap().unwrap();
    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .contains("\"closing\":true")
    );
}
