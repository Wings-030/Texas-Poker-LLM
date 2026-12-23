use super::*;
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StartingHand {
    pub key: String,
    pub hands: u64,
    pub wins: u64,
    pub net_chips: i64,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Statistics {
    pub games: u64,
    pub quick_games: u64,
    pub tournaments: u64,
    pub hands: u64,
    pub hands_won: u64,
    pub vpip_hands: u64,
    pub pfr_hands: u64,
    pub showdowns: u64,
    pub showdown_wins: u64,
    pub net_chips: i64,
    pub biggest_win: i64,
    pub biggest_loss: i64,
    pub all_ins: u64,
    pub all_in_wins: u64,
    pub folds: u64,
    pub calls: u64,
    pub raises: u64,
    pub successful_bluffs: u64,
    pub tournament_wins: u64,
    pub best_tournament_place: Option<usize>,
    pub current_win_streak: u64,
    pub current_loss_streak: u64,
    pub longest_win_streak: u64,
    pub longest_loss_streak: u64,
    pub starting_hands: BTreeMap<String, StartingHand>,
}
fn starting_key(cards: &[Card]) -> String {
    let [a, b] = cards else {
        return "未知".into();
    };
    let (a, b) = if a.rank as u8 >= b.rank as u8 {
        (a, b)
    } else {
        (b, a)
    };
    let rank = |c: &Card| {
        let mut s = poker_protocol::card_text(c);
        s.pop();
        s
    };
    let suffix = if a.rank == b.rank {
        ""
    } else if a.suit == b.suit {
        "s"
    } else {
        "o"
    };
    format!("{}{}{suffix}", rank(a), rank(b))
}
impl Statistics {
    pub fn started(&mut self, mode: GameMode) {
        self.games += 1;
        if mode == GameMode::Quick {
            self.quick_games += 1
        } else {
            self.tournaments += 1
        }
    }
    pub fn record(&mut self, r: &HandRecord) {
        use ActionType::*;
        let delta = r.result.net.get("hero").copied().unwrap_or_default();
        let won = delta > 0;
        let winner = r.result.winner_ids.iter().any(|id| id == "hero");
        let mut vpip = false;
        let mut pfr = false;
        let mut raised = false;
        let mut all_in = false;
        for a in r.actions.iter().filter(|a| a.player_id == "hero") {
            if a.street == Phase::Preflop {
                vpip |= matches!(a.kind, Call | Raise | Bet | AllIn);
                pfr |= a.kind == Raise;
            }
            match a.kind {
                Fold => self.folds += 1,
                Call => self.calls += 1,
                Raise | Bet => {
                    self.raises += 1;
                    raised = true
                }
                AllIn => {
                    self.all_ins += 1;
                    all_in = true
                }
                Check => {}
            }
        }
        let mut previous = r.big_blind;
        for step in &r.replay {
            pfr |= step.action.as_ref().is_some_and(|a| {
                a.player_id == "hero"
                    && a.street == Phase::Preflop
                    && a.kind == AllIn
                    && step.current_bet > previous
            });
            previous = step.current_bet;
        }
        self.hands += 1;
        self.hands_won += won as u64;
        self.vpip_hands += vpip as u64;
        self.pfr_hands += pfr as u64;
        if r.result.reason == Reason::Showdown && r.revealed_hole_cards.contains_key("hero") {
            self.showdowns += 1;
            self.showdown_wins += winner as u64
        }
        self.net_chips += delta;
        self.biggest_win = self.biggest_win.max(delta);
        self.biggest_loss = self.biggest_loss.min(delta);
        self.all_in_wins += (all_in && won) as u64;
        self.successful_bluffs +=
            (winner && raised && r.result.reason == Reason::Uncontested) as u64;
        if won {
            self.current_win_streak += 1;
            self.current_loss_streak = 0
        } else {
            self.current_loss_streak += 1;
            self.current_win_streak = 0
        }
        self.longest_win_streak = self.longest_win_streak.max(self.current_win_streak);
        self.longest_loss_streak = self.longest_loss_streak.max(self.current_loss_streak);
        let key = starting_key(&r.hero_cards);
        let row = self
            .starting_hands
            .entry(key.clone())
            .or_insert_with(|| StartingHand {
                key,
                ..Default::default()
            });
        row.hands += 1;
        row.wins += won as u64;
        row.net_chips += delta;
    }
}
