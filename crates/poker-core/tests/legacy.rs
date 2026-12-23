use poker_core::*;
use serde_json::{from_value, json, Value};
fn fixture(name: &str) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(format!(
            "{}/../../tests/fixtures/core/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    )
    .unwrap()
}
fn cards(v: &Value) -> Vec<Card> {
    from_value(v.clone()).unwrap()
}
fn array(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}
fn check_hand(name: &str) {
    let f = fixture(name);
    let record = &f["record"];
    let config = GameConfig {
        mode: from_value(record["mode"].clone()).unwrap(),
        speed: GameSpeed::Instant,
        small_blind: 50,
        big_blind: 100,
        hands_per_level: 1,
    };
    let seats = array(&record["players"])
        .iter()
        .zip(array(&f["stacks"]))
        .map(|(p, n)| {
            (
                p["id"].as_str().unwrap().into(),
                p["name"].as_str().unwrap().into(),
                n.as_u64().unwrap(),
            )
        })
        .collect();
    let mut s = GameState::start(
        "game-1700000000000".into(),
        config,
        seats,
        f["dealer"].as_u64().unwrap() as usize,
        cards(&f["deck"]),
    )
    .unwrap();
    let actions = array(&f["moves"]);
    assert_eq!(actions.len() + 1, array(&f["steps"]).len());
    for (i, expected) in array(&f["steps"]).iter().enumerate() {
        s.verify().unwrap();
        let players: Vec<_> = s
            .players()
            .iter()
            .map(|p| {
                let mut item = json!({
                    "chips": p.chips, "streetBet": p.street_bet, "totalBet": p.total_bet,
                    "status": p.status, "acted": p.acted, "holeCards": p.hole_cards
                });
                if let Some(n) = p.finish_place {
                    item["finishPlace"] = json!(n);
                }
                item
            })
            .collect();
        let actual = json!({
            "seat": s.current_seat(), "phase": s.phase(), "communityCards": s.community(),
            "currentBet": s.current_bet(), "minRaise": s.min_raise(), "potTotal": s.pot(),
            "deckIndex": s.deck_index(), "tournament": s.tournament(), "players": players,
            "legal": s.legal().unwrap(), "paid": s.actions().last().map_or(0, |a| a.amount)
        });
        assert_eq!(&actual, expected, "{name} step {i}");
        if let Some(a) = actions.get(i) {
            let id = a[0].as_str().unwrap();
            if name == "closed" && i == 3 {
                assert!(s.act(id, Move::RaiseTo(550), 0).is_err());
                assert!(s.act(id, Move::AllIn, 0).is_err())
            }
            let m = match a[1].as_str().unwrap() {
                "all-in" => Move::AllIn,
                "fold" => Move::Fold,
                "check" => Move::Check,
                "call" => Move::Call,
                "bet" => Move::BetTo(a[2].as_u64().unwrap()),
                "raise" => Move::RaiseTo(a[2].as_u64().unwrap()),
                _ => panic!(),
            };
            s = s.act(id, m, 1_700_000_000_000).unwrap();
        }
    }
    let actual = json!(s.record(1700000000000).unwrap());
    for (k, v) in record.as_object().unwrap() {
        assert_eq!(&actual[k], v, "{name}: {k}")
    }
    assert_eq!(&actual, record);
    if name.starts_with("rank") {
        assert_eq!(s.next_hand(vec![]).unwrap().phase(), Phase::Finished)
    }
}
macro_rules! hands {
    ($($name:ident),*) => {
        $(#[test] fn $name() { check_hand(stringify!($name)) })*
    }
}
hands!(
    closed, reopen, short_call, covered, short_bb, multi, refund, fold, hidden, exact, increase,
    rank0, rank1, rank2, six, nine
);

#[test]
fn deck_and_draw() {
    let f = fixture("rules");
    assert_eq!(standard(), cards(&f["ordered"]));
    let order = shuffle(|n| n / 2).unwrap();
    assert_eq!(order, cards(&f["deck"]));
    let mut d = Deck::new(order.clone()).unwrap();
    assert_eq!(d.draw(2).unwrap(), &order[..2]);
    assert_eq!(d.draw(3).unwrap(), &order[2..5]);
    assert!(d.draw(48).is_err());
    assert!(d.draw(usize::MAX).is_err());
    assert_eq!(d.draw(47).unwrap(), &order[5..]);
    assert!(Deck::new(vec![order[0]; 52]).is_err());
    assert!(shuffle(|n| n).is_err());
}
#[test]
fn categories_and_kickers() {
    let f = fixture("rules");
    let hands: Vec<_> = array(&f["values"])
        .iter()
        .map(|v| {
            let e = evaluate(&cards(&v["input"])).unwrap();
            assert_eq!(json!(e), v["result"]);
            e
        })
        .collect();
    assert!(
        hands[15].strength() > hands[13].strength() && hands[13].strength() > hands[14].strength()
    );
    assert_eq!(hands[17].strength(), hands[18].strength());
}
#[test]
fn blind_levels() {
    for (i, v) in array(&fixture("rules")["levels"]).iter().enumerate() {
        assert_eq!(&json!(blinds(i as u32).unwrap()), v)
    }
    assert!(blinds(u32::MAX).is_err());
}
#[test]
fn pot_layers_and_remainders() {
    for v in array(&fixture("rules")["pots"]) {
        let mut hands = std::collections::BTreeMap::new();
        let players: Vec<_> = array(&v["bets"])
            .iter()
            .enumerate()
            .map(|(seat, b)| {
                let id = format!("p{seat}");
                let bet = b.as_i64().unwrap();
                if bet > 0 {
                    hands.insert(id.clone(), evaluate(&cards(&v["hands"][seat])).unwrap());
                }
                Player {
                    id,
                    name: String::new(),
                    seat,
                    chips: 0,
                    starting_chips: bet.unsigned_abs(),
                    street_bet: 0,
                    total_bet: bet.unsigned_abs(),
                    status: if bet < 0 {
                        Status::Folded
                    } else {
                        Status::AllIn
                    },
                    acted: true,
                    hole_cards: vec![],
                    finish_place: None,
                }
            })
            .collect();
        assert_eq!(json!(build_pots(&players).unwrap()), v["p"]);
        assert_eq!(json!(award_pots(&players, 0, &hands).unwrap()), v["awards"]);
    }
}
