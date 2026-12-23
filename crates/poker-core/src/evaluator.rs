use super::*;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Evaluation {
    pub category: u8,
    pub name: String,
    pub kickers: Vec<u8>,
    pub cards: [Card; 5],
}
impl Evaluation {
    pub fn strength(&self) -> (u8, &[u8]) {
        (self.category, &self.kickers)
    }
}
fn five(cards: [Card; 5]) -> Evaluation {
    let mut counts = [0u8; 15];
    for card in cards {
        counts[card.rank as usize] += 1
    }
    let mut groups: Vec<_> = (2..=14u8)
        .filter_map(|r| {
            let count = counts[r as usize];
            (count > 0).then_some((count, r))
        })
        .collect();
    groups.sort_unstable_by(|a, b| b.cmp(a));
    let mut kickers: Vec<_> = groups.iter().map(|g| g.1).collect();
    let flush = cards.iter().all(|c| c.suit == cards[0].suit);
    let straight =
        kickers.len() == 5 && (kickers[0] - kickers[4] == 4 || kickers == [14, 5, 4, 3, 2]);
    let category = if straight {
        let high = if kickers[0] - kickers[4] == 4 {
            kickers[0]
        } else {
            5
        };
        kickers = vec![high];
        if !flush {
            4
        } else if high == 14 {
            9
        } else {
            8
        }
    } else if flush {
        5
    } else {
        match (groups[0].0, groups[1].0) {
            (4, _) => 7,
            (3, 2) => 6,
            (3, _) => 3,
            (2, 2) => 2,
            (2, _) => 1,
            _ => 0,
        }
    };
    let name = [
        "高牌",
        "一对",
        "两对",
        "三条",
        "顺子",
        "同花",
        "葫芦",
        "四条",
        "同花顺",
        "皇家同花顺",
    ][category as usize];
    Evaluation {
        cards,
        category,
        name: name.to_owned(),
        kickers,
    }
}
pub fn evaluate(cards: &[Card]) -> Result<Evaluation> {
    let n = cards.len();
    if !(5..=7).contains(&n) {
        return Err(Error::Cards);
    }
    unique(cards)?;
    // Lexicographic order retains the first five-card selection on ties.
    let mut best: Option<Evaluation> = None;
    for a in 0..n - 4 {
        for b in a + 1..n - 3 {
            for c in b + 1..n - 2 {
                for d in c + 1..n - 1 {
                    for e in d + 1..n {
                        let hand = five([cards[a], cards[b], cards[c], cards[d], cards[e]]);
                        if best.as_ref().is_none_or(|v| hand.strength() > v.strength()) {
                            best = Some(hand)
                        }
                    }
                }
            }
        }
    }
    best.ok_or(Error::Cards)
}
