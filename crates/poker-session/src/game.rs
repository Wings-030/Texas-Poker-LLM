use super::*;
use poker_ai::Difficulty;
use poker_protocol::{build_poker_ai_request, DecisionResponse, Identity, PokerAiRequest};

#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub generation: u64,
    pub id: Identity,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Runtime {
    Ready,
    WaitingForAI(Ticket),
    Animating,
    WaitingForNextHand,
    Suspended,
}

pub enum Command {
    Start(TableConfig, String, Vec<Card>),
    Resume,
    Suspend,
    Import(Box<SaveDataV1>),
    Settings(Preferences),
    Human(Move),
    Next(u64, Vec<Card>),
    AnimationDone(u64),
    Ask(String),
    Answer(Ticket, Box<DecisionResponse>),
    Offline(Ticket),
    Cancel(Ticket),
}
#[derive(Default)]
pub struct Effects {
    pub save: bool,
    pub presentation: Vec<Presentation>,
    pub request: Option<PokerAiRequest>,
    pub cancel: Option<String>,
    pub stale: Option<Identity>,
    pub talk: Option<(String, String)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WakeKind {
    AskAi,
    NextHand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wake {
    pub generation: u64,
    pub kind: WakeKind,
    pub delay_ms: u32,
}

pub struct GameSession {
    config: Option<TableConfig>,
    data: SaveDataV1,
    game: Option<GameState>,
    generation: u64,
    runtime: Runtime,
}
impl GameSession {
    pub fn load(mut data: SaveDataV1) -> Result<Self> {
        let game = data
            .active_game
            .as_ref()
            .map(SavedGame::restore)
            .transpose()?;
        Ok(Self {
            config: data.active_game.take().map(|s| s.config),
            data,
            game,
            generation: 0,
            runtime: Runtime::Suspended,
        })
    }
    /// Materialize the active game only at the persistence boundary.
    pub fn data(&self) -> SaveDataV1 {
        let mut snapshot = self.data.clone();
        if let (Some(game), Some(config)) = (&self.game, &self.config) {
            snapshot.active_game = Some(SavedGame::capture(game, config.clone()));
        }
        snapshot
    }
    pub fn settings(&self) -> &Preferences {
        &self.data.settings
    }
    pub fn statistics(&self) -> &Statistics {
        &self.data.statistics
    }
    pub fn history(&self) -> &[HandRecord] {
        &self.data.history
    }
    pub fn next_wake(&self) -> Option<Wake> {
        let g = self.game()?;
        let delay = match g.config().speed {
            GameSpeed::Instant => 0,
            GameSpeed::Fast => 250,
            GameSpeed::Normal => 600,
        };
        let (kind, delay_ms) = match self.runtime {
            Runtime::Ready if g.current_seat() != 0 => (WakeKind::AskAi, delay),
            Runtime::WaitingForNextHand if self.settings().auto_next_hand && !g.is_finished() => {
                (WakeKind::NextHand, delay * 3 + 250)
            }
            _ => return None,
        };
        Some(Wake {
            generation: self.generation,
            kind,
            delay_ms,
        })
    }
    pub fn game(&self) -> Option<&GameState> {
        self.game.as_ref()
    }
    pub fn can_resume(&self) -> bool {
        self.game().is_some_and(|g| !g.is_finished())
    }
    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn ticket(&self) -> Option<Ticket> {
        match &self.runtime {
            Runtime::WaitingForAI(t) => Some(t.clone()),
            _ => None,
        }
    }
    fn table(&self) -> Result<&GameState> {
        self.game.as_ref().ok_or(Error::Phase)
    }
    pub fn config(&self) -> Result<&TableConfig> {
        self.config.as_ref().ok_or(Error::Config)
    }
    fn invalidate(&mut self, out: &mut Effects) {
        out.cancel = self.ticket().map(|t| t.id.request_id);
        self.generation += 1;
        self.runtime = Runtime::Suspended;
    }
    fn ready(&mut self) {
        self.runtime = match self.game.as_ref() {
            None => Runtime::Suspended,
            Some(g) if g.result().is_some() => Runtime::WaitingForNextHand,
            _ => Runtime::Ready,
        }
    }
    fn local(&self, random: impl FnMut() -> f64) -> Result<Move> {
        let level = match self.config()?.ai_difficulty.as_str() {
            "easy" => Difficulty::Easy,
            "hard" => Difficulty::Hard,
            _ => Difficulty::Normal,
        };
        poker_ai::decide(self.table()?, level, random)
    }
    fn apply(
        &mut self,
        next: GameState,
        config: TableConfig,
        new_hand: bool,
        now: u64,
        out: &mut Effects,
    ) -> Result<()> {
        if next.result().is_some() {
            self.data.settle(&next, now)?;
        }
        if new_hand {
            out.presentation.push(Presentation::Deal)
        }
        let offset = if new_hand {
            0
        } else {
            self.table()?.replay().len()
        };
        let mut board = if new_hand {
            0
        } else {
            self.table()?.community().len()
        };
        for step in next.replay().iter().skip(offset) {
            if let Some(a) = &step.action {
                out.presentation.push(Presentation::Action(a.clone()))
            }
            if step.community_cards.len() > board {
                out.presentation
                    .push(Presentation::Board(step.community_cards[board..].to_vec()));
                board = step.community_cards.len();
            }
        }
        if let Some(r) = next.result() {
            out.presentation.push(Presentation::Award(r.awards.clone()))
        }
        self.config = Some(TableConfig {
            rules: next.config().clone(),
            ..config
        });
        self.game = Some(next);
        self.generation += 1;
        out.save = true;
        if self.data.settings.animation
            && self.data.settings.speed != GameSpeed::Instant
            && !out.presentation.is_empty()
        {
            self.runtime = Runtime::Animating
        } else {
            self.ready()
        }
        Ok(())
    }
    fn act(&mut self, m: Move, now: u64, out: &mut Effects) -> Result<()> {
        let g = self.table()?;
        let next = g.act(&g.players()[g.current_seat()].id, m, now)?;
        self.apply(next, self.config()?.clone(), false, now, out)
    }
    fn owns(&self, t: &Ticket) -> bool {
        matches!(&self.runtime,Runtime::WaitingForAI(current) if current==t)
            && self.generation == t.generation
            && self.game.as_ref().is_some_and(|g| t.id.matches_turn(g))
    }

    pub fn dispatch(
        &mut self,
        cmd: Command,
        now: u64,
        mut random: impl FnMut() -> f64,
    ) -> Result<Effects> {
        use Command::*;
        let mut out = Effects::default();
        match cmd {
            Start(cfg, id, deck) => {
                let g = cfg.start(id, deck)?;
                let mode = g.config().mode;
                let speed = g.config().speed;
                out.cancel = self.ticket().map(|t| t.id.request_id);
                self.data.settings.speed = speed;
                self.apply(g, cfg, true, now, &mut out)?;
                self.data.statistics.started(mode);
            }
            Resume if self.runtime == Runtime::Suspended && self.can_resume() => {
                self.generation += 1;
                self.ready()
            }
            Suspend => self.invalidate(&mut out),
            Import(data) => {
                let next = Self::load(*data)?;
                self.invalidate(&mut out);
                self.game = next.game;
                self.config = next.config;
                self.data = next.data;
                out.save = true;
            }
            Settings(prefs) => {
                if let Some(g) = &mut self.game {
                    g.set_speed(prefs.speed)
                }
                if let Some(s) = &mut self.config {
                    s.rules.speed = prefs.speed
                }
                self.data.settings = prefs;
                out.save = true;
            }
            AnimationDone(gen) if gen == self.generation && self.runtime == Runtime::Animating => {
                self.ready()
            }
            Next(gen, deck)
                if gen == self.generation && self.runtime == Runtime::WaitingForNextHand =>
            {
                let g = self.table()?.next_hand(deck)?;
                if g.phase() == Phase::Finished {
                    self.game = Some(g);
                    self.generation += 1;
                    out.save = true;
                } else {
                    self.apply(g, self.config()?.clone(), true, now, &mut out)?
                }
            }
            Human(m) if self.runtime == Runtime::Ready && self.table()?.current_seat() == 0 => {
                self.act(m, now, &mut out)?
            }
            Ask(request_id)
                if self.runtime == Runtime::Ready && self.table()?.current_seat() != 0 =>
            {
                let g = self.table()?;
                let actor = &g.players()[g.current_seat()];
                let setting = self.data.settings.ai_characters.get(&actor.id);
                if setting.is_some_and(|s| !s.use_model) {
                    self.act(self.local(&mut random)?, now, &mut out)?;
                } else {
                    let message = g
                        .replay()
                        .last()
                        .map(|s| s.action_text.as_str())
                        .unwrap_or("");
                    let request = build_poker_ai_request(g, request_id, setting, message)?;
                    self.runtime = Runtime::WaitingForAI(Ticket {
                        generation: self.generation,
                        id: request.identity.clone(),
                    });
                    out.request = Some(request);
                }
            }
            Answer(t, r) => {
                if !self.owns(&t) || t.id != r.identity {
                    out.stale = Some(r.identity)
                } else {
                    let d = r.decision;
                    let m = match d.action {
                        ActionType::Call => Move::Call,
                        ActionType::Check => Move::Check,
                        ActionType::Fold => Move::Fold,
                        ActionType::AllIn => Move::AllIn,
                        ActionType::Bet => Move::BetTo(d.amount),
                        ActionType::Raise => Move::RaiseTo(d.amount),
                    };
                    self.act(m, now, &mut out)?;
                    if !d.table_talk.is_empty() {
                        out.talk = Some((t.id.character_id, d.table_talk))
                    }
                }
            }
            Cancel(ref t) | Offline(ref t) => {
                if self.owns(t) {
                    // Commit synchronously. Only after generation changes may the caller send DELETE.
                    self.act(self.local(&mut random)?, now, &mut out)?;
                    if matches!(cmd, Cancel(_)) {
                        out.cancel = Some(t.id.request_id.clone())
                    }
                }
            }
            AnimationDone(_) | Next(..) => {}
            _ => return Err(Error::Turn),
        }
        Ok(out)
    }
}
