/// Card back asset file name in `public/cards/`.
pub const CARD_BACK_FILE: &str = "Back-Club.svg";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablePreset {
    HeadsUp,
    NineMax,
}

impl TablePreset {
    pub const fn seat_count(self) -> usize {
        match self {
            Self::HeadsUp => 2,
            Self::NineMax => 9,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::HeadsUp => "2 人单挑桌",
            Self::NineMax => "9 人满员桌",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoStage {
    Ready,
    Raising,
    CollectingPot,
    AwardingWinner,
    Settled,
}

impl DemoStage {
    pub const fn is_animating(self) -> bool {
        matches!(
            self,
            Self::Raising | Self::CollectingPot | Self::AwardingWinner
        )
    }

    pub const fn phase_label(self) -> &'static str {
        match self {
            Self::Ready | Self::Raising => "转牌",
            Self::CollectingPot | Self::AwardingWinner | Self::Settled => "摊牌",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suit {
    Spades,
    Hearts,
    Diamonds,
    Clubs,
}

impl Suit {
    const fn asset_code(self) -> &'static str {
        match self {
            Self::Spades => "S",
            Self::Hearts => "H",
            Self::Diamonds => "D",
            Self::Clubs => "C",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Spades => "SPADES",
            Self::Hearts => "HEARTS",
            Self::Diamonds => "DIAMONDS",
            Self::Clubs => "CLUBS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrototypeCard {
    pub rank: &'static str,
    pub rank_num: u8,
    pub suit: Suit,
}

impl PrototypeCard {
    pub const fn new(rank: &'static str, rank_num: u8, suit: Suit) -> Self {
        Self {
            rank,
            rank_num,
            suit,
        }
    }

    pub fn asset_file_name(self) -> String {
        format!("{}-{}.png", self.suit.asset_code(), self.rank_num)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatStatus {
    Active,
    Folded,
}

impl SeatStatus {
    pub const fn css_class(self) -> &'static str {
        match self {
            Self::Active => "active-player",
            Self::Folded => "folded",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatSnapshot {
    pub id: String,
    pub seat_index: usize,
    pub name: &'static str,
    pub avatar_code: &'static str,
    pub is_human: bool,
    pub chips: u64,
    pub street_bet: u64,
    pub status: SeatStatus,
    pub last_action: &'static str,
    pub is_dealer: bool,
    pub blind: Option<&'static str>,
    pub hole_cards: [PrototypeCard; 2],
    pub is_winner: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSnapshot {
    pub preset: TablePreset,
    pub stage: DemoStage,
    pub big_blind: u64,
    pub current_bet: u64,
    pub pot_total: u64,
    pub active_player_id: Option<String>,
    pub community_cards: Vec<PrototypeCard>,
    pub seats: Vec<SeatSnapshot>,
    pub status_banner: String,
}

pub const HERO_ID: &str = "human";
pub const DEMO_RAISE_INCREMENT: u64 = 200;

/// Clockwise seat coordinates matching `src/components/PokerTable/PokerTable.tsx`.
pub fn seat_layout_percent(seat_count: usize, index: usize) -> (u8, u8) {
    const TWO_SEATS: [(u8, u8); 2] = [(50, 100), (50, 0)];
    const NINE_SEATS: [(u8, u8); 9] = [
        (35, 100),
        (0, 75),
        (0, 28),
        (20, 0),
        (50, 0),
        (80, 0),
        (100, 28),
        (100, 75),
        (70, 100),
    ];

    match seat_count {
        2 => TWO_SEATS[index % 2],
        _ => NINE_SEATS[index % 9],
    }
}

pub const fn seat_edge(x: u8, y: u8) -> &'static str {
    if y == 0 {
        "top"
    } else if y == 100 {
        "bottom"
    } else if x == 0 {
        "left"
    } else {
        "right"
    }
}

/// SVG portrait path and theme color matching `src/components/PlayerSeat/PlayerAvatar.tsx`.
pub fn avatar_spec(code: &str) -> (&'static str, &'static str) {
    match code {
        "SP" => (
            "sage",
            "M8 15h16a4 4 0 0 1 4 4v3a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4v-3a4 4 0 0 1 4-4Zm1 5h14M11 9v1m7-4v3m6 0v2",
        ),
        "MG" => (
            "clay",
            "M6 12h17v10a5 5 0 0 1-5 5h-7a5 5 0 0 1-5-5Zm17 2h2a4 4 0 0 1 0 8h-2M11 5v3m6-4v4",
        ),
        "UM" => (
            "blue",
            "M3 17a13 13 0 0 1 26 0H3Zm13-13v21a4 4 0 0 0 8 0M16 5c-5 4-5 8-5 12m5-12c5 4 5 8 5 12",
        ),
        "LP" => (
            "amber",
            "m11 5-6 13h22L21 5H11Zm5 13v9m-6 0h12M24 18v5",
        ),
        "KY" => (
            "lilac",
            "M17 14a7 7 0 1 0-4 4l11 11 4-4-4-4-3 1-4-4ZM9 9h.01",
        ),
        "CK" => (
            "rose",
            "M27 15a7 7 0 0 1-9-10A12 12 0 1 0 27 15ZM10 12h.01M9 21h.01M18 23h.01M17 15h.01",
        ),
        "PN" => (
            "teal",
            "m7 20-2 8 8-2L28 11l-6-6L7 20Zm0 0 6 6M19 8l6 6",
        ),
        "AC" => (
            "sand",
            "M26 18a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM16 12v7h5M5 9l5-5m12 0 5 5M9 27l-2 3m16-3 2 3",
        ),
        _ => (
            "gold",
            "M16 3C12 9 5 12 5 18a6 6 0 0 0 10 4l-3 7h8l-3-7a6 6 0 0 0 10-4c0-6-7-9-11-15Z",
        ),
    }
}

impl TableSnapshot {
    pub fn initial(preset: TablePreset) -> Self {
        let community_cards = vec![
            PrototypeCard::new("Q", 12, Suit::Spades),
            PrototypeCard::new("J", 11, Suit::Spades),
            PrototypeCard::new("10", 10, Suit::Spades),
            PrototypeCard::new("4", 4, Suit::Diamonds),
        ];

        match preset {
            TablePreset::HeadsUp => Self {
                preset,
                stage: DemoStage::Ready,
                big_blind: 20,
                current_bet: 120,
                pot_total: 240,
                active_player_id: Some(HERO_ID.to_string()),
                community_cards,
                seats: vec![
                    SeatSnapshot {
                        id: HERO_ID.to_string(),
                        seat_index: 0,
                        name: "USER",
                        avatar_code: "U",
                        is_human: true,
                        chips: 1880,
                        street_bet: 120,
                        status: SeatStatus::Active,
                        last_action: "轮到你行动",
                        is_dealer: true,
                        blind: Some("SB"),
                        hole_cards: [
                            PrototypeCard::new("A", 1, Suit::Spades),
                            PrototypeCard::new("K", 13, Suit::Hearts),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-sakiko".to_string(),
                        seat_index: 1,
                        name: "肥皂",
                        avatar_code: "SP",
                        is_human: false,
                        chips: 1880,
                        street_bet: 120,
                        status: SeatStatus::Active,
                        last_action: "下注 120",
                        is_dealer: false,
                        blind: Some("BB"),
                        hole_cards: [
                            PrototypeCard::new("A", 1, Suit::Clubs),
                            PrototypeCard::new("Q", 12, Suit::Hearts),
                        ],
                        is_winner: false,
                    },
                ],
                status_banner: "固定原型快照就绪：点击“演示加注收池”验证坐标测量与飞行动画。"
                    .to_string(),
            },
            TablePreset::NineMax => Self {
                preset,
                stage: DemoStage::Ready,
                big_blind: 20,
                current_bet: 120,
                pot_total: 360,
                active_player_id: Some(HERO_ID.to_string()),
                community_cards,
                seats: vec![
                    SeatSnapshot {
                        id: HERO_ID.to_string(),
                        seat_index: 0,
                        name: "USER",
                        avatar_code: "U",
                        is_human: true,
                        chips: 1880,
                        street_bet: 120,
                        status: SeatStatus::Active,
                        last_action: "轮到你行动",
                        is_dealer: true,
                        blind: None,
                        hole_cards: [
                            PrototypeCard::new("A", 1, Suit::Spades),
                            PrototypeCard::new("K", 13, Suit::Hearts),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-sakiko".to_string(),
                        seat_index: 1,
                        name: "肥皂",
                        avatar_code: "SP",
                        is_human: false,
                        chips: 1880,
                        street_bet: 120,
                        status: SeatStatus::Active,
                        last_action: "跟注 120",
                        is_dealer: false,
                        blind: Some("SB"),
                        hole_cards: [
                            PrototypeCard::new("A", 1, Suit::Clubs),
                            PrototypeCard::new("Q", 12, Suit::Hearts),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-mutsumi".to_string(),
                        seat_index: 2,
                        name: "茶杯",
                        avatar_code: "MG",
                        is_human: false,
                        chips: 2000,
                        street_bet: 0,
                        status: SeatStatus::Folded,
                        last_action: "已弃牌",
                        is_dealer: false,
                        blind: Some("BB"),
                        hole_cards: [
                            PrototypeCard::new("7", 7, Suit::Clubs),
                            PrototypeCard::new("2", 2, Suit::Diamonds),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-uika".to_string(),
                        seat_index: 3,
                        name: "雨伞",
                        avatar_code: "UM",
                        is_human: false,
                        chips: 1880,
                        street_bet: 120,
                        status: SeatStatus::Active,
                        last_action: "下注 120",
                        is_dealer: false,
                        blind: None,
                        hole_cards: [
                            PrototypeCard::new("K", 13, Suit::Clubs),
                            PrototypeCard::new("J", 11, Suit::Diamonds),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-nyamu".to_string(),
                        seat_index: 4,
                        name: "台灯",
                        avatar_code: "LP",
                        is_human: false,
                        chips: 2000,
                        street_bet: 0,
                        status: SeatStatus::Folded,
                        last_action: "已弃牌",
                        is_dealer: false,
                        blind: None,
                        hole_cards: [
                            PrototypeCard::new("9", 9, Suit::Hearts),
                            PrototypeCard::new("8", 8, Suit::Diamonds),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-tomori".to_string(),
                        seat_index: 5,
                        name: "钥匙",
                        avatar_code: "KY",
                        is_human: false,
                        chips: 2000,
                        street_bet: 0,
                        status: SeatStatus::Folded,
                        last_action: "已弃牌",
                        is_dealer: false,
                        blind: None,
                        hole_cards: [
                            PrototypeCard::new("6", 6, Suit::Hearts),
                            PrototypeCard::new("6", 6, Suit::Clubs),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-anon".to_string(),
                        seat_index: 6,
                        name: "饼干",
                        avatar_code: "CK",
                        is_human: false,
                        chips: 2000,
                        street_bet: 0,
                        status: SeatStatus::Folded,
                        last_action: "已弃牌",
                        is_dealer: false,
                        blind: None,
                        hole_cards: [
                            PrototypeCard::new("J", 11, Suit::Hearts),
                            PrototypeCard::new("5", 5, Suit::Clubs),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-soyo".to_string(),
                        seat_index: 7,
                        name: "铅笔",
                        avatar_code: "PN",
                        is_human: false,
                        chips: 2000,
                        street_bet: 0,
                        status: SeatStatus::Folded,
                        last_action: "已弃牌",
                        is_dealer: false,
                        blind: None,
                        hole_cards: [
                            PrototypeCard::new("8", 8, Suit::Clubs),
                            PrototypeCard::new("3", 3, Suit::Spades),
                        ],
                        is_winner: false,
                    },
                    SeatSnapshot {
                        id: "ai-rana".to_string(),
                        seat_index: 8,
                        name: "闹钟",
                        avatar_code: "AC",
                        is_human: false,
                        chips: 2000,
                        street_bet: 0,
                        status: SeatStatus::Folded,
                        last_action: "已弃牌",
                        is_dealer: false,
                        blind: None,
                        hole_cards: [
                            PrototypeCard::new("5", 5, Suit::Diamonds),
                            PrototypeCard::new("4", 4, Suit::Clubs),
                        ],
                        is_winner: false,
                    },
                ],
                status_banner: "9 人原型快照就绪：点击“演示加注收池”验证多人座位坐标与收池飞行。"
                    .to_string(),
            },
        }
    }

    /// Applies the hero raise (+200) step while preserving total chips in play.
    pub fn apply_hero_raise(&mut self) {
        if let Some(hero) = self.seats.iter_mut().find(|seat| seat.id == HERO_ID) {
            let delta = DEMO_RAISE_INCREMENT.min(hero.chips);
            hero.chips -= delta;
            hero.street_bet += delta;
            hero.last_action = "加注到 320";
            self.current_bet = hero.street_bet;
            self.pot_total += delta;
        }
        self.stage = DemoStage::Raising;
        self.status_banner = "步骤 1/3：USER 加注 +200（筹码自座位飞向押注点）…".to_string();
    }

    /// Sweeps all street bets into the central pot (display total already includes them).
    pub fn apply_collect_bets(&mut self) {
        for seat in &mut self.seats {
            seat.street_bet = 0;
        }
        self.current_bet = 0;
        self.stage = DemoStage::CollectingPot;
        self.status_banner = "步骤 2/3：各押注席筹码汇入主底池…".to_string();
    }

    /// Awards the full pot to the hero and enters final settled state.
    pub fn apply_award_winner(&mut self, cancelled: bool) {
        let award = self.pot_total;
        if let Some(hero) = self.seats.iter_mut().find(|seat| seat.id == HERO_ID) {
            hero.chips += award;
            hero.last_action = "赢得底池";
            hero.is_winner = true;
        }
        self.active_player_id = None;
        self.stage = DemoStage::Settled;
        self.status_banner = if cancelled {
            format!("已立即取消动画、清空飞行节点并直接恢复终态（USER 赢得 {award} 筹码）。")
        } else {
            format!("演示完成：USER 赢得主底池 {award} 筹码（可点击“重置快照”再次演示）。")
        };
    }

    /// Computes the deterministic final settled state for instant cancellation.
    pub fn settled(preset: TablePreset, cancelled: bool) -> Self {
        let mut next = Self::initial(preset);
        next.apply_hero_raise();
        next.apply_collect_bets();
        next.apply_award_winner(cancelled);
        next
    }

    /// Total chips across stacks + unsettled pot (display pot is excluded after settlement).
    pub fn total_chips(&self) -> u64 {
        let stacks: u64 = self.seats.iter().map(|seat| seat.chips).sum();
        if self.stage == DemoStage::Settled {
            stacks
        } else {
            stacks + self.pot_total
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_are_conserved_across_demo_transitions() {
        for preset in [TablePreset::HeadsUp, TablePreset::NineMax] {
            let initial = TableSnapshot::initial(preset);
            let expected_total = initial.total_chips();

            let mut stepped = initial.clone();
            stepped.apply_hero_raise();
            assert_eq!(stepped.total_chips(), expected_total);

            stepped.apply_collect_bets();
            assert_eq!(stepped.total_chips(), expected_total);

            stepped.apply_award_winner(false);
            assert_eq!(stepped.total_chips(), expected_total);

            let cancelled = TableSnapshot::settled(preset, true);
            assert_eq!(cancelled.total_chips(), expected_total);
            assert_eq!(cancelled.seats[0].chips, stepped.seats[0].chips);
        }
    }

    #[test]
    fn card_asset_filenames_match_public_cards_naming() {
        assert_eq!(
            PrototypeCard::new("A", 1, Suit::Spades).asset_file_name(),
            "S-1.png"
        );
        assert_eq!(
            PrototypeCard::new("K", 13, Suit::Hearts).asset_file_name(),
            "H-13.png"
        );
        assert_eq!(
            PrototypeCard::new("10", 10, Suit::Clubs).asset_file_name(),
            "C-10.png"
        );
        assert_eq!(
            PrototypeCard::new("4", 4, Suit::Diamonds).asset_file_name(),
            "D-4.png"
        );
    }
}
