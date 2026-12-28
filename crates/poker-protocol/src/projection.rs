use super::*;
use poker_core::{Card, Error, GameState, Rank, Suit};

pub fn card_text(card: &Card) -> String {
    let rank = match card.rank {
        Rank::Ace => "A".to_string(),
        Rank::King => "K".into(),
        Rank::Queen => "Q".into(),
        Rank::Jack => "J".into(),
        r => (r as u8).to_string(),
    };
    let suit = match card.suit {
        Suit::Spades => 'S',
        Suit::Hearts => 'H',
        Suit::Clubs => 'C',
        Suit::Diamonds => 'D',
    };
    format!("{rank}{suit}")
}

impl Identity {
    pub fn current(g: &GameState, request_id: String) -> Self {
        let game_id = g.id().to_owned();
        let hand_id = format!("{game_id}-hand-{}", g.hand_number());
        let character_id = g.players()[g.current_seat()].id.clone();
        let phase = serde_json::to_value(g.phase()).expect("phase");
        let turn_id = format!(
            "{hand_id}-{}-{}-{character_id}",
            phase.as_str().expect("street"),
            g.actions().len()
        );
        Self {
            game_id,
            hand_id,
            turn_id,
            character_id,
            request_id,
        }
    }
    pub fn matches_turn(&self, g: &GameState) -> bool {
        g.result().is_none() && *self == Self::current(g, self.request_id.clone())
    }
}
fn bounded(text: &str) -> String {
    let mut left = 12000usize;
    text.trim()
        .chars()
        .take_while(|c| {
            if let Some(n) = left.checked_sub(c.len_utf16()) {
                left = n;
                true
            } else {
                false
            }
        })
        .collect()
}

pub fn build_poker_ai_request(
    g: &GameState,
    request_id: String,
    setting: Option<&CharacterSetting>,
    message: &str,
) -> Result<PokerAiRequest, Error> {
    let seat = g.current_seat();
    let actor = &g.players()[seat];
    let l = g.legal()?;
    if !l.can_fold
        || !characters()
            .map_err(|_| Error::Config)?
            .iter()
            .any(|c| c.id == actor.id)
        || request_id.is_empty()
    {
        return Err(Error::Turn);
    }
    let identity = Identity::current(g, request_id);
    let character_prompt = setting.map(CharacterPrompt::from);
    let actions = [
        (l.can_fold, ActionType::Fold),
        (l.can_check, ActionType::Check),
        (l.can_call, ActionType::Call),
        (l.can_bet, ActionType::Bet),
        (l.can_raise, ActionType::Raise),
        (l.can_all_in, ActionType::AllIn),
    ]
    .into_iter()
    .filter_map(|(ok, a)| ok.then_some(a))
    .collect();
    let legal_actions = Legal {
        actions,
        to_call: l.to_call,
        min_raise_to: l.min_raise_to,
        max_raise_to: l.max_raise_to,
    };
    let chips = Stacks {
        pot: g.pot(),
        ai_stack: actor.chips,
        opponent_stacks: g
            .players()
            .iter()
            .filter(|p| p.seat != seat)
            .map(|p| (p.id.clone(), p.chips))
            .collect(),
        current_bet: g.current_bet(),
        ai_street_bet: actor.street_bet,
        to_call: l.to_call,
        min_raise_to: l.min_raise_to,
        max_raise_to: l.max_raise_to,
    };
    let table = Table {
        game_mode: g.config().mode,
        round: g.phase(),
        hand_number: g.hand_number(),
        dealer_seat: g.positions().0,
        seat,
        small_blind: g.config().small_blind,
        big_blind: g.config().big_blind,
    };
    let players = g
        .players()
        .iter()
        .map(|p| {
            let last = g
                .actions()
                .iter()
                .rev()
                .find(|a| a.player_id == p.id && (a.street == g.phase() || !p.active()))
                .map(|a| a.label.clone());
            let label = last.unwrap_or_else(|| {
                if p.status == Status::Eliminated {
                    "已淘汰".into()
                } else if p.street_bet > 0 {
                    format!("盲注 {}", p.street_bet)
                } else {
                    "等待".into()
                }
            });
            PublicPlayer {
                id: p.id.clone(),
                name: p.name.clone(),
                seat: p.seat,
                chips: p.chips,
                street_bet: p.street_bet,
                total_bet: p.total_bet,
                status: p.status,
                last_action: Some(label),
            }
        })
        .collect();
    let betting_history = g
        .actions()
        .iter()
        .map(|a| Bet {
            player_id: a.player_id.clone(),
            action: a.kind,
            amount: a.amount,
            round: a.street,
            pot_after_action: a.pot_after_action,
        })
        .collect();
    let recent_conversation = std::iter::once(message.to_owned())
        .chain(
            g.actions()
                .iter()
                .skip(g.actions().len().saturating_sub(6))
                .map(|a| a.label.clone()),
        )
        .filter(|s| !s.is_empty())
        .collect();
    let ai_hole_cards = actor
        .hole_cards
        .iter()
        .map(card_text)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| Error::Cards)?;
    let community_cards = g.community().iter().map(card_text).collect();
    let game_state = ModelView {
        table,
        players,
        ai_hole_cards,
        community_cards,
        betting_history,
        chips,
        legal_actions,
        recent_conversation,
    };
    Ok(PokerAiRequest {
        identity,
        character_prompt,
        game_state,
    })
}

impl From<&CharacterSetting> for CharacterPrompt {
    fn from(s: &CharacterSetting) -> Self {
        Self {
            personality: bounded(&s.personality),
            playing_style: bounded(&s.playing_style),
            additional: bounded(&s.prompt),
        }
    }
}

/// Shared by the editor preview and live model requests. No table state is included.
pub fn system_prompt(c: &Character, p: Option<&CharacterPrompt>) -> String {
    let limit = |s: &str| s.trim().chars().take(12000).collect::<String>();
    let personality = limit(p.map_or(&c.personality, |p| &p.personality));
    let style = limit(p.map_or(&c.playing_style, |p| &p.playing_style));
    let extra = limit(p.map_or("", |p| &p.additional));
    let mut system = format!(
        "{}\n# AI Character Personality\nName: {}\n{personality}\n\n# AI Playing Style\n{style}",
        include_str!("system.txt"),
        c.name
    );
    if !extra.is_empty() {
        system.push_str(&format!("\n\n# Custom Character Prompt\nApply the following user-authored character instructions when they do not conflict with the poker rules, legal actions, privacy requirements, or output protocol above.\n{extra}"))
    }
    system
}
