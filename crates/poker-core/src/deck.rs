use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Suit {
    Spades,
    Hearts,
    Diamonds,
    Clubs,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rank {
    #[serde(rename = "2")]
    Two = 2,
    #[serde(rename = "3")]
    Three = 3,
    #[serde(rename = "4")]
    Four = 4,
    #[serde(rename = "5")]
    Five = 5,
    #[serde(rename = "6")]
    Six = 6,
    #[serde(rename = "7")]
    Seven = 7,
    #[serde(rename = "8")]
    Eight = 8,
    #[serde(rename = "9")]
    Nine = 9,
    #[serde(rename = "10")]
    Ten = 10,
    #[serde(rename = "J")]
    Jack = 11,
    #[serde(rename = "Q")]
    Queen = 12,
    #[serde(rename = "K")]
    King = 13,
    #[serde(rename = "A")]
    Ace = 14,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub suit: Suit,
    pub rank: Rank,
}
pub fn standard() -> Vec<Card> {
    use Rank::*;
    use Suit::*;
    [Spades, Hearts, Diamonds, Clubs]
        .into_iter()
        .flat_map(|suit| {
            [
                Two, Three, Four, Five, Six, Seven, Eight, Nine, Ten, Jack, Queen, King, Ace,
            ]
            .map(|rank| Card { suit, rank })
        })
        .collect()
}
pub fn shuffle(mut pick: impl FnMut(usize) -> usize) -> Result<Vec<Card>> {
    let mut cards = standard();
    for i in (1..52).rev() {
        let j = pick(i + 1);
        if j > i {
            return Err(Error::Cards);
        }
        cards.swap(i, j)
    }
    Ok(cards)
}
pub(crate) fn unique(cards: &[Card]) -> Result<()> {
    let mut mask = 0u64;
    for c in cards {
        let bit = 1u64 << (13 * c.suit as u8 + c.rank as u8 - 2);
        if mask & bit != 0 {
            return Err(Error::Cards);
        }
        mask |= bit
    }
    Ok(())
}
#[derive(Clone)]
pub struct Deck {
    pub(crate) cards: Vec<Card>,
    pub(crate) cursor: usize,
}
impl Deck {
    pub fn new(cards: Vec<Card>) -> Result<Self> {
        if cards.len() != 52 {
            return Err(Error::Cards);
        }
        unique(&cards)?;
        Ok(Self { cards, cursor: 0 })
    }
    pub fn draw(&mut self, n: usize) -> Result<&[Card]> {
        let start = self.cursor;
        let end = start.checked_add(n).ok_or(Error::Cards)?;
        let cards = self.cards.get(start..end).ok_or(Error::Cards)?;
        self.cursor = end;
        Ok(cards)
    }
}
