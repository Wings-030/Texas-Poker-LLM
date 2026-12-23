//! Deterministic Hold'em. The caller supplies seats, deck order, game ID and timestamps.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub mod betting;
pub mod deck;
pub mod evaluator;
mod flow;
mod invariants;
pub mod pots;
mod replay;
pub mod tournament;
pub use betting::*;
pub use deck::*;
pub use evaluator::*;
pub use pots::*;
pub use replay::*;
pub use tournament::*;

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Amount,
    Cards,
    Config,
    Turn,
    Action,
    Phase,
    Conservation,
}
pub const MAX: u64 = (1 << 53) - 1;
pub type Chips = u64;
pub type Net = i64;
fn safe(n: u64) -> Result<u64> {
    (n <= MAX).then_some(n).ok_or(Error::Amount)
}
fn add(a: u64, b: u64) -> Result<u64> {
    safe(a.checked_add(b).ok_or(Error::Amount)?)
}
fn sub(a: u64, b: u64) -> Result<u64> {
    safe(a.checked_sub(b).ok_or(Error::Amount)?)
}
fn sum(v: impl IntoIterator<Item = u64>) -> Result<u64> {
    v.into_iter().try_fold(0, add)
}
type ById<T> = BTreeMap<String, T>;

macro_rules! kind {
    ($name:ident { $($variant:ident),+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { $($variant),+ }
    }
}
kind!(GameMode { Quick, Tournament });
kind!(GameSpeed {
    Normal,
    Fast,
    Instant
});
kind!(Phase {
    Preflop,
    Flop,
    Turn,
    River,
    Showdown,
    Finished
});
kind!(Status {
    Active,
    Folded,
    AllIn,
    Eliminated
});
kind!(ActionType {
    Fold,
    Check,
    Call,
    Bet,
    Raise,
    AllIn
});
kind!(Reason {
    Showdown,
    Uncontested
});

#[derive(Debug, Clone)]
pub struct GameConfig {
    pub mode: GameMode,
    pub speed: GameSpeed,
    pub small_blind: Chips,
    pub big_blind: Chips,
    pub hands_per_level: u32,
}
#[derive(Clone, Debug)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub seat: usize,
    pub chips: Chips,
    pub starting_chips: Chips,
    pub street_bet: Chips,
    pub total_bet: Chips,
    pub status: Status,
    pub acted: bool,
    pub hole_cards: Vec<Card>,
    pub finish_place: Option<usize>,
}
impl Player {
    pub fn active(&self) -> bool {
        self.status == Status::Active
    }
    pub fn live(&self) -> bool {
        matches!(self.status, Status::Active | Status::AllIn)
    }
    fn pay(&mut self, n: Chips) -> Result<()> {
        self.chips = sub(self.chips, n)?;
        self.street_bet = add(self.street_bet, n)?;
        self.total_bet = add(self.total_bet, n)?;
        if self.chips == 0 {
            self.status = Status::AllIn
        }
        Ok(())
    }
}
#[derive(Clone)]
pub struct GameState {
    id: String,
    config: GameConfig,
    players: Vec<Player>,
    deck: Deck,
    board: Vec<Card>,
    dealer: usize,
    small: usize,
    big: usize,
    seat: usize,
    phase: Phase,
    hand: u64,
    current_bet: Chips,
    min_raise: Chips,
    pot: Chips,
    actions: Vec<PlayerAction>,
    replay: Vec<ReplayStep>,
    result: Option<HandResult>,
    tournament: Option<TournamentState>,
}
impl GameState {
    pub fn players(&self) -> &[Player] {
        &self.players
    }
    pub fn config(&self) -> &GameConfig {
        &self.config
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn current_seat(&self) -> usize {
        self.seat
    }
    pub fn positions(&self) -> (usize, usize, usize) {
        (self.dealer, self.small, self.big)
    }
    pub fn community(&self) -> &[Card] {
        &self.board
    }
    pub fn deck_index(&self) -> usize {
        self.deck.cursor
    }
    pub fn pot(&self) -> Chips {
        self.pot
    }
    pub fn current_bet(&self) -> Chips {
        self.current_bet
    }
    pub fn min_raise(&self) -> Chips {
        self.min_raise
    }
    pub fn result(&self) -> Option<&HandResult> {
        self.result.as_ref()
    }
    pub fn tournament(&self) -> Option<&TournamentState> {
        self.tournament.as_ref()
    }
    pub fn actions(&self) -> &[PlayerAction] {
        &self.actions
    }
    pub fn hand_number(&self) -> u64 {
        self.hand
    }
    pub fn id(&self) -> &str {
        &self.id
    }
}
