use super::*;
use crate::animation::AnchorKey as Key;

#[component]
pub(super) fn Face(
    card: Option<Card>,
    board_index: Option<usize>,
    #[props(default = false)] small: bool,
    #[props(default = false)] slot: bool,
) -> Element {
    let motion = room().motion;
    let mut failed = use_signal(String::new);
    let path = card
        .map(crate::cards::path)
        .unwrap_or_else(|| crate::cards::BACK.into());
    let label = card.as_ref().map(card_text).unwrap_or_else(|| "♠".into());
    let kind = if card.is_some() {
        "card-front"
    } else if slot {
        "card-slot"
    } else {
        "card-back"
    };
    let size = if small { "small" } else { "" };
    let rank = label.trim_end_matches(['S', 'H', 'D', 'C']);
    rsx! {
        div {
            class: "playing-card {kind} {size}",
            onmounted: move |e| {
                if let Some(i) = board_index {
                    motion.mount(Key::Slot(i), e)
                }
            },
            "data-rank": "{rank}",
            aria_label: "{label}",
            if !slot || card.is_some() {
                if failed() == path {
                    span { class: "card-artwork-fallback",
                        strong { "{label}" }
                    }
                } else {
                    img {
                        src: "{path}",
                        alt: "",
                        draggable: "false",
                        onerror: move |_| failed.set(path.clone()),
                    }
                }
            }
        }
    }
}
fn layout(n: usize) -> &'static [(u8, u8)] {
    match n {
        2 => &[(50, 100), (50, 0)],
        3 => &[(50, 100), (0, 30), (100, 30)],
        4 => &[(50, 100), (0, 50), (50, 0), (100, 50)],
        5 => &[(50, 100), (0, 65), (22, 0), (78, 0), (100, 65)],
        6 => &[(50, 100), (0, 68), (0, 20), (50, 0), (100, 20), (100, 68)],
        7 => &[
            (50, 100),
            (0, 72),
            (0, 25),
            (30, 0),
            (70, 0),
            (100, 25),
            (100, 72),
        ],
        8 => &[
            (50, 100),
            (0, 75),
            (0, 28),
            (20, 0),
            (50, 0),
            (80, 0),
            (100, 28),
            (100, 75),
        ],
        9 => &[
            (35, 100),
            (0, 75),
            (0, 28),
            (20, 0),
            (50, 0),
            (80, 0),
            (100, 28),
            (100, 75),
            (70, 100),
        ],
        _ => &[],
    }
}
fn phase(p: Phase) -> &'static str {
    match p {
        Phase::Preflop => "翻牌前",
        Phase::Flop => "翻牌",
        Phase::Turn => "转牌",
        Phase::River => "河牌",
        Phase::Showdown => "摊牌",
        Phase::Finished => "结束",
    }
}

#[component]
fn Seat(index: usize) -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let state = app.session.read();
    let g = state.game().unwrap();
    let p = &g.players()[index];
    let (x, y) = layout(g.players().len())[index];
    let edge = if y == 0 {
        "top"
    } else if y == 100 {
        "bottom"
    } else if x == 0 {
        "left"
    } else {
        "right"
    };
    let seat_id = p.id.clone();
    let bet_id = seat_id.clone();
    let style = format!("--seat-x: {x}%; --seat-y: {y}%;");
    let (d, s, b) = g.positions();
    let active = g.result().is_none() && index == g.current_seat();
    let thinking = active && index != 0 && state.ticket().is_some();
    let winner = g.result().is_some_and(|r| r.winner_ids.contains(&p.id));
    let reveal =
        index == 0 || (g.result().is_some_and(|r| r.reason == Reason::Showdown) && p.live());
    let name = tr(en, &p.name);
    let code = characters()
        .unwrap()
        .into_iter()
        .find(|c| c.id == p.id)
        .map(|c| c.code)
        .unwrap_or_default();
    let status = match p.status {
        Status::Folded => "folded",
        Status::AllIn => "all-in",
        Status::Eliminated => "eliminated",
        _ => "active-seat",
    };
    let classes = format!(
        "player-seat seat-{index} {status} {} {} {} {}",
        if index == 0 { "hero-seat" } else { "" },
        if active { "active" } else { "" },
        if winner { "winner" } else { "" },
        if thinking { "thinking" } else { "" }
    );
    let label = match p.status {
        Status::Folded => t("已弃牌").to_string(),
        Status::Eliminated => t("已淘汰").into(),
        Status::AllIn => t("全下").into(),
        _ if thinking => t("正在思考中").into(),
        _ => g
            .actions()
            .iter()
            .rev()
            .find(|a| a.player_id == p.id && a.street == g.phase())
            .map(|a| game_text(en, &a.label))
            .unwrap_or_else(|| {
                if p.street_bet > 0 {
                    format!("{} {}", t("盲注"), p.street_bet)
                } else {
                    t("等待").into()
                }
            }),
    };
    let talk = (app.talk)()
        .filter(|(id, _)| *id == p.id)
        .map(|(_, s)| s)
        .unwrap_or_default();
    rsx! {
        if thinking || !talk.is_empty() {
            div {
                class: "table-talk-bubble",
                style: "{style}",
                "data-edge": edge,
                if thinking {
                    "{t(\"正在思考中\")}…"
                } else {
                    "{talk}"
                }
            }
        }
        div {
            class: classes,
            onmounted: move |e| app.motion.mount(Key::Seat(seat_id.clone()), e),
            style: "{style}",
            "data-edge": edge,
            "data-player-id": "{p.id}",
            "data-state": status,
            {avatar(&code, "avatar")}
            div { class: "seat-info",
                div { class: "seat-name",
                    strong { "{name}" }
                    span { class: "seat-markers",
                        if d == index {
                            span { class: "dealer-chip", "D" }
                        }
                        if s == index {
                            span { class: "blind-chip blind-sb", "SB" }
                        }
                        if b == index {
                            span { class: "blind-chip blind-bb", "BB" }
                        }
                    }
                }
                span { class: "chip-count", "{p.chips} {t(\"筹码\")}" }
                span { class: "player-action", "{label}" }
            }
            if active {
                span { class: "turn-indicator",
                    i {}
                    "{t(\"轮到行动\")}"
                }
            }
            span {
                onmounted: move |e| app.motion.mount(Key::SeatBet(bet_id.clone()), e),
                class: if p.street_bet == 0 { "seat-bet empty" } else { "seat-bet" },
                "{p.street_bet}"
            }
            if p.status != Status::Folded && p.status != Status::Eliminated {
                div { class: "hole-cards",
                    for card in &p.hole_cards {
                        Face { card: reveal.then_some(*card), small: true }
                    }
                }
            }
        }
    }
}

#[component]
fn Actions() -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let state = app.session.read();
    let g = state.game().unwrap();
    let hero = &g.players()[0];
    let l = g.legal().unwrap();
    let enabled = g.current_seat() == 0 && *state.runtime() == Runtime::Ready && l.can_fold;
    let raise = enabled && (l.can_raise || l.can_bet);
    let max = l.max_raise_to;
    let min = l.min_raise_to.unwrap_or(max).min(max);
    let mut amount = use_signal(move || min);
    let target = amount().clamp(min, max);
    let after = hero
        .chips
        .saturating_sub(target.saturating_sub(hero.street_bet));
    let check = l.can_check;
    let call = l.can_call;
    let bet = l.can_bet;
    let pot = g.pot();
    let street = hero.street_bet;
    let set = move |e: FormEvent| amount.set(e.value().parse::<u64>().unwrap_or(0).min(max));
    rsx! {
        section { class: if enabled { "action-panel" } else { "action-panel disabled" },
            div { class: "action-player-summary",
                div { class: "action-hole-cards",
                    for c in &hero.hole_cards {
                        Face { card: *c, small: true }
                    }
                }
                strong { "USER · {hero.chips}" }
            }
            div { class: "action-summary",
                span {
                    "{t(\"主底池\")} "
                    strong { "{pot}" }
                }
                span {
                    "{t(\"跟注\")} "
                    strong {
                        if enabled {
                            "{l.to_call}"
                        } else {
                            "—"
                        }
                    }
                }
                span {
                    "{t(\"筹码\")} "
                    strong { "{hero.chips}" }
                }
            }
            div { class: "bet-controls",
                label { class: "amount-field",
                    span { "{t(\"选择下注额\")}" }
                    input {
                        r#type: "number",
                        disabled: !raise,
                        min: "{min}",
                        max: "{max}",
                        value: "{amount}",
                        oninput: set,
                    }
                }
                div { class: "amount-slider",
                    input {
                        r#type: "range",
                        disabled: !raise,
                        min: "{min}",
                        max: "{max}",
                        value: "{target}",
                        oninput: set,
                    }
                    small { "{min} – {max} · {t(\"筹码\")} {after}" }
                }
                div { class: "quick-bets",
                    for (n, label) in [(0, "Min"), (2, "½"), (3, "¾"), (4, "Pot")] {
                        button {
                            disabled: !raise,
                            onclick: move |_| amount.set((street + (pot * n + 2) / 4).clamp(min, max)),
                            "{label}"
                        }
                    }
                }
            }
            div { class: "primary-actions",
                button {
                    class: "danger",
                    disabled: !enabled,
                    onclick: move |_| app.send(Command::Human(Move::Fold)),
                    "{t(\"弃牌\")}"
                }
                button {
                    disabled: !enabled || !check,
                    onclick: move |_| app.send(Command::Human(Move::Check)),
                    "{t(\"过牌\")}"
                }
                button {
                    disabled: !enabled || !call,
                    onclick: move |_| app.send(Command::Human(Move::Call)),
                    "{t(\"跟注\")}"
                    if enabled && call {
                        " {l.to_call}"
                    }
                }
                button {
                    class: "raise-action",
                    disabled: !raise || amount() < min,
                    onclick: move |_| {
                        app
                            .send(
                            Command::Human(if bet { Move::BetTo(target) } else { Move::RaiseTo(target) }),
                        )
                    },
                    if bet {
                        "{t(\"下注\")}"
                    } else {
                        "{t(\"加注\")}"
                    }
                    if raise {
                        " {target}"
                    }
                }
                button {
                    class: "all-in",
                    disabled: !enabled || !l.can_all_in,
                    onclick: move |_| app.send(Command::Human(Move::AllIn)),
                    "{t(\"全下\")}"
                }
            }
        }
    }
}

#[component]
fn Help() -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let hint = use_memo(move || {
        let state = app.session.read();
        let g = state.game()?;
        let info = poker_ai::beginner(g, || app.io().random()).ok()?;
        let cards = &g.players()[0].hole_cards;
        let name = info
            .hand
            .map(|v| v.name)
            .unwrap_or_else(|| format!("{} {}", card_text(&cards[0]), card_text(&cards[1])));
        Some((
            name,
            (info.equity * 100.).round() as u32,
            (info.pot_odds * 100.).round() as u32,
            info.draws.outs,
            info.recommendation,
        ))
    });
    let Some((name, win, odds, outs, action)) = hint() else {
        return rsx! {};
    };
    let action = t(match action {
        ActionType::Call => "跟注",
        ActionType::Check => "过牌",
        ActionType::Raise => "加注",
        ActionType::Bet => "下注",
        ActionType::Fold => "弃牌",
        ActionType::AllIn => "全下",
    });
    rsx! {
        aside { class: "beginner-help",
            div { class: "panel-title",
                span { "{t(\"学习助手\")}" }
                small { "{t(\"仅使用你能看到的信息\")}" }
            }
            div { class: "help-grid",
                if app.prefs().show_hand_name {
                    strong { "{tr(en,&name)}" }
                }
                span {
                    if en {
                        "Equity {win}% · Pot odds {odds}%"
                    } else {
                        "胜率 {win}% · 底池赔率 {odds}%"
                    }
                }
                span { "Outs {outs}" }
                strong { "{action}" }
            }
        }
    }
}
#[component]
fn Thinking() -> Element {
    let app = room();
    let en = app.en();
    let Some(ticket) = app.session.read().ticket() else {
        return rsx! {};
    };
    rsx! {
        aside { class: "ai-thinking-dock",
            span { class: "ai-dock-title", "AI · {app.status}" }
            button {
                class: "ai-cancel-button",
                onclick: move |_| app.send(Command::Cancel(ticket.clone())),
                if en {
                    "Cancel and use local AI"
                } else {
                    "取消并使用本地 AI"
                }
            }
        }
    }
}
#[component]
pub fn Table() -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    use_effect(move || {
        let state = app.session.read();
        let Some(g) = state.game() else { return };
        let gen = state.generation();
        let auto = state.data().settings.auto_next_hand
            && g.phase() == Phase::Showdown
            && *state.runtime() == Runtime::WaitingForNextHand;
        let ask = *state.runtime() == Runtime::Ready && g.current_seat() != 0;
        if !auto && !ask {
            return;
        }
        let io = app.io();
        let delay = match g.config().speed {
            GameSpeed::Instant => 0,
            GameSpeed::Fast => 250,
            _ => 600,
        };
        spawn(async move {
            io.wait(if auto { delay * 3 + 250 } else { delay }).await;
            if gen != app.session.peek().generation() {
                return;
            }
            if auto && app.prefs().auto_next_hand {
                app.next(gen)
            }
            if ask && *app.session.peek().runtime() == Runtime::Ready {
                app.send(Command::Ask(format!("{}-{gen}", io.now())))
            }
        });
    });
    let state = app.session.read();
    let Some(g) = state.game() else {
        return rsx! {};
    };
    let n = g.players().len();
    let actor = tr(en, &g.players()[g.current_seat()].name);
    let gen = state.generation();
    let prefs = &state.data().settings;
    let cfg = state.data().active_game.as_ref().unwrap().config.clone();
    let done = g.phase() == Phase::Finished
        || g.players()[0].chips == 0
        || g.players().iter().filter(|p| p.chips > 0).count() < 2;
    let side = build_pots(g.players())
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.eligible_player_ids.len() > 1)
        .skip(1)
        .collect::<Vec<_>>();
    let mode = if g.tournament().is_some() {
        "tournament"
    } else {
        "quick"
    };
    let hand_label = t("第 {count} 手").replace("{count}", &g.hand_number().to_string());
    let message = game_text(
        en,
        g.replay()
            .last()
            .map(|s| s.action_text.as_str())
            .unwrap_or(""),
    );
    rsx! {
        main { class: "game-page",
            div { class: "game-toolbar",
                div { class: "toolbar-actions",
                    button { onclick: move |_| app.open(Page::Home), "{t(\"主页\")}" }
                    button { onclick: move |_| app.start(cfg.clone()), "{t(\"重新开始\")}" }
                }
                strong { "{hand_label}" }
            }
            if let Some(tour) = g.tournament() {
                div { class: "tournament-bar",
                    span { "{t(\"盲注\")} {g.config().small_blind}/{g.config().big_blind}" }
                    span { "Level {tour.blind_level+1} · {tour.hands_until_next_level}" }
                }
            }
            div { class: "game-layout",
                div { class: "table-column",
                    div { class: "poker-table {mode}-table table-{n}",
                        div { class: "felt-texture" }
                        motion::Layer {}
                        div {
                            class: "card-deck",
                            onmounted: move |e| app.motion.mount(Key::Deck, e),
                            for layer in ["bottom", "middle", "top"] {
                                img {
                                    class: "deck-card deck-card-{layer}",
                                    src: crate::cards::BACK,
                                }
                            }
                        }
                        div { class: "discard-pile" }
                        div { class: "table-monogram",
                            span { "♠" }
                            small { "THE PRIVATE TABLE" }
                        }
                        div { class: "table-round-status",
                            for (label, value) in [
                                ("阶段", t(phase(g.phase())).into()),
                                ("当前下注", g.current_bet().to_string()),
                                ("行动玩家", actor.to_string()),
                            ]
                            {
                                span {
                                    small { "{t(label)}" }
                                    strong { "{value}" }
                                }
                            }
                        }
                        div { class: "community-area",
                            div {
                                class: "community-cards",
                                onmounted: move |e| app.motion.mount(Key::Board, e),
                                for i in 0..5 {
                                    Face {
                                        board_index: i,
                                        card: if i < *app.motion.visible.read() { g.community().get(i).copied() } else { None },
                                        slot: true,
                                    }
                                }
                            }
                            div {
                                class: "pot-display",
                                onmounted: move |e| app.motion.mount(Key::Pot, e),
                                div { class: "pot-chips",
                                    i {}
                                    i {}
                                    i {}
                                }
                                span { "{t(\"主底池\")}" }
                                strong { "{g.pot()}" }
                                for p in side {
                                    small { "{t(\"边池\")} {p.amount}" }
                                }
                            }
                        }
                        for p in g.players() {
                            Seat { key: "{p.id}", index: p.seat }
                        }
                    }
                    Actions { key: "{gen}" }
                }
                aside { class: "info-sidebar",
                    section { class: "live-info",
                        div { class: "panel-title",
                            span { "{t(\"牌局信息\")}" }
                            small { "{t(\"盲注\")} {g.config().small_blind}/{g.config().big_blind}" }
                        }
                        div { class: "action-log",
                            for s in g.replay().iter().rev().take(10) {
                                p { "{game_text(en,&s.action_text)}" }
                            }
                        }
                    }
                    if prefs.beginner_help && prefs.show_hints {
                        Help {}
                    }
                }
            }
            Thinking {}
            if g.result().is_some() && *state.runtime() == Runtime::WaitingForNextHand {
                div { class: "result-banner",
                    div {
                        span { class: "eyebrow", "{t(\"本手结算\")}" }
                        h2 { "{message}" }
                    }
                    if done {
                        button {
                            class: "primary",
                            onclick: move |_| app.open(Page::Home),
                            "{t(\"主页\")}"
                        }
                    } else {
                        button { class: "primary", onclick: move |_| app.next(gen), "{t(\"下一手\")}" }
                    }
                }
            }
        }
    }
}
