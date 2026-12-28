use poker_core::*;
use HandEvent::*;

fn heads_up(a: Chips, b: Chips) -> GameState {
    let config = GameConfig {
        mode: GameMode::Quick,
        speed: GameSpeed::Normal,
        small_blind: 25,
        big_blind: 50,
        hands_per_level: 5,
    };
    GameState::start(
        "events".into(),
        config,
        vec![("hero".into(), "A".into(), a), ("b".into(), "B".into(), b)],
        1,
        standard(),
    )
    .unwrap()
}

#[test]
fn all_in_runout_emits_only_the_new_street_cards_and_one_collection() {
    let mut s = heads_up(1000, 500);
    assert!(matches!(&s.take_events()[..], [Deal]));
    let mut raised = s.act("hero", Move::AllIn, 1).unwrap();
    assert!(matches!(&raised.take_events()[..], [Action(_)]));
    let mut done = raised.act("b", Move::AllIn, 2).unwrap();
    let events = done.take_events();
    let [Action(_), Refund {
        player_id,
        amount: 500,
    }, Collect(ids), Board(flop), Board(turn), Board(river), Award(pots)] = &events[..]
    else {
        panic!("{events:?}")
    };
    assert_eq!(player_id, "hero");
    assert_eq!(ids, &["hero", "b"]);
    assert_eq!(flop, &done.community()[..3]);
    assert_eq!(turn, &done.community()[3..4]);
    assert_eq!(river, &done.community()[4..]);
    assert_eq!(pots.iter().map(|p| p.amount).sum::<u64>(), 1000);
    assert!(done.take_events().is_empty());
    assert_eq!(done.result().unwrap().reason, Reason::Showdown);
}

#[test]
fn blind_walk_has_no_reveal_or_prior_deal() {
    let mut s = heads_up(1000, 1000).act("hero", Move::Fold, 1).unwrap();
    assert!(matches!(
        &s.take_events()[..],
        [Action(_), Refund { amount: 25, .. }, Collect(_), Award(_)]
    ));
    assert_eq!(s.result().unwrap().reason, Reason::Uncontested);
}
