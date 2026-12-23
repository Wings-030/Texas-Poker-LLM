use super::*;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidePot {
    pub amount: Chips,
    pub cap: Chips,
    pub eligible_player_ids: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Award {
    pub pot_index: usize,
    pub amount: Chips,
    pub winner_ids: Vec<String>,
    pub shares: ById<Chips>,
}
pub fn build_pots(players: &[Player]) -> Result<Vec<SidePot>> {
    let mut levels: Vec<_> = players
        .iter()
        .map(|p| p.total_bet)
        .filter(|b| *b > 0)
        .collect();
    levels.sort_unstable();
    levels.dedup();
    let mut pots = vec![];
    let mut last = 0;
    for cap in levels {
        let involved: Vec<_> = players.iter().filter(|p| p.total_bet >= cap).collect();
        if involved.len() < 2 {
            break;
        }
        let amount = safe(
            sub(cap, last)?
                .checked_mul(involved.len() as u64)
                .ok_or(Error::Amount)?,
        )?;
        let eligible_player_ids = involved
            .iter()
            .filter(|p| p.live())
            .map(|p| p.id.clone())
            .collect();
        pots.push(SidePot {
            amount,
            cap,
            eligible_player_ids,
        });
        last = cap;
    }
    Ok(pots)
}
pub fn award_pots(
    players: &[Player],
    dealer: usize,
    hands: &ById<Evaluation>,
) -> Result<Vec<Award>> {
    if dealer >= players.len() {
        return Err(Error::Config);
    }
    let mut awards = vec![];
    for pot in build_pots(players)? {
        let best = pot
            .eligible_player_ids
            .iter()
            .map(|id| hands.get(id).map(Evaluation::strength).ok_or(Error::Cards))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .max()
            .ok_or(Error::Conservation)?;
        let winner_ids: Vec<_> = players
            .iter()
            .cycle()
            .skip(dealer + 1)
            .take(players.len())
            .filter(|p| pot.eligible_player_ids.contains(&p.id) && hands[&p.id].strength() == best)
            .map(|p| p.id.clone())
            .collect();
        let n = winner_ids.len() as u64;
        let mut shares = ById::new();
        for (i, id) in winner_ids.iter().enumerate() {
            shares.insert(
                id.clone(),
                add(pot.amount / n, u64::from((i as u64) < pot.amount % n))?,
            );
        }
        awards.push(Award {
            pot_index: awards.len(),
            amount: pot.amount,
            winner_ids,
            shares,
        });
    }
    Ok(awards)
}
