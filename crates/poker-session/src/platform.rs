use super::*;
use poker_protocol::{
    AiStatusEvent, BackendError, ChatRequest, DecisionResponse, Identity, PokerAiRequest,
};
use serde_json::Value;
use std::{future::Future, pin::Pin, rc::Rc};

pub type Task<T> = Pin<Box<dyn Future<Output = T>>>;
pub type ApiResult<T> = std::result::Result<T, Box<BackendError>>;
pub type StorageResult<T> = std::result::Result<T, String>;
pub enum Api {
    Health,
    Config,
    Update(Value),
    ClearConfig,
    Models,
    Test,
    Cancel(String),
    Stale(Identity),
    Chat(Box<ChatRequest>),
    Logs,
    Log(String),
    Download(String),
    ClearLogs,
}
pub trait AiGateway {
    fn request(&self, api: Api) -> Task<ApiResult<Value>>;
    fn decision(
        &self,
        request: PokerAiRequest,
        status: Rc<dyn Fn(AiStatusEvent)>,
    ) -> Task<ApiResult<DecisionResponse>>;
}
pub trait SaveStore {
    fn load(&self) -> Task<StorageResult<SaveDataV1>>;
    fn write(&self, data: SaveDataV1) -> Task<StorageResult<()>>;
    fn export(&self, json: String) -> StorageResult<()>;
    fn import(&self, json: &str) -> Result<SaveDataV1> {
        SaveDataV1::decode(json)
    }
}
pub trait Clock {
    fn now(&self) -> u64;
    fn wait(&self, millis: u32) -> Task<()>;
}
pub trait DeckSource {
    fn random(&self) -> f64;
    fn deck(&self) -> Result<Vec<Card>> {
        shuffle(|n| (self.random() * n as f64) as usize)
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Deal,
    Bet,
    Pot,
    Flip,
    Fold,
    Win,
}
#[derive(Clone, Debug)]
pub enum Presentation {
    Deal,
    Action(PlayerAction),
    Board(Vec<Card>),
    Award(Vec<Award>),
}
pub trait TableEffects {
    fn sound(&self, cue: Cue);
    fn play(&self, plan: Vec<Presentation>, generation: u64) -> Task<u64>;
    fn cancel(&self);
}
/// Only the current writer can acknowledge a revision. Coalesce intervening
/// snapshots and retain the newest one on failure, including during import.
#[derive(Default)]
pub struct SaveQueue {
    loaded: bool,
    revision: u64,
    writing: Option<u64>,
    latest: Option<SaveDataV1>,
    pub failure: Option<String>,
}
impl SaveQueue {
    pub fn loaded(&mut self) {
        self.loaded = true
    }
    pub fn enqueue(&mut self, snapshot: SaveDataV1) {
        if self.loaded {
            self.revision += 1;
            self.latest = Some(snapshot)
        }
    }
    pub fn begin(&mut self) -> Option<(u64, SaveDataV1)> {
        if self.writing.is_some() || self.failure.is_some() {
            return None;
        }
        let snapshot = self.latest.clone()?;
        self.writing = Some(self.revision);
        Some((self.revision, snapshot))
    }
    pub fn finish(&mut self, revision: u64, result: StorageResult<()>) {
        if self.writing != Some(revision) {
            return;
        }
        self.writing = None;
        match result {
            Ok(()) if revision == self.revision => self.latest = None,
            Err(e) => self.failure = Some(e),
            _ => {}
        }
    }
    pub fn retry(&mut self) {
        self.failure = None
    }
}
