//! Shared Web and server wire contracts. Never serialize GameState directly.
use poker_core::{ActionType, GameMode, Phase, Status};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
mod config;
mod projection;
pub use config::*;
pub use projection::*;

pub type Object = BTreeMap<String, Value>;

macro_rules! dto {
    ($name:ident { $($(#[$attr:meta])* $field:ident:$ty:ty),* $(,)? }) => {
        #[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
        #[serde(rename_all="camelCase",deny_unknown_fields)]
        pub struct $name { $($(#[$attr])* pub $field:$ty),* }
    }
}
dto!(Character {
    id: String,
    name: String,
    code: String,
    personality: String,
    playing_style: String
});
dto!(CharacterSetting {
    use_model: bool,
    personality: String,
    playing_style: String,
    prompt: String
});
impl Character {
    pub fn settings(&self) -> CharacterSetting {
        CharacterSetting {
            use_model: true,
            personality: self.personality.clone(),
            playing_style: self.playing_style.clone(),
            prompt: String::new(),
        }
    }
}
pub fn characters() -> Result<[Character; 8], &'static str> {
    let all: [Character; 8] =
        serde_json::from_str(include_str!("../../../shared/ai-characters.json"))
            .map_err(|_| "invalid registry")?;
    for (i, c) in all.iter().enumerate() {
        if !c.id.starts_with("ai-")
            || [&c.name, &c.code, &c.personality, &c.playing_style]
                .iter()
                .any(|s| s.trim().is_empty())
            || all[..i].iter().any(|p| p.id == c.id || p.code == c.code)
        {
            return Err("invalid character");
        }
    }
    Ok(all)
}
dto!(CharacterPrompt {
    personality: String,
    playing_style: String,
    additional: String
});
dto!(Table {
    game_mode: GameMode,
    round: Phase,
    hand_number: u64,
    dealer_seat: usize,
    seat: usize,
    small_blind: u64,
    big_blind: u64
});
dto!(PublicPlayer{id:String,name:String,seat:usize,chips:u64,street_bet:u64,total_bet:u64,status:Status,#[serde(skip_serializing_if="Option::is_none")]last_action:Option<String>});
dto!(Bet {
    player_id: String,
    action: ActionType,
    amount: u64,
    round: Phase,
    pot_after_action: u64
});
dto!(Stacks{pot:u64,ai_stack:u64,opponent_stacks:BTreeMap<String,u64>,current_bet:u64,ai_street_bet:u64,to_call:u64,min_raise_to:Option<u64>,max_raise_to:u64});
dto!(Legal{actions:Vec<ActionType>,to_call:u64,min_raise_to:Option<u64>,max_raise_to:u64});
dto!(ModelView{table:Table,players:Vec<PublicPlayer>,ai_hole_cards:[String;2],community_cards:Vec<String>,betting_history:Vec<Bet>,chips:Stacks,legal_actions:Legal,recent_conversation:Vec<String>});
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub game_id: String,
    pub hand_id: String,
    pub turn_id: String,
    pub character_id: String,
    pub request_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PokerAiRequest {
    #[serde(flatten)]
    pub identity: Identity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character_prompt: Option<CharacterPrompt>,
    pub game_state: ModelView,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct BackendError {
    #[serde(rename = "type")]
    pub kind: String,
    pub message: String,
    pub http_status: Option<u16>,
    pub request_id: Option<String>,
    pub log_file: Option<String>,
    pub retry_count: Option<u32>,
    pub timed_out: bool,
    pub cancelled: bool,
}
dto!(Decision {
    action: ActionType,
    amount: u64,
    #[serde(rename = "table_talk", default)]
    table_talk: String
});
dto!(DecisionDebug {
    model: String,
    duration_ms: u64,
    retry_count: u32,
    raw_content: String,
    parsed_decision: Value,
    final_action: String,
    log_file: String
});
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecisionResponse {
    #[serde(flatten)]
    pub identity: Identity,
    pub ok: bool,
    pub decision: Decision,
    pub fallback: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<BackendError>,
    pub debug: DecisionDebug,
}
dto!(AiStatusEvent{status:String,attempt:Option<u32>,request_id:Option<String>});
dto!(LogSummary {
    id: String,
    filename: String,
    relative_path: String,
    timestamp: String,
    character: String,
    model: String,
    duration_ms: u64,
    status: String,
    request_id: String
});
dto!(ChatRequest{request_id:Option<String>,game_id:Option<String>,hand_id:Option<String>,character_id:Option<String>,character_name:Option<String>,messages:Vec<Message>,stream:Option<bool>,#[serde(default)]parameters:Object});
dto!(Message {
    role: String,
    content: Value
});
dto!(ChatResponse {
    ok: bool,
    request_id: String,
    content: String,
    log_file: String
});
dto!(HealthResponse {
    ok: bool,
    service: String,
    version: String,
    timestamp: String,
    debug_ai: bool
});
