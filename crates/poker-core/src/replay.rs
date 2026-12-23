use super::*;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAction {
    pub player_id: String,
    #[serde(rename = "type")]
    pub kind: ActionType,
    pub amount: Chips,
    pub street: Phase,
    pub pot_after_action: Chips,
    pub timestamp: u64,
    pub label: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandResult {
    pub winner_ids: Vec<String>,
    pub awards: Vec<Award>,
    pub evaluations: ById<Evaluation>,
    pub net: ById<Net>,
    pub reason: Reason,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayStep {
    pub index: usize,
    pub street: Phase,
    pub community_cards: Vec<Card>,
    pub pot: Chips,
    pub player_chips: ById<Chips>,
    pub current_player_id: String,
    pub current_bet: Chips,
    pub action_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<PlayerAction>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatRecord {
    pub id: String,
    pub name: String,
    pub seat: usize,
    pub starting_chips: Chips,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandRecord {
    pub id: String,
    pub hand_number: u64,
    pub mode: GameMode,
    pub timestamp: u64,
    pub players: Vec<SeatRecord>,
    pub dealer_index: usize,
    pub small_blind: Chips,
    pub big_blind: Chips,
    pub hero_cards: Vec<Card>,
    pub community_cards: Vec<Card>,
    pub revealed_hole_cards: ById<Vec<Card>>,
    pub actions: Vec<PlayerAction>,
    pub replay: Vec<ReplayStep>,
    pub result: HandResult,
}
impl GameState {
    pub(super) fn snapshot(&mut self, action_text: String, action: Option<PlayerAction>) {
        self.replay.push(ReplayStep {
            index: self.replay.len(),
            street: self.phase,
            community_cards: self.board.clone(),
            pot: self.pot,
            player_chips: self
                .players
                .iter()
                .map(|p| (p.id.clone(), p.chips))
                .collect(),
            current_player_id: self.players[self.seat].id.clone(),
            current_bet: self.current_bet,
            action_text,
            action,
        })
    }
    pub fn record(&self, timestamp: u64) -> Result<HandRecord> {
        let result = self.result.clone().ok_or(Error::Phase)?;
        let revealed_hole_cards = self
            .players
            .iter()
            .filter(|p| result.reason == Reason::Showdown && p.live())
            .map(|p| (p.id.clone(), p.hole_cards.clone()))
            .collect();
        Ok(HandRecord {
            id: format!("{}-hand-{}", self.id, self.hand),
            hand_number: self.hand,
            mode: self.config.mode,
            timestamp: safe(timestamp)?,
            players: self
                .players
                .iter()
                .map(|p| SeatRecord {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    seat: p.seat,
                    starting_chips: p.starting_chips,
                })
                .collect(),
            dealer_index: self.dealer,
            small_blind: self.config.small_blind,
            big_blind: self.config.big_blind,
            hero_cards: self.players[0].hole_cards.clone(),
            community_cards: self.board.clone(),
            revealed_hole_cards,
            actions: self.actions.clone(),
            replay: self.replay.clone(),
            result,
        })
    }
}
