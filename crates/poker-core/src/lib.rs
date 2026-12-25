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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameConfig {
    pub mode: GameMode,
    pub speed: GameSpeed,
    pub small_blind: Chips,
    pub big_blind: Chips,
    pub hands_per_level: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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
/// Public facts from one transition. Neither a persisted replay nor a deck projection.
#[derive(Debug, Clone)]
pub enum HandEvent {
    Deal,
    Action(PlayerAction),
    Refund { player_id: String, amount: Chips },
    Collect(Vec<String>),
    Board(Vec<Card>),
    Award(Vec<Award>),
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
    events: Vec<HandEvent>,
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

impl GameState {
    pub fn take_events(&mut self) -> Vec<HandEvent> {
        std::mem::take(&mut self.events)
    }
    pub fn replay(&self) -> &[ReplayStep] {
        &self.replay
    }
    /// Private persistence only. Public views must use an explicit projection.
    pub fn save_deck(&self) -> &[Card] {
        &self.deck.cards
    }
    pub fn set_speed(&mut self, speed: GameSpeed) {
        self.config.speed = speed
    }

    /// Restore a hand by replaying paid amounts against freshly derived legal actions.
    /// Saved player stacks and hidden cards are checked, never trusted as transitions.
    pub fn resume(seed: HandSeed, actions: &[PlayerAction]) -> Result<Self> {
        let HandSeed {
            id,
            config,
            players,
            dealer,
            hand,
            deck,
            tournament,
            finished,
        } = seed;
        if hand == 0
            || hand > MAX
            || dealer >= players.len()
            || players.len() > 9
            || (config.mode == GameMode::Tournament) != tournament.is_some()
        {
            return Err(Error::Config);
        }
        let mut initial = config.clone();
        initial.mode = GameMode::Quick;
        let seats = players
            .iter()
            .map(|p| (p.id.clone(), p.name.clone(), p.starting_chips))
            .collect();
        let mut g = Self::start(
            id,
            initial,
            seats,
            (dealer + players.len() - 1) % players.len(),
            deck,
        )?;
        if g.dealer != dealer {
            return Err(Error::Config);
        }
        g.hand = hand;
        for a in actions {
            let target = add(g.players[g.seat].street_bet, a.amount)?;
            let m = match a.kind {
                ActionType::Bet => Move::BetTo(target),
                ActionType::Raise => Move::RaiseTo(target),
                ActionType::Call => Move::Call,
                ActionType::Fold => Move::Fold,
                ActionType::AllIn => Move::AllIn,
                ActionType::Check => Move::Check,
            };
            g = g.act(&a.player_id, m, a.timestamp)?;
            let applied = g.actions.last().ok_or(Error::Action)?;
            if (applied.amount, applied.street, applied.pot_after_action)
                != (a.amount, a.street, a.pot_after_action)
            {
                return Err(Error::Action);
            }
        }
        if let Some(t) = &tournament {
            blinds(t.blind_level)?;
            if t.eliminated_player_ids
                .iter()
                .chain(&t.final_standings)
                .chain(&t.champion_id)
                .any(|id| !players.iter().any(|p| p.id == *id))
            {
                return Err(Error::Config);
            }
        }
        for (p, saved) in g.players.iter_mut().zip(&players) {
            if saved.seat != p.seat
                || saved.hole_cards != p.hole_cards
                || saved.status != p.status
                || saved.acted != p.acted
                || (saved.total_bet, saved.street_bet, saved.chips)
                    != (p.total_bet, p.street_bet, p.chips)
                || saved
                    .finish_place
                    .is_some_and(|n| n == 0 || n > players.len())
            {
                return Err(Error::Config);
            }
            p.finish_place = saved.finish_place;
        }
        if finished {
            if g.result.is_none()
                || (g.players[0].chips > 0 && g.players.iter().filter(|p| p.chips > 0).count() > 1)
            {
                return Err(Error::Phase);
            }
            g.phase = Phase::Finished;
        }
        g.config = config;
        g.tournament = tournament;
        g.events.clear();
        g.verify()?;
        Ok(g)
    }
}
pub struct HandSeed {
    pub id: String,
    pub config: GameConfig,
    pub players: Vec<Player>,
    pub dealer: usize,
    pub hand: u64,
    pub deck: Vec<Card>,
    pub tournament: Option<TournamentState>,
    pub finished: bool,
}
