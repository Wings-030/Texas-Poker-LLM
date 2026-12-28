use super::*;
use crate::animation::AnchorKey as Anchor;
use table::Face;
mod actions;
mod view;
use view::*;

#[component]
pub(super) fn Actor(code: String, #[props(default = false)] seated: bool) -> Element {
    let mut failed = use_signal(|| false);
    let cell = ["LP", "MG", "UM", "AC", "KY", "SP", "CK", "PN"]
        .iter()
        .position(|&c| c == code);
    rsx! {
        div { class: "club-actor", aria_hidden: "true", "data-code": "{code}",
            if let Some(i) = cell.filter(|_| !failed()) {
                // The two masks share a decoded sheet. Setup only needs the still.
                for layer in ["club-body", "club-head"].into_iter().take(if seated { 2 } else { 1 }) {
                    div { class: "{layer}",
                        img {
                            src: if i < 4 { "/art/private-room/cast-a.webp" } else { "/art/private-room/cast-b.webp" },
                            style: "left:-{i%2*100}%;top:-{i/2%2*100}%;",
                            alt: "",
                            draggable: "false",
                            onerror: move |_| failed.set(true),
                        }
                    }
                }
            } else {
                {avatar(&code, "club-symbol")}
            }
        }
    }
}

#[component]
fn ChipsOnFelt() -> Element {
    rsx! {
        span { class: "club-chips", aria_hidden: "true",
            i {}
            i {}
            i {}
        }
    }
}

#[component]
fn Place(seat: SeatView, hero: bool) -> Element {
    let app = room();
    let id = seat.id.clone();
    let bet_id = id.clone();
    let quiet = matches!(seat.status, Status::Folded | Status::Eliminated);
    let state = if seat.won {
        "won"
    } else if seat.active {
        "acting"
    } else if quiet {
        "quiet"
    } else {
        ""
    };
    let pose = match app.motion.gesture.read().as_ref() {
        Some((player, Cue::Bet)) if player == &id => "push",
        Some((player, Cue::Fold)) if player == &id => "fold",
        _ => "",
    };
    let kind = if hero { "club-hero" } else { "club-guest" };
    rsx! {
        article { class: "{kind} {state}", "data-gesture": pose, "data-player-id": "{seat.id}",
            if !hero {
                div { class: "club-portrait",
                    if seat.status != Status::Eliminated {
                        Actor { key: "{seat.code}", code: seat.code, seated: true }
                    }
                }
            }
            div {
                class: "club-id",
                onmounted: move |e| app.motion.mount(Anchor::Seat(id.clone()), e),
                if seat.stack > 0 {
                    ChipsOnFelt {}
                }
                div { class: "club-hand",
                    for card in seat.cards {
                        Face { card, small: !hero }
                    }
                }
                div { class: "club-name",
                    strong { "{seat.name}" }
                    if !seat.positions.is_empty() {
                        small { "{seat.positions}" }
                    }
                    div { class: "club-stack", "{amount(seat.stack)}" }
                }
            }
            div {
                class: "club-last",
                onmounted: move |e| app.motion.mount(Anchor::SeatBet(bet_id.clone()), e),
                if seat.bet > 0 {
                    span { class: "club-bet", "{amount(seat.bet)}" }
                }
                "{seat.action}"
            }
        }
    }
}

#[component]
fn Ledger() -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let state = app.session.read();
    let Some(g) = state.game() else {
        return rsx! {};
    };
    let settled = *state.runtime() == Runtime::WaitingForNextHand;
    let name = |id: &String| {
        g.players()
            .iter()
            .find(|p| &p.id == id)
            .map(|p| player_name(p, en))
            .unwrap_or_default()
    };
    rsx! {
        details { class: "club-ledger",
            summary { "{t(\"牌局信息\")}" }
            div { class: "club-sheet",
                if settled {
                    if let Some(r) = g.result() {
                        for a in &r.awards {
                            strong {
                                if a.pot_index == 0 {
                                    "{t(\"主底池\")}"
                                } else {
                                    "{t(\"边池\")} {a.pot_index}"
                                }
                                " · {amount(a.amount)}"
                            }
                            for id in &a.winner_ids {
                                p { "{name(id)} +{amount(a.shares[id])}" }
                            }
                        }
                    }
                } else if g.result().is_none() {
                    for (i, pot) in build_pots(g.players()).unwrap_or_default().iter().enumerate() {
                        p {
                            if i == 0 {
                                "{t(\"主底池\")}"
                            } else {
                                "{t(\"边池\")} {i}"
                            }
                            " · {amount(pot.amount)}"
                        }
                    }
                }
                for (i, s) in g.replay()
                    .iter()
                    .rev()
                    .enumerate()
                    .filter(|(_, s)| *state.runtime() != Runtime::Animating || s.action.is_some())
                {
                    if let Some(r) = g.result().filter(|_| settled && i == 0) {
                        p { "{outcome(g, r, en)}" }
                    } else {
                        p { "{game_text(en,&s.action_text)}" }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn ClubTable() -> Element {
    let mut app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let state = app.session.read();
    let Some(g) = state.game() else {
        return rsx! {};
    };
    let gen = state.generation();
    let cfg = state.config().unwrap().clone();
    let prefs = state.settings();
    let settled = *state.runtime() == Runtime::WaitingForNextHand;
    let turn = *state.runtime() == Runtime::Ready && g.current_seat() == 0;
    let movement = if !prefs.animation || prefs.speed == GameSpeed::Instant {
        "still"
    } else if prefs.speed == GameSpeed::Fast {
        "fast"
    } else {
        "normal"
    };
    let mut players = seats(g, en, settled);
    let hero = players.remove(0);
    let n = players.len();
    let hand = t("第 {count} 手").replace("{count}", &g.hand_number().to_string());
    let street = if *state.runtime() == Runtime::Animating {
        match *app.motion.visible.read() {
            0..=2 => Phase::Preflop,
            3 => Phase::Flop,
            4 => Phase::Turn,
            _ => Phase::River,
        }
    } else {
        g.phase()
    };
    let stage = if settled && g.result().is_some_and(|r| r.reason == Reason::Uncontested) {
        t("本手结算")
    } else {
        t(table::phase(street))
    };
    let actor = player_name(&g.players()[g.current_seat()], en);
    rsx! {
        main { class: "club-table", "data-guests": "{n}", "data-motion": movement,
            style: "--seats:{n}",
            motion::Layer {}
            header { class: "club-tools",
                button { onclick: move |_| app.open(Page::Home), "‹  {t(\"主页\")}" }
                span { "{hand}　{stage}" }
                span { "{t(\"盲注\")}  {g.config().small_blind}/{g.config().big_blind}" }
                if let Some(tour) = g.tournament() {
                    span { "Lv. {tour.blind_level+1} · {tour.hands_until_next_level}" }
                }
                Ledger {}
                button { onclick: move |_| app.start(cfg.clone()), "{t(\"重新开始\")}" }
                button { onclick: move |_| app.modal.set(Some(settings::Tab::Table)), "{t(\"偏好设置\")}" }
            }
            section { class: "club-guests",
                for seat in players {
                    Place { key: "{seat.id}", seat, hero: false }
                }
            }
            section { class: "club-middle",
                div {
                    class: "club-deck",
                    onmounted: move |e| app.motion.mount(Anchor::Deck, e),
                    Face { card: None, small: true }
                }
                div {
                    class: "club-pot",
                    onmounted: move |e| app.motion.mount(Anchor::Pot, e),
                    if g.pot() > 0 {
                        ChipsOnFelt {}
                    }
                    "{t(\"底池\")}"
                    strong { "{amount(g.pot())}" }
                }
                div {
                    class: "club-board",
                    onmounted: move |e| app.motion.mount(Anchor::Board, e),
                    for i in 0..5 {
                        Face {
                            board_index: i,
                            slot: true,
                            card: if i < *app.motion.visible.read() { g.community().get(i).copied() } else { None },
                        }
                    }
                }
                if let Some((id, text)) = (app.talk)() {
                    if let Some(p) = g.players().iter().find(|p| p.id == id) {
                        div { class: "club-talk", "{tr(en,&p.name)}　{text}" }
                    }
                }
            }
            footer { class: "club-dock",
                Place { seat: hero, hero: true }
                if let Some(r) = g.result().filter(|_| settled) {
                    section { class: "club-outcome", role: "status",
                        div {
                            strong { "{outcome(g, r, en)}" }
                            p { "{t(\"你的收益\")}  {r.net[&g.players()[0].id]:+}" }
                            if let Some(rank) = g.players()[0].finish_place {
                                p { "{t(\"你的排名\")}  #{rank}" }
                            }
                        }
                        if g.is_finished() {
                            button {
                                class: "primary",
                                onclick: move |_| app.open(Page::Home),
                                "{t(\"主页\")}"
                            }
                        } else {
                            button {
                                class: "primary",
                                onclick: move |_| app.next(gen),
                                "{t(\"下一手\")}"
                            }
                        }
                    }
                } else if turn {
                    if prefs.beginner_help && prefs.show_hints {
                        details { class: "club-guide",
                            summary { aria_label: t("学习助手"),
                                if en { "Hints" } else { "学习助手" }
                            }
                            table::Help {}
                        }
                    }
                    div { class: "club-controls",
                        actions::Actions { key: "{gen}", gen }
                    }
                } else if state.ticket().is_some() {
                    table::Thinking {}
                } else if g.result().is_none() {
                    span { class: "club-wait", role: "status",
                        if *state.runtime() == Runtime::Animating {
                            if en {
                                "Dealing…"
                            } else {
                                "牌局进行中…"
                            }
                        } else {
                            "{actor}  ·  {t(\"正在思考中\")}…"
                        }
                    }
                }
            }
        }
    }
}
