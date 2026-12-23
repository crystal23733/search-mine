use liar_protocol::{game::PublicError, rounds::decode_round};
use serde_json::json;

#[test]
fn round_commands_only_carry_a_cursor_and_an_existing_game_action() {
    let request = json!({
        "v": 2,
        "round_id": "a0000000-0000-4000-8000-000000000001",
        "command_id": "a0000000-0000-4000-8000-000000000002",
        "client_seq": 1,
        "session_epoch": 1,
        "known_revision": 0,
        "action": { "type": "attack" }
    });
    assert!(decode_round(&request.to_string()).is_ok());
    for (field, value, error) in [
        (
            "action",
            json!({"type":"attack", "target":3}),
            PublicError::Malformed,
        ),
        (
            "action",
            json!({"type":"open", "cell":256}),
            PublicError::InvalidCell,
        ),
        ("sender_seat", json!(3), PublicError::Malformed),
        ("received_at", json!(123), PublicError::Malformed),
        ("session_epoch", json!(0), PublicError::Malformed),
        (
            "known_revision",
            json!(9007199254740992_u64),
            PublicError::Malformed,
        ),
        ("v", json!(1), PublicError::UnsupportedVersion),
    ] {
        let mut changed = request.clone();
        changed[field] = value;
        assert_eq!(decode_round(&changed.to_string()), Err(error));
    }
}

#[test]
fn a_voided_round_is_aborted_without_places_for_every_seat() {
    use liar_core::{
        board::{Board, CellId},
        game::multiplayer::PreparedRace,
        random::RandomSource,
        rules::RulesSnapshot,
    };
    use liar_protocol::{
        game::{GamePhase, PublicEndReason},
        rounds::from_race_projection,
    };
    struct NoDraws;
    impl RandomSource for NoDraws {
        fn next_u64(&mut self) -> u64 {
            unreachable!("no attack is drawn")
        }
    }
    let mut rules = RulesSnapshot::bundled().rules;
    rules.width = 3;
    rules.height = 3;
    rules.mines = 2;
    let rules = RulesSnapshot::from_rules(rules).unwrap();
    let board = Board::from_mines(rules.rules.board_spec(), &[CellId(5), CellId(7)]).unwrap();
    let mut race = PreparedRace::prepare(board, rules, 3)
        .unwrap()
        .start(0, NoDraws)
        .unwrap();
    assert_eq!(race.void(3001), Ok(true));
    let names = vec![
        Some("A".to_owned()),
        Some("B".to_owned()),
        Some("C".to_owned()),
    ];
    for seat in 0..3 {
        let view = from_race_projection(&race.projection(seat).unwrap(), &names);
        assert_eq!(view.phase, GamePhase::Aborted);
        let result = view.result.unwrap();
        assert_eq!(result.reason, PublicEndReason::OperatorVoid);
        assert_eq!(result.winner, None);
        assert!(result.standings.iter().all(|entry| entry.rank.is_none()));
        assert_eq!(
            serde_json::to_value(&result).unwrap()["reason"],
            "operator_void"
        );
    }
}
