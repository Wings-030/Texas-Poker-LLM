use super::*;
use serde_json::{json, Value};
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    pub language: String,
    pub sound: bool,
    pub animation: bool,
    pub speed: GameSpeed,
    pub auto_next_hand: bool,
    pub card_style: String,
    pub show_hints: bool,
    pub show_hand_name: bool,
    pub beginner_help: bool,
    pub ai_characters: BTreeMap<String, CharacterSetting>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: "zh".into(),
            sound: false,
            animation: true,
            speed: GameSpeed::Normal,
            auto_next_hand: false,
            card_style: "classic".into(),
            show_hints: true,
            show_hand_name: true,
            beginner_help: true,
            ai_characters: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableConfig {
    #[serde(flatten)]
    pub rules: GameConfig,
    pub player_count: usize,
    #[serde(default)]
    pub ai_player_ids: Vec<String>,
    pub starting_chips: u64,
    pub ai_difficulty: String,
}
impl TableConfig {
    pub fn start(&self, id: String, deck: Vec<Card>) -> Result<GameState> {
        let registry = characters().map_err(|_| Error::Config)?;
        if self.player_count != self.ai_player_ids.len() + 1 || self.starting_chips == 0 {
            return Err(Error::Config);
        }
        let mut seats = vec![("hero".into(), "USER".into(), self.starting_chips)];
        for key in &self.ai_player_ids {
            let c = registry
                .iter()
                .find(|c| &c.id == key)
                .ok_or(Error::Config)?;
            seats.push((c.id.clone(), c.name.clone(), self.starting_chips))
        }
        GameState::start(id, self.rules.clone(), seats, self.player_count - 1, deck)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedSeat {
    #[serde(flatten)]
    player: Player,
    is_human: bool,
    #[serde(default)]
    last_action: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGame {
    pub id: String,
    pub config: TableConfig,
    players: Vec<SavedSeat>,
    deck: Vec<Card>,
    deck_index: usize,
    community_cards: Vec<Card>,
    dealer_index: usize,
    small_blind_index: usize,
    big_blind_index: usize,
    current_player_index: usize,
    phase: Phase,
    hand_number: u64,
    current_bet: u64,
    min_raise: u64,
    pot_total: u64,
    actions: Vec<PlayerAction>,
    replay: Vec<ReplayStep>,
    result: Option<HandResult>,
    tournament: Option<TournamentState>,
    message: String,
}
fn normalize(id: &str, name: &mut String) {
    if id == "hero" {
        *name = "USER".into()
    } else if let Ok(all) = characters() {
        if let Some(c) = all.into_iter().find(|c| c.id == id) {
            *name = c.name
        }
    }
}
impl SavedGame {
    pub fn capture(g: &GameState, mut config: TableConfig) -> Self {
        let (dealer_index, small_blind_index, big_blind_index) = g.positions();
        config.rules = g.config().clone();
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
                SavedSeat {
                    player: p.clone(),
                    is_human: p.seat == 0,
                    last_action: last.unwrap_or_else(|| {
                        if p.status == Status::Eliminated {
                            "已淘汰".into()
                        } else if p.street_bet > 0 {
                            format!("盲注 {}", p.street_bet)
                        } else {
                            "等待".into()
                        }
                    }),
                }
            })
            .collect();
        Self {
            id: g.id().into(),
            config,
            players,
            deck: g.save_deck().to_vec(),
            deck_index: g.deck_index(),
            community_cards: g.community().to_vec(),
            dealer_index,
            small_blind_index,
            big_blind_index,
            current_player_index: g.current_seat(),
            phase: g.phase(),
            hand_number: g.hand_number(),
            current_bet: g.current_bet(),
            min_raise: g.min_raise(),
            pot_total: g.pot(),
            actions: g.actions().to_vec(),
            replay: g.replay().to_vec(),
            result: g.result().cloned(),
            tournament: g.tournament().cloned(),
            message: g
                .replay()
                .last()
                .map(|s| s.action_text.trim_start_matches("摊牌：").into())
                .unwrap_or_default(),
        }
    }
    pub fn restore(&self) -> Result<GameState> {
        if self.players.len() != self.config.player_count
            || self
                .players
                .iter()
                .any(|s| s.is_human != (s.player.seat == 0))
            || self.config.starting_chips == 0
        {
            return Err(Error::Config);
        }
        let players = self
            .players
            .iter()
            .map(|s| {
                let mut p = s.player.clone();
                normalize(&p.id, &mut p.name);
                p
            })
            .collect();
        let game = GameState::resume(
            HandSeed {
                id: self.id.clone(),
                config: self.config.rules.clone(),
                players,
                dealer: self.dealer_index,
                hand: self.hand_number,
                deck: self.deck.clone(),
                tournament: self.tournament.clone(),
                finished: self.phase == Phase::Finished,
            },
            &self.actions,
        )?;
        if game.positions()
            != (
                self.dealer_index,
                self.small_blind_index,
                self.big_blind_index,
            )
            || game.community() != self.community_cards
            || game.deck_index() != self.deck_index
            || game.phase() != self.phase
            || game.current_seat() != self.current_player_index
            || game.pot() != self.pot_total
            || game.current_bet() != self.current_bet
            || game.min_raise() != self.min_raise
            || json!(game.result()) != json!(self.result)
        {
            return Err(Error::Config);
        }
        Ok(game)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDataV1 {
    pub version: u8,
    #[serde(default)]
    pub settings: Preferences,
    #[serde(default)]
    pub statistics: Statistics,
    #[serde(default)]
    pub history: Vec<HandRecord>,
    pub active_game: Option<SavedGame>,
}
impl Default for SaveDataV1 {
    fn default() -> Self {
        Self {
            version: 1,
            settings: Preferences::default(),
            statistics: Statistics::default(),
            history: vec![],
            active_game: None,
        }
    }
}
fn safe(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_i64().is_some_and(|i| i.unsigned_abs() <= MAX),
        Value::Array(a) => a.iter().all(safe),
        Value::Object(o) => o.values().all(safe),
        _ => true,
    }
}
fn normalize_record(r: &mut HandRecord) -> Result<()> {
    if !(2..=9).contains(&r.players.len()) || r.hero_cards.len() != 2 || r.community_cards.len() > 5
    {
        return Err(Error::Config);
    }
    let mut visible = [r.hero_cards.clone(), r.community_cards.clone()].concat();
    for (id, cards) in &r.revealed_hole_cards {
        if r.result.reason != Reason::Showdown
            || cards.len() != 2
            || r.actions
                .iter()
                .any(|a| a.player_id == *id && a.kind == ActionType::Fold)
        {
            return Err(Error::Cards);
        }
        if id != "hero" {
            visible.extend(cards)
        } else if cards != &r.hero_cards {
            return Err(Error::Cards);
        }
    }
    if visible
        .iter()
        .enumerate()
        .any(|(i, c)| visible[..i].contains(c))
    {
        return Err(Error::Cards);
    }
    for p in &mut r.players {
        normalize(&p.id, &mut p.name)
    }
    let name = |id: &str| {
        r.players
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.as_str())
            .unwrap_or("玩家")
    };
    let winners = r
        .result
        .winner_ids
        .iter()
        .map(|id| name(id))
        .collect::<Vec<_>>()
        .join("、");
    let message = if r.result.reason == Reason::Showdown {
        format!("{winners} 赢得底池")
    } else {
        format!(
            "{winners} 无需摊牌赢得 {}",
            r.result
                .awards
                .iter()
                .map(|a| a.amount)
                .try_fold(0u64, u64::checked_add)
                .ok_or(Error::Amount)?
        )
    };
    let len = r.replay.len();
    for (i, step) in r.replay.iter_mut().enumerate() {
        if let Some(a) = &step.action {
            step.action_text = format!("{} {}", name(&a.player_id), a.label)
        } else if i + 1 == len {
            step.action_text = if step.action_text.starts_with("摊牌：") {
                format!("摊牌：{message}")
            } else {
                message.clone()
            }
        }
    }
    Ok(())
}
impl SaveDataV1 {
    pub fn decode(text: &str) -> Result<Self> {
        let v: Value = serde_json::from_str(text).map_err(|_| Error::Config)?;
        if !safe(&v) {
            return Err(Error::Amount);
        }
        let mut data: Self = serde_json::from_value(v).map_err(|_| Error::Config)?;
        if data.version != 1 {
            return Err(Error::Config);
        }
        if let Some(saved) = data.active_game.take() {
            let game = saved.restore()?;
            data.active_game = Some(SavedGame::capture(&game, saved.config));
        }
        data.history.truncate(300);
        for r in &mut data.history {
            normalize_record(r)?
        }
        Ok(data)
    }
    pub fn encode(&self) -> Result<String> {
        let v = json!(self);
        if !safe(&v) {
            return Err(Error::Amount);
        }
        Ok(v.to_string())
    }
    pub fn settle(&mut self, g: &GameState, now: u64) -> Result<bool> {
        let r = g.record(now)?;
        if self.history.iter().any(|old| old.id == r.id) {
            return Ok(false);
        }
        let mut stats = self.statistics.clone();
        stats.record(&r);
        if let Some(t) = g.tournament() {
            if t.champion_id.as_deref() == Some("hero") {
                stats.tournament_wins += 1;
                stats.best_tournament_place = Some(1)
            } else if let Some(place) = g.players()[0].finish_place {
                stats.best_tournament_place =
                    Some(stats.best_tournament_place.unwrap_or(place).min(place))
            }
        }
        if !safe(&json!(stats)) {
            return Err(Error::Amount);
        }
        self.statistics = stats;
        self.history.insert(0, r);
        self.history.truncate(300);
        Ok(true)
    }
}
