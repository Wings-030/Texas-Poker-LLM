use poker_core::*;
use proptest::prelude::*;
fn config() -> GameConfig {
    GameConfig {
        mode: GameMode::Quick,
        speed: GameSpeed::Instant,
        small_blind: 50,
        big_blind: 100,
        hands_per_level: 5,
    }
}
fn seats(stacks: &[u64]) -> Vec<(String, String, u64)> {
    stacks
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            (
                if i == 0 {
                    "hero".to_owned()
                } else {
                    format!("p{i}")
                },
                format!("player{i}"),
                n,
            )
        })
        .collect()
}
fn game(stacks: &[u64]) -> GameState {
    GameState::start(
        "g".into(),
        config(),
        seats(stacks),
        stacks.len() - 1,
        standard(),
    )
    .unwrap()
}
#[test]
fn selected_seats() {
    let mut s = seats(&[1000; 3]);
    s[1] = ("ai-tomori".into(), "钥匙".into(), 1000);
    s[2] = ("ai-rana".into(), "闹钟".into(), 1000);
    let start = |s| GameState::start("g".into(), config(), s, 2, standard());
    for (p, (id, name, _)) in start(s.clone()).unwrap().players().iter().zip(&s) {
        assert_eq!((&p.id, &p.name), (id, name))
    }
    s[2] = s[1].clone();
    assert!(matches!(start(s), Err(Error::Config)));
}
#[test]
fn bounds_and_turns() {
    let s = game(&[1000, 1000]);
    assert_eq!(s.positions(), (0, 0, 1));
    assert!(s.record(0).is_err());
    for m in [
        Move::Check,
        Move::BetTo(200),
        Move::RaiseTo(199),
        Move::RaiseTo(1001),
        Move::RaiseTo(u64::MAX),
    ] {
        assert!(matches!(s.act("hero", m, 0), Err(Error::Action)))
    }
    assert!(s.act("hero", Move::Call, MAX + 1).is_err());
    let s = s.act("hero", Move::Call, MAX).unwrap();
    assert_eq!((s.players()[0].chips, s.pot()), (900, 200));
    let l = s.legal().unwrap();
    assert!(l.can_check && l.can_fold);
    let s = s.act("p1", Move::Fold, 1).unwrap();
    assert!(s.act("p1", Move::Fold, 2).is_err());
    assert!(game(&[80, 1000]).act("hero", Move::Call, 0).is_err());
    let s = game(&[80, 1000]).act("hero", Move::AllIn, 0).unwrap();
    assert_eq!(s.players()[0].total_bet, 80);
    assert!(matches!(
        GameState::start("g".into(), config(), seats(&[MAX, 1]), 1, standard()),
        Err(Error::Amount)
    ));
    let s = game(&[MAX - 100, 100]).act("hero", Move::Call, 0).unwrap();
    s.verify().unwrap();
    let s = game(&[MAX - 101, 101]).act("hero", Move::AllIn, 0).unwrap();
    assert_eq!(s.legal().unwrap().min_raise_to, None);
    s.act("p1", Move::AllIn, 0).unwrap().verify().unwrap();
}
#[test]
fn level_and_rotation() {
    let mut cfg = config();
    cfg.mode = GameMode::Tournament;
    let mut s = GameState::start("g".into(), cfg, seats(&[5000, 0, 5000]), 2, standard()).unwrap();
    for i in 0..5 {
        assert_eq!(s.positions().0, if i % 2 == 0 { 0 } else { 2 });
        s = s
            .act(&s.players()[s.current_seat()].id, Move::Fold, i)
            .unwrap()
            .next_hand(standard())
            .unwrap();
    }
    assert_eq!(s.hand_number(), 6);
    assert_eq!((s.config().small_blind, s.config().big_blind), (75, 150));
    assert_eq!(s.tournament().unwrap().hands_until_next_level, 5);
}
#[test]
fn all_in_pfr() {
    for (n, raised) in [(100, false), (200, true)] {
        let mut s = game(&[n, 1000]).act("hero", Move::AllIn, 0).unwrap();
        if raised {
            s = s.act("p1", Move::Call, 1).unwrap()
        }
        let record = s.record(2).unwrap();
        assert_eq!(record.actions[0].kind, ActionType::AllIn);
        assert_eq!(
            record.replay[1].current_bet > record.replay[0].current_bet,
            raised
        );
    }
}

#[test]
fn simultaneous_exits() {
    // Button is hero. Seat three folds, then AA beats QQ and JJ.
    let mut cfg = config();
    cfg.mode = GameMode::Tournament;
    let mut cards = standard();
    let prefix = [9, 12, 3, 10, 22, 25, 5, 23, 0, 15, 44, 33, 11].map(|i| cards[i]);
    cards.retain(|c| !prefix.contains(c));
    let order = [prefix.to_vec(), cards].concat();
    for (hero, other_place) in [(1000, 4), (200, 3)] {
        let mut s = GameState::start(
            "g".into(),
            cfg.clone(),
            seats(&[hero, 200, 2000, 500]),
            3,
            order.clone(),
        )
        .unwrap();
        for m in [Move::Fold, Move::AllIn, Move::AllIn, Move::Call] {
            s = s.act(&s.players()[s.current_seat()].id, m, 1).unwrap();
        }
        assert_eq!(s.players()[0].finish_place, Some(3));
        assert_eq!(s.players()[1].finish_place, Some(other_place));
        let t = s.tournament().unwrap();
        assert_eq!(t.champion_id, None);
        if hero == 1000 {
            assert_eq!(t.final_standings, ["hero", "p1"])
        }
        assert_eq!(s.next_hand(vec![]).unwrap().phase(), Phase::Finished);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]
    #[test]
    fn legal_hands(
        stacks in prop::collection::vec(prop_oneof![1..=110u64, 111..=10000u64, Just(MAX/9)], 2..=9),
        choices in prop::collection::vec(any::<u16>(), 1..100),
        picks in prop::array::uniform32(any::<u8>()),
        dealer in 0usize..9,
    ) {
        simulate(stacks, choices, picks, dealer)?;
    }
}

fn simulate(
    stacks: Vec<u64>,
    choices: Vec<u16>,
    picks: [u8; 32],
    dealer: usize,
) -> proptest::test_runner::TestCaseResult {
    let mut i = 0;
    let deck = shuffle(|n| {
        i += 1;
        picks[i % 32] as usize % n
    })
    .unwrap();
    let mut s = GameState::start(
        "g".into(),
        config(),
        seats(&stacks),
        dealer % stacks.len(),
        deck,
    )
    .unwrap();
    let total: u64 = stacks.iter().sum();
    for step in 0..200 {
        s.verify().unwrap();
        let remaining: u64 = s.players().iter().map(|p| p.chips).sum();
        if let Some(r) = s.result() {
            prop_assert_eq!(remaining, total);
            prop_assert_eq!(r.net.values().sum::<i64>(), 0);
            prop_assert_eq!(r.awards.iter().map(|a| a.amount).sum::<u64>(), s.pot());
            let record = s.record(0).unwrap();
            for p in s.players() {
                prop_assert_eq!(
                    record.revealed_hole_cards.contains_key(&p.id),
                    r.reason == Reason::Showdown && p.live()
                );
            }
            break;
        }
        prop_assert_eq!(remaining + s.pot(), total);
        let actor = s.current_seat();
        let id = &s.players()[actor].id;
        let l = s.legal().unwrap();
        prop_assert!(l.can_fold);
        let wrong = &s.players()[(actor + 1) % stacks.len()].id;
        prop_assert_eq!(s.act(wrong, Move::Fold, 0).err(), Some(Error::Turn));
        let mut moves = vec![Move::Fold];
        if l.can_check {
            moves.push(Move::Check)
        }
        if l.can_call {
            moves.push(Move::Call)
        }
        if l.can_all_in {
            moves.push(Move::AllIn)
        }
        let choice = choices.get(step).copied().unwrap_or(0);
        if l.can_raise || l.can_bet {
            let min = l.min_raise_to.unwrap();
            for n in [min, min + u64::from(choice) % (l.max_raise_to - min + 1)] {
                moves.push(if l.can_raise {
                    Move::RaiseTo(n)
                } else {
                    Move::BetTo(n)
                })
            }
        }
        let m = moves[choice as usize % moves.len()];
        s = s.act(id, m, step as u64).unwrap();
    }
    prop_assert!(s.result().is_some());
    Ok(())
}
