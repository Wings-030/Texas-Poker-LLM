use super::*;
impl GameState {
    pub fn verify(&self) -> Result<()> {
        let total = sum(self.players.iter().map(|p| p.starting_chips))?;
        let stacks = sum(self.players.iter().map(|p| p.chips))?;
        if sum(self.players.iter().map(|p| p.total_bet))? != self.pot {
            return Err(Error::Conservation);
        }
        if let Some(result) = &self.result {
            if stacks != total
                || sum(result.awards.iter().map(|a| a.amount))? != self.pot
                || result.net.values().try_fold(0i64, |s, n| s.checked_add(*n)) != Some(0)
            {
                return Err(Error::Conservation);
            }
            for award in &result.awards {
                if sum(award.shares.values().copied())? != award.amount {
                    return Err(Error::Conservation);
                }
            }
        } else {
            if add(stacks, self.pot)? != total {
                return Err(Error::Conservation);
            }
            for p in &self.players {
                if add(p.chips, p.total_bet)? != p.starting_chips || p.street_bet > p.total_bet {
                    return Err(Error::Conservation);
                }
            }
        }
        // Deck is immutable after validation. Compare actual deal order, including both rounds.
        let mut dealt = vec![];
        for round in 0..2 {
            for p in self
                .players
                .iter()
                .cycle()
                .skip(self.dealer + 1)
                .take(self.players.len())
                .filter(|p| p.starting_chips > 0)
            {
                if p.hole_cards.len() != 2 {
                    return Err(Error::Cards);
                }
                dealt.push(p.hole_cards[round])
            }
        }
        dealt.extend(&self.board);
        if dealt != self.deck.cards[..self.deck.cursor] {
            return Err(Error::Cards);
        }
        Ok(())
    }
}
