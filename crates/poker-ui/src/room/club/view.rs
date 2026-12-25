use super::*;

#[derive(Clone, PartialEq)]
pub(super) struct SeatView {
    pub id: String,
    pub name: String,
    pub code: String,
    pub stack: Chips,
    pub bet: Chips,
    pub positions: String,
    pub active: bool,
    pub status: Status,
    pub cards: Vec<Option<Card>>,
    pub action: String,
    pub won: bool,
}

pub(super) fn seats(g: &GameState, en: bool, settled: bool) -> Vec<SeatView> {
    let (dealer, sb, bb) = g.positions();
    let registry = characters().expect("embedded registry");
    let result = g.result().filter(|_| settled);
    g.players()
        .iter()
        .map(|p| {
            let hero = p.seat == 0;
            let active = g.result().is_none() && p.seat == g.current_seat();
            let reveal = hero || (p.live() && result.is_some_and(|r| r.reason == Reason::Showdown));
            let cards = if hero || p.live() {
                p.hole_cards.iter().map(|c| reveal.then_some(*c)).collect()
            } else {
                vec![]
            };
            let positions = [(dealer, "D"), (sb, "SB"), (bb, "BB")]
                .into_iter()
                .filter_map(|(s, label)| (s == p.seat).then_some(label))
                .collect::<Vec<_>>()
                .join(" ");
            let action = if let Some(rank) = p
                .finish_place
                .filter(|_| settled || p.status == Status::Eliminated)
            {
                format!("#{rank}")
            } else {
                match p.status {
                    Status::Eliminated => tr(en, "已淘汰").into(),
                    Status::Folded => tr(en, "已弃牌").into(),
                    Status::AllIn => tr(en, "全下").into(),
                    _ if active => if en { "To act" } else { "行动中" }.into(),
                    _ => g
                        .actions()
                        .iter()
                        .rev()
                        .find(|a| a.street == g.phase() && a.player_id == p.id)
                        .map(|a| {
                            tr(
                                en,
                                match a.kind {
                                    ActionType::Call => "跟注",
                                    ActionType::Bet => "下注",
                                    ActionType::Raise => "加注",
                                    ActionType::Check => "过牌",
                                    ActionType::Fold => "弃牌",
                                    ActionType::AllIn => "全下",
                                },
                            )
                            .into()
                        })
                        .unwrap_or_default(),
                }
            };
            let stack = if g.result().is_some() && !settled {
                p.starting_chips - p.total_bet
            } else {
                p.chips
            };
            SeatView {
                id: p.id.clone(),
                name: if hero { tr(en, "你") } else { tr(en, &p.name) }.into(),
                code: registry
                    .iter()
                    .find(|c| c.id == p.id)
                    .map(|c| c.code.clone())
                    .unwrap_or_default(),
                stack,
                bet: if g.result().is_some() {
                    0
                } else {
                    p.street_bet
                },
                positions,
                active,
                status: p.status,
                cards,
                action,
                won: result.is_some_and(|r| r.winner_ids.contains(&p.id)),
            }
        })
        .collect()
}

pub(super) fn amount(n: Chips) -> String {
    let digits = n.to_string();
    let mut result = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            result.push(',')
        }
        result.push(c);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projected_cards_stay_hidden_until_showdown() {
        for size in 2..=9 {
            let config = GameConfig {
                mode: GameMode::Quick,
                speed: GameSpeed::Instant,
                small_blind: 25,
                big_blind: 50,
                hands_per_level: 5,
            };
            let players = std::iter::once(("hero".into(), "USER".into(), 5000))
                .chain(
                    characters()
                        .unwrap()
                        .into_iter()
                        .take(size - 1)
                        .map(|c| (c.id, c.name, 5000)),
                )
                .collect();
            let mut g =
                GameState::start("view".into(), config, players, size - 1, standard()).unwrap();
            let v = seats(&g, false, false);
            assert_eq!(v.len(), size);
            assert!(v[0].cards.iter().all(Option::is_some));
            assert!(v[1..].iter().all(|s| s.cards == [None, None]));
            let mut fold = g.clone();
            while fold.result().is_none() {
                fold = fold
                    .act(&fold.players()[fold.current_seat()].id, Move::Fold, 1)
                    .unwrap();
            }
            assert!(seats(&fold, false, true)[1..]
                .iter()
                .all(|s| s.cards.iter().all(Option::is_none)));
            while g.result().is_none() {
                g = g
                    .act(&g.players()[g.current_seat()].id, Move::AllIn, 1)
                    .unwrap();
            }
            assert!(seats(&g, true, false)[1..]
                .iter()
                .all(|s| !s.won && s.cards == [None, None]));
            assert!(seats(&g, true, true)[1..]
                .iter()
                .all(|s| s.cards.iter().all(Option::is_some)));
        }
        assert_eq!(amount(MAX), "9,007,199,254,740,991");
    }
}
