use super::*;
use poker_core::ActionType::*;
pub fn messages(r: &PokerAiRequest) -> Result<Vec<Message>> {
    let c = characters()
        .map_err(|_| error("INVALID_CHARACTER", 500))?
        .into_iter()
        .find(|c| c.id == r.identity.character_id)
        .ok_or_else(|| error("INVALID_CHARACTER", 400))?;
    let system = system_prompt(&c, r.character_prompt.as_ref());
    let view = json!(r.game_state);
    let mut user = String::new();
    for (label, key) in [
        ("Current Table Information", "table"),
        ("Player Public Information", "players"),
        ("AI Private Hand", "aiHoleCards"),
        ("Community Cards", "communityCards"),
        ("Betting History", "bettingHistory"),
        ("Current Pot and Stack", "chips"),
        ("Legal Actions", "legalActions"),
        ("Recent Conversation", "recentConversation"),
    ] {
        user.push_str(&format!("# {label}\n\n{:#}\n\n", view[key]));
    }
    user.push_str("# Final Decision Instruction\n\nChoose one legal action now. Return only the JSON object required by the system prompt.");
    Ok(vec![
        Message {
            role: "system".into(),
            content: system.into(),
        },
        Message {
            role: "user".into(),
            content: user.into(),
        },
    ])
}
pub fn parse(text: &str, legal: &Legal) -> Result<Decision> {
    let parse_error = || error("JSON_PARSE_FAILED", 502);
    let start = text.find('{').ok_or_else(parse_error)?;
    let end = text
        .rfind('}')
        .filter(|i| *i > start)
        .ok_or_else(parse_error)?;
    let raw = &text[start..=end];
    let v: Value = serde_json::from_str(raw)
        .or_else(|_| serde_json::from_str(&raw.replace('\'', "\"").replace(",}", "}")))
        .map_err(|_| parse_error())?;
    let action = match v["action"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "fold" => Fold,
        "call" => Call,
        "check" => Check,
        "raise" => Raise,
        "bet" => Bet,
        "all-in" | "all_in" | "allin" => AllIn,
        _ => return Err(error("INVALID_AI_ACTION", 502)),
    };
    if !legal.actions.contains(&action) {
        return Err(error("INVALID_AI_ACTION", 502));
    }
    let amount = if matches!(action, Bet | Raise) {
        let min = legal
            .min_raise_to
            .filter(|n| *n <= legal.max_raise_to && legal.max_raise_to <= poker_core::MAX)
            .ok_or_else(|| error("INVALID_BET_AMOUNT", 502))?;
        let n = v["amount"]
            .as_f64()
            .or_else(|| v["amount"].as_str()?.parse().ok())
            .filter(|n| n.is_finite())
            .unwrap_or(0.);
        (n.round() as u64).clamp(min, legal.max_raise_to)
    } else {
        0
    };
    Ok(Decision {
        action,
        amount,
        table_talk: v["table_talk"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(500)
            .collect(),
    })
}
pub fn fallback(legal: &Legal) -> Decision {
    let action = [Check, Call, Fold]
        .into_iter()
        .find(|a| legal.actions.contains(a))
        .or_else(|| legal.actions.first().copied())
        .unwrap_or(Fold);
    Decision {
        action,
        amount: if matches!(action, Bet | Raise) {
            legal.min_raise_to.unwrap_or_default()
        } else {
            0
        },
        table_talk: String::new(),
    }
}
