use super::*;
pub fn blinds(level: u32) -> Result<(Chips, Chips)> {
    let small = match level {
        0..=8 => [50, 75, 100, 150, 200, 300, 400, 600, 1000][level as usize],
        _ => 1000u64
            .checked_mul(
                2u64.checked_pow((level - 8).div_ceil(2))
                    .ok_or(Error::Amount)?,
            )
            .ok_or(Error::Amount)?,
    };
    Ok((small, add(small, small)?))
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TournamentState {
    pub blind_level: u32,
    pub hands_at_level: u32,
    pub hands_until_next_level: u32,
    pub eliminated_player_ids: Vec<String>,
    pub final_standings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub champion_id: Option<String>,
}
impl TournamentState {
    pub(super) fn finish(&mut self, players: &mut [Player], interval: u32) -> Result<()> {
        let alive = players.iter().filter(|p| p.chips > 0).count();
        let mut out: Vec<_> = players
            .iter_mut()
            .filter(|p| p.chips == 0 && p.starting_chips > 0)
            .collect();
        out.sort_by_key(|p| (p.starting_chips, p.seat));
        let mut place = alive + out.len();
        let mut last = None;
        for (i, p) in out.iter_mut().rev().enumerate() {
            if last != Some(p.starting_chips) {
                place = alive + i + 1;
                last = Some(p.starting_chips)
            }
            p.finish_place = Some(place);
        }
        for p in out {
            self.eliminated_player_ids.push(p.id.clone());
            self.final_standings.insert(0, p.id.clone())
        }
        if alive == 1 {
            let p = players
                .iter_mut()
                .find(|p| p.chips > 0)
                .ok_or(Error::Conservation)?;
            p.finish_place = Some(1);
            self.champion_id = Some(p.id.clone());
            self.final_standings.insert(0, p.id.clone());
        }
        self.hands_at_level = self.hands_at_level.checked_add(1).ok_or(Error::Amount)?;
        if self.hands_at_level >= interval {
            self.hands_at_level = 0;
            self.blind_level = self.blind_level.checked_add(1).ok_or(Error::Amount)?
        }
        self.hands_until_next_level = interval
            .checked_sub(self.hands_at_level)
            .ok_or(Error::Config)?;
        Ok(())
    }
}
