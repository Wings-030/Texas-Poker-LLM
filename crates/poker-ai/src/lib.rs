//! Local decisions use only the acting seat's cards and public information.
use poker_core::*;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}
impl Difficulty {
    fn profile(self) -> (usize, f64, f64, f64) {
        // Trials, bluff probability, looseness and noise range.
        match self {
            Self::Easy => (30, 0.03, 0.2, 0.2),
            Self::Normal => (65, 0.08, 0.08, 0.1),
            Self::Hard => (110, 0.12, 0.02, 0.06),
        }
    }
}

fn unit(random: &mut impl FnMut() -> f64) -> Result<f64> {
    let value = random();
    (0.0..1.0)
        .contains(&value)
        .then_some(value)
        .ok_or(Error::Config)
}

/// Supply one independent uniform draw in [0,1) for each Fisher-Yates swap.
pub fn equity(
    hole: &[Card],
    board: &[Card],
    rivals: usize,
    trials: usize,
    mut random: impl FnMut() -> f64,
) -> Result<f64> {
    if hole.len() != 2 || board.len() > 5 || !(1..=8).contains(&rivals) || trials == 0 {
        return Err(Error::Config);
    }
    let unseen: Vec<_> = standard()
        .into_iter()
        .filter(|c| !hole.contains(c) && !board.contains(c))
        .collect();
    if unseen.len() + board.len() != 50 {
        return Err(Error::Cards);
    }
    let mut sample = unseen.clone();
    let mut cards = [hole[0]; 7];
    cards[2..2 + board.len()].copy_from_slice(board);
    let missing = 5 - board.len();
    let mut score = 0.;
    'trial: for _ in 0..trials {
        sample.copy_from_slice(&unseen);
        for i in (1..sample.len()).rev() {
            sample.swap(i, (unit(&mut random)? * (i + 1) as f64) as usize);
        }
        cards[..2].copy_from_slice(hole);
        cards[7 - missing..].copy_from_slice(&sample[..missing]);
        let hero = evaluate(&cards)?;
        let mut tied = 1;
        for pair in sample[missing..].as_chunks::<2>().0.iter().take(rivals) {
            cards[..2].copy_from_slice(pair);
            match hero.strength().cmp(&evaluate(&cards)?.strength()) {
                Ordering::Less => continue 'trial,
                Ordering::Equal => tied += 1,
                Ordering::Greater => {}
            }
        }
        score += 1. / tied as f64;
    }
    Ok(score / trials as f64)
}

#[derive(Debug)]
pub struct Draws {
    pub flush: bool,
    pub straight: bool,
    pub outs: u8,
}
pub fn draws(cards: &[Card]) -> Draws {
    let mut suits = [0usize; 4];
    let mut ranks = [false; 15];
    for card in cards {
        suits[card.suit as usize] += 1;
        ranks[card.rank as usize] = true;
    }
    ranks[1] = ranks[14];
    let flush = suits.contains(&4);
    let straight = ranks[1..].windows(4).any(|w| w.iter().all(|x| *x));
    let outs = match (flush, straight) {
        (true, true) => 15,
        (true, false) => 9,
        (false, true) => 8,
        _ => 0,
    };
    Draws {
        flush,
        straight,
        outs,
    }
}

#[derive(Debug)]
pub struct Hint {
    pub equity: f64,
    pub pot_odds: f64,
    pub draws: Draws,
    pub hand: Option<Evaluation>,
    pub recommendation: ActionType,
}

fn analyze(
    game: &GameState,
    trials: usize,
    random: impl FnMut() -> f64,
) -> Result<(LegalActions, f64, f64)> {
    let legal = game.legal()?;
    if !legal.can_fold {
        return Err(Error::Turn);
    }
    let player = &game.players()[game.current_seat()];
    let rivals = game
        .players()
        .iter()
        .filter(|p| p.seat != player.seat && p.live())
        .count();
    let win = equity(&player.hole_cards, game.community(), rivals, trials, random)?;
    let odds = legal.to_call as f64 / (game.pot() + legal.to_call).max(1) as f64;
    Ok((legal, win, odds))
}

pub fn beginner(game: &GameState, random: impl FnMut() -> f64) -> Result<Hint> {
    if game.current_seat() != 0 {
        return Err(Error::Turn);
    }
    let (l, win, odds) = analyze(game, 70, random)?;
    let cards = [game.players()[0].hole_cards.as_slice(), game.community()].concat();
    let recommendation = if l.to_call > 0 && win + 0.04 < odds {
        ActionType::Fold
    } else if win > 0.68 && l.can_bet {
        ActionType::Bet
    } else if win > 0.68 && l.can_raise {
        ActionType::Raise
    } else if l.can_call {
        ActionType::Call
    } else if l.to_call > 0 {
        ActionType::AllIn
    } else {
        ActionType::Check
    };
    Ok(Hint {
        equity: win,
        pot_odds: odds,
        draws: draws(&cards),
        hand: (cards.len() >= 5).then(|| evaluate(&cards)).transpose()?,
        recommendation,
    })
}

pub fn decide(
    game: &GameState,
    difficulty: Difficulty,
    mut random: impl FnMut() -> f64,
) -> Result<Move> {
    let (trials, rate, loose, noise) = difficulty.profile();
    let (l, win, odds) = analyze(game, trials, &mut random)?;
    let adjusted = win + (unit(&mut random)? - 0.5) * noise;
    let bluff = unit(&mut random)? < rate;
    let player = &game.players()[game.current_seat()];
    let pot = game.pot() as f64;
    if l.can_check && adjusted < 0.48 && !bluff {
        return Ok(Move::Check);
    }
    if l.to_call > 0 && adjusted + loose < odds && !bluff {
        return Ok(Move::Fold);
    }
    if adjusted > 0.78 && l.can_all_in && player.chips as f64 <= pot * 1.2 {
        return Ok(Move::AllIn);
    }
    if (adjusted > 0.62 || (bluff && adjusted > 0.25)) && (l.can_bet || l.can_raise) {
        let fraction = if adjusted > 0.78 { 0.75 } else { 0.5 };
        let amount = game.config().big_blind.max((pot * fraction).round() as u64);
        let target = (player.street_bet + amount)
            .clamp(l.min_raise_to.ok_or(Error::Amount)?, l.max_raise_to);
        return Ok(if l.can_bet {
            Move::BetTo(target)
        } else {
            Move::RaiseTo(target)
        });
    }
    Ok(if l.can_call {
        Move::Call
    } else if l.can_check {
        Move::Check
    } else if l.can_all_in && adjusted + loose >= odds {
        Move::AllIn
    } else {
        Move::Fold
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stream() -> impl FnMut() -> f64 {
        let mut seed = 123u32;
        move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as f64 / 4294967296.
        }
    }
    fn heads_up(deck: Vec<Card>) -> GameState {
        GameState::start(
            "g".into(),
            GameConfig {
                mode: GameMode::Quick,
                speed: GameSpeed::Instant,
                small_blind: 50,
                big_blind: 100,
                hands_per_level: 5,
            },
            vec![
                ("hero".into(), "H".into(), 1000),
                ("bot".into(), "B".into(), 1000),
            ],
            0,
            deck,
        )
        .unwrap()
    }
    #[test]
    fn legacy_heads_up() {
        let state = heads_up(standard());
        // Node 24, odds.ts and ai.ts, 3S 5S on the button, same stream reset per call.
        for (level, expected) in [
            (Difficulty::Easy, 9.5 / 30.),
            (Difficulty::Normal, 22.5 / 65.),
            (Difficulty::Hard, 40. / 110.),
        ] {
            assert_eq!(
                equity(
                    &state.players()[1].hole_cards,
                    &[],
                    1,
                    level.profile().0,
                    stream()
                )
                .unwrap(),
                expected
            );
            assert!(matches!(decide(&state, level, stream()), Ok(Move::Call)));
        }
        assert!(beginner(&state, stream()).is_err());
        let next = state.act("bot", Move::Call, 1).unwrap();
        assert_eq!(beginner(&next, stream()).unwrap().pot_odds, 0.);
    }
    #[test]
    fn legacy_raise_target() {
        let mut deck = standard();
        deck.swap(1, 12);
        deck.swap(3, 25);
        let state = heads_up(deck);
        assert_eq!(
            equity(&state.players()[1].hole_cards, &[], 1, 110, stream()),
            Ok(96. / 110.)
        );
        assert!(matches!(
            decide(&state, Difficulty::Hard, stream()),
            Ok(Move::RaiseTo(200))
        ));
    }
    #[test]
    fn shared_royal_and_draws() {
        let deck = standard();
        assert_eq!(equity(&deck[..2], &deck[8..13], 3, 10, stream()), Ok(0.25));
        assert_eq!(draws(&deck[..4]).outs, 15);
        assert_eq!(
            equity(&deck[..2], &deck[..3], 1, 10, stream()),
            Err(Error::Cards)
        );
        assert_eq!(equity(&deck[..2], &[], 1, 10, || 1.), Err(Error::Config));
    }
}
