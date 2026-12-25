use poker_core::*;
use poker_protocol::*;
use poker_session::*;
use serde_json::{json, Value};

fn fixture(file: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/saves/{file}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}
#[test]
fn round_trip() {
    let expected: Value = serde_json::from_str(&fixture("expected-legal.json")).unwrap();
    for name in [
        "empty", "legacy", "closed", "reopen", "short_bb", "fold", "six", "rank0", "hidden",
        "multi",
    ] {
        let raw = fixture(&format!("{name}.json"));
        let d = SaveDataV1::decode(&raw).unwrap_or_else(|e| panic!("{name} {e:?}"));
        let saved = d.encode().unwrap();
        let mut back = SaveDataV1::decode(&saved).unwrap();
        assert_eq!(back.encode().unwrap(), saved);
        if let Some(s) = &back.active_game {
            let g = s.restore().unwrap();
            assert_eq!(g.players()[0].name, "USER");
            if g.result().is_none() {
                assert_eq!(json!(g.legal().unwrap()), expected[name])
            } else {
                let mut stats = Statistics::default();
                stats.record(&back.history[0]);
                assert_eq!(json!(stats), json!(back.statistics));
                assert!(!back.settle(&g, 1).unwrap());
            }
        }
        if name == "fold" {
            assert!(!back.settings.ai_characters["ai-sakiko"].use_model);
            assert_eq!(back.settings.language, "en")
        }
    }
}
#[test]
fn reject_corruption() {
    for name in ["future.json", "broken.txt"] {
        assert!(SaveDataV1::decode(&fixture(name)).is_err())
    }
    let raw: Value = serde_json::from_str(&fixture("closed.json")).unwrap();
    for (key, value) in [
        ("potTotal", json!(MAX + 1)),
        ("deckIndex", json!(100)),
        ("currentBet", json!(0)),
        ("dealerIndex", json!(99)),
    ] {
        let mut v = raw.clone();
        v["activeGame"][key] = value;
        assert!(SaveDataV1::decode(&v.to_string()).is_err())
    }
    let mut v = raw;
    v["activeGame"]["deck"][0] = v["activeGame"]["deck"][1].clone();
    assert!(SaveDataV1::decode(&v.to_string()).is_err())
}
#[test]
fn retention() {
    let mut d = SaveDataV1::decode(&fixture("fold.json")).unwrap();
    let g = d.active_game.as_ref().unwrap().restore().unwrap();
    for n in 1..300 {
        let mut r = d.history[0].clone();
        r.id = n.to_string();
        d.history.insert(0, r)
    }
    d.history.last_mut().unwrap().id = "old".into();
    d.statistics.hands = 300;
    assert!(d.settle(&g, 1).unwrap());
    assert_eq!(d.history.len(), 300);
    assert_eq!(d.statistics.hands, 301);
    assert!(!d.history.iter().any(|r| r.id == "old"));
}
fn begin() -> GameSession {
    let mut cfg = SaveDataV1::decode(&fixture("fold.json"))
        .unwrap()
        .active_game
        .unwrap()
        .config;
    cfg.rules.speed = GameSpeed::Instant;
    let mut s = GameSession::load(Default::default()).unwrap();
    s.dispatch(Command::Start(cfg, "game".into(), standard()), 1, || 0.5)
        .unwrap();
    s
}
fn tick(s: &mut GameSession, c: Command) -> Effects {
    s.dispatch(c, 2, || 0.5).unwrap()
}
fn response(t: &Ticket, fallback: bool) -> Command {
    Command::Answer(t.clone(),Box::new(serde_json::from_value(json!({"ok":true,"gameId":t.id.game_id,"handId":t.id.hand_id,"turnId":t.id.turn_id,"requestId":t.id.request_id,"characterId":t.id.character_id,"fallback":fallback,"decision":{"action":"check","amount":0},"debug":{"model":"","durationMs":0,"retryCount":0,"rawContent":"","parsedDecision":null,"finalAction":"check","logFile":""}})).unwrap()))
}
#[test]
fn ai_races() {
    for scenario in [
        "cancel", "final", "fallback", "leave", "offline", "local", "new", "stale",
    ] {
        let mut s = begin();
        if scenario == "local" {
            let mut prefs = s.data().settings.clone();
            let mut setting = characters().unwrap()[0].settings();
            setting.use_model = false;
            prefs.ai_characters.insert("ai-sakiko".into(), setting);
            tick(&mut s, Command::Settings(prefs));
        }
        tick(&mut s, Command::Human(Move::Call));
        let request = tick(&mut s, Command::Ask("r".into()));
        if scenario == "local" {
            assert!(request.request.is_none());
            assert_eq!(s.game().unwrap().actions().len(), 2);
            continue;
        }
        let ticket = s.ticket().unwrap();
        match scenario {
            "cancel" => assert!(tick(&mut s, Command::Cancel(ticket.clone()))
                .cancel
                .is_some()),
            "offline" => assert!(tick(&mut s, Command::Offline(ticket.clone())).save),
            "leave" => {
                tick(&mut s, Command::Suspend);
            }
            "new" => {
                let cfg = s.data().active_game.as_ref().unwrap().config.clone();
                tick(&mut s, Command::Start(cfg, "game".into(), standard()));
            }
            "stale" => {
                let mut fake = ticket.clone();
                fake.id.turn_id.push('x');
                assert!(tick(&mut s, response(&fake, false)).stale.is_some());
                tick(&mut s, Command::Cancel(ticket.clone()));
            }
            _ => assert!(
                s.dispatch(response(&ticket, scenario == "fallback"), 3, || panic!(
                    "unexpected local AI"
                ))
                .unwrap()
                .save
            ),
        }
        assert!(tick(&mut s, response(&ticket, false)).stale.is_some());
        assert!(!tick(&mut s, Command::Cancel(ticket)).save);
        assert_eq!(
            s.game().unwrap().actions().len(),
            match scenario {
                "leave" => 1,
                "new" => 0,
                _ => 2,
            }
        );
    }
}
#[test]
fn save_retry() {
    let mut q = SaveQueue::default();
    q.enqueue(Default::default());
    assert!(q.begin().is_none());
    q.loaded();
    q.enqueue(Default::default());
    let (rev, _) = q.begin().unwrap();
    let mut latest = SaveDataV1::default();
    latest.statistics.games = 7;
    q.enqueue(latest);
    assert!(q.begin().is_none());
    q.finish(rev, Err("full".into()));
    assert!(q.begin().is_none());
    q.retry();
    let (newest, s) = q.begin().unwrap();
    assert_eq!(s.statistics.games, 7);
    q.finish(rev, Ok(()));
    q.finish(newest, Ok(()));
    assert!(q.begin().is_none())
}

#[test]
fn settled_games_resume_only_after_a_split_in_blind_all_ins() {
    for (stack, swap_hands) in [(400, false), (0, true), (200, false)] {
        let mut s = begin();
        let mut cfg = s.data().active_game.as_ref().unwrap().config.clone();
        cfg.starting_chips = 200;
        cfg.rules.small_blind = 200;
        cfg.rules.big_blind = 400;
        let mut deck = standard();
        // A straight flush on the board ties. Replace the ten with a heart
        // to let the higher spade in hand win instead.
        if stack != 200 {
            deck.swap(8, 13);
        }
        if swap_hands {
            deck.swap(2, 3);
        }
        tick(&mut s, Command::Start(cfg, "forced".into(), deck));
        assert_eq!(s.game().unwrap().players()[0].chips, stack);
        tick(&mut s, Command::Suspend);
        let data = SaveDataV1::decode(&s.data().encode().unwrap()).unwrap();
        let loaded = GameSession::load(data.clone()).unwrap();
        let mut imported = begin();
        tick(&mut imported, Command::Import(Box::new(data)));
        for mut restored in [s, loaded, imported] {
            assert_eq!(restored.can_resume(), stack == 200);
            assert_eq!(
                restored.dispatch(Command::Resume, 3, || 0.5).is_ok(),
                stack == 200
            );
            assert_eq!(restored.data().history.len(), 1);
            assert_eq!(restored.data().statistics.hands, 1);
        }
    }
}

#[test]
fn pending_hero_all_in_can_still_be_resumed() {
    let mut s = begin();
    tick(&mut s, Command::Human(Move::AllIn));
    assert_eq!(s.game().unwrap().players()[0].chips, 0);
    assert!(s.game().unwrap().result().is_none());
    tick(&mut s, Command::Suspend);
    tick(&mut s, Command::Resume);
    assert_eq!(*s.runtime(), Runtime::Ready);
}

#[test]
fn scheduled_turns_follow_speed_and_ownership() {
    let mut s = begin();
    assert_eq!(s.next_wake(), None);
    tick(&mut s, Command::Human(Move::Call));
    let first = s.next_wake().unwrap();
    assert_eq!(first.kind, WakeKind::AskAi);
    assert_eq!(first.delay_ms, 0);
    let mut p = s.settings().clone();
    p.speed = GameSpeed::Fast;
    tick(&mut s, Command::Settings(p));
    assert_eq!(s.next_wake().unwrap().delay_ms, 250);
    assert_eq!(
        s.data()
            .active_game
            .unwrap()
            .restore()
            .unwrap()
            .config()
            .speed,
        GameSpeed::Fast
    );
    tick(&mut s, Command::Suspend);
    assert!(s.next_wake().is_none());
    tick(&mut s, Command::Resume);
    assert_ne!(first.generation, s.next_wake().unwrap().generation);
    tick(&mut s, Command::Ask("t".into()));
    assert!(s.next_wake().is_none());
}

#[test]
fn late_auto_next_cannot_deal_after_resume() {
    let mut s = begin();
    let mut p = s.settings().clone();
    p.auto_next_hand = true;
    tick(&mut s, Command::Settings(p));
    tick(&mut s, Command::Human(Move::Fold));
    let next = s.next_wake().unwrap();
    assert_eq!(next.kind, WakeKind::NextHand);
    tick(&mut s, Command::Suspend);
    tick(&mut s, Command::Resume);
    assert!(!tick(&mut s, Command::Next(next.generation, standard())).save);
    assert_eq!(s.game().unwrap().hand_number(), 1);
}
