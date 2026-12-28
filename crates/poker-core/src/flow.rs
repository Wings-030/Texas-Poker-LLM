use super::*;
impl GameState {
    /// Seats are in clockwise order, starting with the human. Supply the previous button.
    pub fn start(
        id: String,
        config: GameConfig,
        seats: Vec<(String, String, Chips)>,
        previous: usize,
        cards: Vec<Card>,
    ) -> Result<Self> {
        if !(2..=9).contains(&seats.len())
            || previous >= seats.len()
            || id.is_empty()
            || seats[0].0 != "hero"
            || seats[0].2 == 0
            || seats.iter().filter(|s| s.2 > 0).count() < 2
            || config.small_blind == 0
            || config.big_blind <= config.small_blind
            || config.hands_per_level == 0
        {
            return Err(Error::Config);
        }
        safe(config.big_blind)?;
        sum(seats.iter().map(|s| s.2))?;
        let mut players = Vec::new();
        for (seat, (id, name, chips)) in seats.into_iter().enumerate() {
            if id.is_empty() || players.iter().any(|p: &Player| p.id == id) {
                return Err(Error::Config);
            }
            players.push(Player {
                id,
                name,
                seat,
                chips,
                starting_chips: chips,
                street_bet: 0,
                total_bet: 0,
                status: Status::Active,
                acted: false,
                hole_cards: vec![],
                finish_place: None,
            })
        }
        let tournament = (config.mode == GameMode::Tournament).then_some(TournamentState {
            hands_until_next_level: config.hands_per_level,
            ..Default::default()
        });
        let mut s = Self {
            id,
            config,
            players,
            deck: Deck::new(cards)?,
            board: vec![],
            dealer: previous,
            small: 0,
            big: 0,
            seat: 0,
            phase: Phase::Preflop,
            hand: 0,
            current_bet: 0,
            min_raise: 0,
            pot: 0,
            actions: vec![],
            replay: vec![],
            events: vec![],
            result: None,
            tournament,
        };
        s.deal()?;
        Ok(s)
    }
    /// Empty stacks are only terminal after all side pots have been awarded.
    pub fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
            || (self.result.is_some()
                && (self.players[0].chips == 0
                    || self.players.iter().filter(|p| p.chips > 0).count() < 2))
    }
    pub fn next_hand(&self, cards: Vec<Card>) -> Result<Self> {
        if self.phase != Phase::Showdown {
            return Err(Error::Phase);
        }
        let mut s = self.clone();
        if s.is_finished() {
            s.phase = Phase::Finished;
            return Ok(s);
        }
        s.deck = Deck::new(cards)?;
        s.deal()?;
        Ok(s)
    }
    fn next(&self, from: usize) -> usize {
        let n = self.players.len();
        (1..=n)
            .map(|i| (i + from) % n)
            .find(|&i| self.players[i].active())
            .unwrap_or(from)
    }
    fn deal(&mut self) -> Result<()> {
        if let Some(t) = &self.tournament {
            (self.config.small_blind, self.config.big_blind) = blinds(t.blind_level)?;
        }
        self.hand = add(self.hand, 1)?;
        self.board.clear();
        self.actions.clear();
        self.replay.clear();
        self.events = vec![HandEvent::Deal];
        self.result = None;
        self.phase = Phase::Preflop;
        self.current_bet = self.config.big_blind;
        self.min_raise = self.current_bet;
        self.pot = 0;
        for p in &mut self.players {
            p.starting_chips = p.chips;
            p.street_bet = 0;
            p.total_bet = 0;
            p.acted = false;
            p.hole_cards.clear();
            p.status = if p.chips > 0 {
                Status::Active
            } else {
                Status::Eliminated
            };
        }
        self.dealer = self.next(self.dealer);
        let n = self.players.len();
        for _ in 0..2 {
            for offset in 1..=n {
                let p = &mut self.players[(self.dealer + offset) % n];
                if p.active() {
                    p.hole_cards.push(self.deck.draw(1)?[0])
                }
            }
        }
        self.small = if self.players.iter().filter(|p| p.active()).count() == 2 {
            self.dealer
        } else {
            self.next(self.dealer)
        };
        self.big = self.next(self.small);
        for (i, b) in [
            (self.small, self.config.small_blind),
            (self.big, self.config.big_blind),
        ] {
            let p = &mut self.players[i];
            let paid = b.min(p.chips);
            p.pay(paid)?;
            self.pot = add(self.pot, paid)?;
        }
        self.seat = self.next(self.big);
        self.snapshot(
            format!(
                "发放底牌，盲注 {}/{}",
                self.config.small_blind, self.config.big_blind
            ),
            None,
        );
        self.progress()
    }
    pub fn act(&self, id: &str, m: Move, time: u64) -> Result<Self> {
        let mut s = self.clone();
        s.events.clear();
        s.commit(id, m, time)?;
        if s.contenders() > 1 && !s.complete() {
            s.seat = s.next(s.seat)
        }
        s.progress()?;
        Ok(s)
    }
    fn contenders(&self) -> usize {
        self.players.iter().filter(|p| p.live()).count()
    }
    fn complete(&self) -> bool {
        self.players
            .iter()
            .filter(|p| p.active())
            .all(|p| p.acted && p.street_bet == self.current_bet)
    }
    fn close_bets(&mut self) -> Result<()> {
        let mut seats: Vec<_> = (0..self.players.len()).collect();
        seats.sort_by_key(|&i| std::cmp::Reverse(self.players[i].street_bet));
        let second = self.players[seats[1]].street_bet;
        let p = &mut self.players[seats[0]];
        if p.street_bet > second && p.live() {
            let n = sub(p.street_bet, second)?;
            p.street_bet = second;
            p.total_bet = sub(p.total_bet, n)?;
            p.chips = add(p.chips, n)?;
            p.status = Status::Active;
            self.pot = sub(self.pot, n)?;
            self.events.push(HandEvent::Refund {
                player_id: p.id.clone(),
                amount: n,
            });
        }
        let bets: Vec<_> = self
            .players
            .iter()
            .filter(|p| p.street_bet > 0)
            .map(|p| p.id.clone())
            .collect();
        if !bets.is_empty() {
            self.events.push(HandEvent::Collect(bets));
        }
        self.verify()
    }
    fn progress(&mut self) -> Result<()> {
        loop {
            self.verify()?;
            if self.contenders() == 1 {
                self.close_bets()?;
                return self.settle(Reason::Uncontested);
            }
            if !self.complete() {
                // Once no raise can be called, match actual contributions only.
                if self.players.iter().filter(|p| p.active()).count() > 1 {
                    return Ok(());
                }
                self.current_bet = self
                    .players
                    .iter()
                    .filter(|p| p.live())
                    .map(|p| p.street_bet)
                    .max()
                    .ok_or(Error::Conservation)?;
                if self.players[self.seat].street_bet < self.current_bet {
                    return Ok(());
                }
            }
            self.close_bets()?;
            for p in &mut self.players {
                p.street_bet = 0;
                p.acted = false
            }
            self.current_bet = 0;
            self.min_raise = self.config.big_blind;
            let (phase, count, text) = match self.phase {
                Phase::Preflop => (Phase::Flop, 3, "翻牌圈发牌"),
                Phase::Flop => (Phase::Turn, 1, "转牌圈发牌"),
                Phase::Turn => (Phase::River, 1, "河牌圈发牌"),
                Phase::River => return self.settle(Reason::Showdown),
                _ => return Err(Error::Phase),
            };
            self.phase = phase;
            let cards = self.deck.draw(count)?;
            self.board.extend_from_slice(cards);
            self.events.push(HandEvent::Board(cards.to_vec()));
            self.seat = self.next(self.dealer);
            self.snapshot(text.into(), None)
        }
    }
    fn settle(&mut self, reason: Reason) -> Result<()> {
        let mut evaluations = ById::new();
        let awards = if reason == Reason::Uncontested {
            let id = self
                .players
                .iter()
                .find(|p| p.live())
                .ok_or(Error::Conservation)?
                .id
                .clone();
            vec![Award {
                pot_index: 0,
                amount: self.pot,
                winner_ids: vec![id.clone()],
                shares: ById::from([(id, self.pot)]),
            }]
        } else {
            for p in self.players.iter().filter(|p| p.live()) {
                let mut cards = p.hole_cards.clone();
                cards.extend(&self.board);
                evaluations.insert(p.id.clone(), evaluate(&cards)?);
            }
            award_pots(&self.players, self.dealer, &evaluations)?
        };
        let mut winner_ids = vec![];
        let mut names = vec![];
        for a in &awards {
            for id in &a.winner_ids {
                let p = self
                    .players
                    .iter_mut()
                    .find(|p| p.id == *id)
                    .ok_or(Error::Conservation)?;
                p.chips = add(p.chips, a.shares[id])?;
                if !winner_ids.contains(id) {
                    winner_ids.push(id.clone());
                    names.push(p.name.clone())
                }
            }
        }
        let text = match reason {
            Reason::Uncontested => format!("{} 无需摊牌赢得 {}", names.join("、"), self.pot),
            Reason::Showdown => format!("摊牌：{} 赢得底池", names.join("、")),
        };
        let net = self
            .players
            .iter()
            .map(|p| {
                let delta = (p.chips as i64)
                    .checked_sub(p.starting_chips as i64)
                    .ok_or(Error::Amount)?;
                Ok((p.id.clone(), delta))
            })
            .collect::<Result<_>>()?;
        self.events.push(HandEvent::Award(awards.clone()));
        self.result = Some(HandResult {
            winner_ids,
            awards,
            evaluations,
            net,
            reason,
        });
        self.phase = Phase::Showdown;
        self.snapshot(text, None);
        if let Some(t) = &mut self.tournament {
            t.finish(&mut self.players, self.config.hands_per_level)?
        }
        self.verify()
    }
}
