use poker_core::*;
use poker_protocol::*;
use serde_json::{json, Value};

#[test]
fn registry_and_overrides() {
    let all = characters().unwrap();
    let mut tomori = all.iter().find(|c| c.id == "ai-tomori").unwrap().settings();
    assert!(
        tomori.use_model
            && tomori.personality.contains("Sincere")
            && tomori.playing_style.contains("Tight-passive")
    );
    tomori.use_model = false;
    tomori.playing_style = "Custom".into();
    assert!(all
        .iter()
        .find(|c| c.id == "ai-sakiko")
        .unwrap()
        .settings()
        .playing_style
        .contains("TAG"));
    assert_eq!(serde_json::to_value(tomori).unwrap()["useModel"], false);
}

#[test]
fn secret_free_config() {
    for key in ["x", "1234", "sk-super-secret-1234"] {
        let private:BackendConfigInput=serde_json::from_value(json!({"apiKey":key,"customHeaders":{"Authorization":"abc"},"customParameters":{"nested":[{"access_token":"abc"}],"note":key}})).unwrap();
        let public = serde_json::to_value(private.public()).unwrap();
        assert!(public.get("apiKey").is_none());
        assert_eq!(public["apiKeyConfigured"], true);
        assert!(!public["apiKeyPreview"].as_str().unwrap().contains(key));
        assert_eq!(public["customHeaders"]["Authorization"], REDACTED);
        assert_eq!(
            public["customParameters"]["nested"][0]["access_token"],
            REDACTED
        );
        assert_eq!(public["customParameters"]["note"], REDACTED);
        assert_eq!(public["maxTokens"], 1200);
    }
}

fn assert_visible(value: &Value) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                assert!(![
                    "deck",
                    "deckIndex",
                    "holeCards",
                    "replay",
                    "cards",
                    "rank",
                    "suit"
                ]
                .contains(&k.as_str()));
                assert_visible(v);
            }
        }
        Value::Array(list) => {
            for item in list {
                assert_visible(item)
            }
        }
        Value::String(s) => {
            for c in standard().iter().map(card_text) {
                if c != "3S" && c != "5S" {
                    assert_ne!(s, &c)
                }
            }
        }
        _ => {}
    }
}
#[test]
fn acting_seat_only() {
    let mut settings = characters().unwrap()[0].settings();
    settings.prompt = format!("  {}", "a".repeat(13000));
    let make = |deck| {
        GameState::start(
            "game".into(),
            GameConfig {
                mode: GameMode::Quick,
                speed: GameSpeed::Instant,
                small_blind: 50,
                big_blind: 100,
                hands_per_level: 5,
            },
            vec![
                ("hero".into(), "H".into(), 1000),
                ("ai-sakiko".into(), "B".into(), 1000),
            ],
            0,
            deck,
        )
        .unwrap()
    };
    let state = make(standard());
    let request = |g| build_poker_ai_request(g, "request".into(), Some(&settings), "").unwrap();
    let r = request(&state);
    assert!(r.identity.matches_turn(&state));
    assert!(!r
        .identity
        .matches_turn(&state.act("ai-sakiko", Move::Call, 1).unwrap()));
    let value = serde_json::to_value(&r).unwrap();
    assert_eq!(value["turnId"], "game-hand-1-preflop-0-ai-sakiko");
    assert_eq!(value["gameState"]["aiHoleCards"], json!(["3S", "5S"]));
    assert_eq!(
        value["gameState"]["legalActions"]["actions"],
        json!(["fold", "call", "raise", "all-in"])
    );
    assert_eq!(
        value["characterPrompt"]["additional"]
            .as_str()
            .unwrap()
            .len(),
        12000
    );
    assert_visible(&value);
    let mut other = standard();
    other.swap(0, 51);
    other.swap(2, 50);
    other[4..].reverse();
    assert_eq!(request(&make(other)), r);
    assert_eq!(serde_json::from_value::<PokerAiRequest>(value).unwrap(), r);
}
