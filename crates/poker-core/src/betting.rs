use super::*;
#[derive(Clone, Copy, Debug)]
pub enum Move {
    Fold,
    Check,
    Call,
    BetTo(Chips),
    RaiseTo(Chips),
    AllIn,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegalActions {
    pub to_call: Chips,
    pub min_raise_to: Option<Chips>,
    pub max_raise_to: Chips,
    pub can_fold: bool,
    pub can_check: bool,
    pub can_call: bool,
    pub can_bet: bool,
    pub can_raise: bool,
    pub can_all_in: bool,
}
impl GameState {
    pub fn legal(&self) -> Result<LegalActions> {
        let p = &self.players[self.seat];
        let active = p.active() && self.result.is_none();
        let to_call = self.current_bet.saturating_sub(p.street_bet);
        let max_raise_to = add(p.street_bet, p.chips)?;
        // A minimum beyond the safe range can never be met by a legal stack.
        let min_raise_to = add(self.current_bet, self.min_raise).ok();
        let increase = active
            && (!p.acted || to_call >= self.min_raise)
            && self.players.iter().any(|q| q.seat != p.seat && q.active());
        let full = increase && min_raise_to.is_some_and(|n| n <= max_raise_to);
        Ok(LegalActions {
            to_call,
            max_raise_to,
            min_raise_to,
            can_fold: active,
            can_check: active && to_call == 0,
            can_call: active && to_call > 0 && p.chips > to_call,
            can_bet: full && self.current_bet == 0,
            can_raise: full && self.current_bet > 0,
            can_all_in: active && (max_raise_to <= self.current_bet || increase),
        })
    }
    pub(super) fn commit(&mut self, id: &str, m: Move, time: u64) -> Result<()> {
        safe(time)?;
        let p = &self.players[self.seat];
        if p.id != id {
            return Err(Error::Turn);
        }
        let l = self.legal()?;
        let valid = |n| {
            l.min_raise_to
                .is_some_and(|min| n >= min && n <= l.max_raise_to)
        };
        use ActionType::*;
        let (kind, paid, label) = match m {
            Move::Fold if l.can_fold => (Fold, 0, "弃牌"),
            Move::Check if l.can_check => (Check, 0, "过牌"),
            Move::Call if l.can_call => (Call, l.to_call, "跟注"),
            Move::BetTo(n) if l.can_bet && valid(n) => (Bet, sub(n, p.street_bet)?, "下注"),
            Move::RaiseTo(n) if l.can_raise && valid(n) => (Raise, sub(n, p.street_bet)?, "加注"),
            Move::AllIn if l.can_all_in => (AllIn, p.chips, "全下"),
            _ => return Err(Error::Action),
        };
        let total = add(p.street_bet, paid)?;
        if total > self.current_bet {
            let size = sub(total, self.current_bet)?;
            self.current_bet = total;
            if size >= self.min_raise {
                self.min_raise = size;
                for q in &mut self.players {
                    if q.active() {
                        q.acted = false
                    }
                }
            }
        }
        let p = &mut self.players[self.seat];
        if kind == Fold {
            p.status = Status::Folded
        }
        p.pay(paid)?;
        p.acted = true;
        self.pot = add(self.pot, paid)?;
        let label = if paid > 0 {
            format!("{label} {paid}")
        } else {
            label.to_owned()
        };
        let text = format!("{} {}", p.name, label);
        let action = PlayerAction {
            player_id: id.into(),
            kind,
            amount: paid,
            street: self.phase,
            pot_after_action: self.pot,
            timestamp: time,
            label,
        };
        self.events.push(HandEvent::Action(action.clone()));
        self.actions.push(action.clone());
        self.snapshot(text, Some(action));
        self.verify()
    }
}
