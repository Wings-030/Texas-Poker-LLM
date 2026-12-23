use poker_core::{Card, Rank, Suit};
pub const BACK: &str = "/cards/Back-Club.svg";
pub fn path(card: Card) -> String {
    let suit = match card.suit {
        Suit::Spades => 'S',
        Suit::Hearts => 'H',
        Suit::Diamonds => 'D',
        Suit::Clubs => 'C',
    };
    let rank = if card.rank == Rank::Ace {
        1
    } else {
        card.rank as u8
    };
    format!("/cards/{suit}-{rank}.png")
}

#[test]
fn unique_artwork() {
    let paths: std::collections::BTreeSet<_> =
        poker_core::standard().into_iter().map(path).collect();
    assert_eq!(paths.len(), 52);
    for p in ["/cards/H-1.png", "/cards/D-10.png", "/cards/S-13.png"] {
        assert!(paths.contains(p))
    }
    for p in paths.iter().map(String::as_str).chain([BACK]) {
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../public{p}"))
                .is_file(),
            "{p}"
        );
    }
}
