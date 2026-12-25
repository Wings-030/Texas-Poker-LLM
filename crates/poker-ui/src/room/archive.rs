use super::*;
use table::Face;
fn percent(n: u64, d: u64) -> String {
    format!("{:.1}%", n as f64 * 100. / d.max(1) as f64)
}
#[component]
pub fn Stats() -> Element {
    let mut app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let mut filter = use_signal(|| 0usize);
    let mut confirm = use_signal(|| false);
    let mut pending = use_signal(|| None::<SaveDataV1>);
    let data = app.session.read();

    let mut s = Statistics::default();
    let range = filter();
    if range == 0 {
        s = data.statistics().clone()
    } else {
        for r in data
            .history()
            .iter()
            .filter(|r| match range {
                1 => r.mode == GameMode::Quick,
                2 => r.mode == GameMode::Tournament,
                _ => true,
            })
            .take(if range > 2 { range } else { 300 })
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            s.record(r)
        }
    }
    let metrics = [
        ("总手牌", s.hands.to_string()),
        ("胜率", percent(s.hands_won, s.hands)),
        ("VPIP", percent(s.vpip_hands, s.hands)),
        ("PFR", percent(s.pfr_hands, s.hands)),
        ("WTSD", percent(s.showdowns, s.hands)),
        ("W$SD", percent(s.showdown_wins, s.showdowns)),
        ("总盈亏", format!("{:+}", s.net_chips)),
        (
            "平均每手",
            format!("{:.1}", s.net_chips as f64 / s.hands.max(1) as f64),
        ),
        ("最大单手盈利", s.biggest_win.to_string()),
        ("最大单手亏损", s.biggest_loss.to_string()),
        ("全下次数", s.all_ins.to_string()),
        (
            "最长连胜 / 连败",
            format!("{} / {}", s.longest_win_streak, s.longest_loss_streak),
        ),
    ];
    let mut rows = s.starting_hands.values().collect::<Vec<_>>();
    rows.sort_by_key(|r| std::cmp::Reverse(r.hands));
    let total = data.statistics();
    rsx! {
        main { class: "content-page",
            div { class: "page-heading",
                div {
                    span { class: "eyebrow", "{t(\"数据中心\")}" }
                    h1 { "{t(\"牌局统计\")}" }
                }
                div { class: "settings-actions",
                    button { onclick: move |_| app.export(), "{t(\"导出存档\")}" }
                    label { class: "file-button",
                        "{t(\"导入存档\")}"
                        input {
                            r#type: "file",
                            accept: ".json",
                            onchange: move |e| async move {
                                if let Some(file) = e.files().first() {
                                    if let Ok(text) = file.read_string().await {
                                        if let Ok(d) = app.io().import(&text) {
                                            pending.set(Some(d));
                                            return;
                                        }
                                    }
                                    app.notice.set(if en { "Invalid save" } else { "存档无效" }.into());
                                }
                            },
                        }
                    }
                    button {
                        class: "danger",
                        onclick: move |_| {
                            if confirm() {
                                app.send(Command::Import(Box::default()));
                                app.open(Page::Home)
                            } else {
                                confirm.set(true)
                            }
                        },
                        if confirm() {
                            if en {
                                "Confirm reset"
                            } else {
                                "确认清空"
                            }
                        } else {
                            "{t(\"清空数据\")}"
                        }
                    }
                }
            }
            if pending.read().is_some() {
                private::Confirm {
                    label: if en {"Replace your current game, history and preferences with this save?"} else {"导入将替换当前牌局、历史和偏好设置，确认继续？"},
                    oncancel:move |_|pending.set(None),
                    onaccept:move |_|{
                        let save=pending.write().take();
                        if let Some(d)=save {
                            app.send(Command::Import(Box::new(d)));
                            app.open(Page::Home);
                        }
                    }
                }
            }
            div { class: "filter-tabs",
                for (id, label) in [
                    (0, "总体"),
                    (10, "最近 10 手"),
                    (50, "最近 50 手"),
                    (100, "最近 100 手"),
                    (1, "快速游戏"),
                    (2, "锦标赛"),
                ]
                {
                    button {
                        class: if id == range { "active" } else { "" },
                        onclick: move |_| filter.set(id),
                        "{t(label)}"
                    }
                }
            }
            div { class: "stats-content",
                div { class: "metric-grid",
                    for (label, value) in metrics {
                        article { class: "metric-card",
                            span { "{t(label)}" }
                            strong { "{value}" }
                        }
                    }
                }
                section { class: "data-card",
                    h2 { "{t(\"起手牌表现\")}" }
                    div { class: "starting-table",
                        div { class: "table-row header",
                            for title in ["起手牌", "总手牌", "胜率", "总盈亏"] {
                                span { "{t(title)}" }
                            }
                        }
                        for r in rows.into_iter().take(12) {
                            div { class: "table-row",
                                span { "{r.key}" }
                                span { "{r.hands}" }
                                span { "{percent(r.wins,r.hands)}" }
                                span { "{r.net_chips}" }
                            }
                        }
                    }
                }
                section { class: "data-card compact-stats",
                    p {
                        "{t(\"快速游戏\")} {total.quick_games} · {t(\"锦标赛\")} {total.tournaments} · 🏆 {total.tournament_wins}"
                    }
                    p {
                        "{t(\"弃牌\")} {s.folds} · {t(\"跟注\")} {s.calls} · {t(\"加注\")} {s.raises}"
                    }
                }
            }
        }
    }
}

#[component]
pub fn Replay() -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let mut choice = use_signal(|| 0usize);
    let mut index = use_signal(|| 0usize);
    let mut playing = use_signal(|| false);
    let state = app.session.read();
    let history = state.history();
    let last = history
        .get(choice())
        .map(|r| r.replay.len().saturating_sub(1))
        .unwrap_or_default();
    use_effect(move || {
        let i = index();
        let c = choice();
        if playing() && i < last {
            spawn(async move {
                app.io().wait(900).await;
                if playing() && index() == i && choice() == c {
                    index.set(i + 1);
                    if i + 1 == last {
                        playing.set(false)
                    }
                }
            });
        }
    });
    let item = history
        .get(choice())
        .and_then(|r| r.replay.get(index()).map(|s| (r, s)));
    rsx! {
        main { class: "content-page replay-page",
            div { class: "page-heading",
                div {
                    span { class: "eyebrow", "{t(\"牌局档案\")}" }
                    h1 { "{t(\"历史与复盘\")}" }
                }
            }
            div { class: "history-layout",
                aside { class: "history-list",
                    for (i, r) in history.iter().enumerate() {
                        button {
                            key: "{r.id}",
                            class: if i == choice() { "selected" } else { "" },
                            onclick: move |_| {
                                choice.set(i);
                                index.set(0);
                                playing.set(false)
                            },
                            strong {
                                "#{r.hand_number} · {r.result.net.get(\"hero\").copied().unwrap_or_default():+}"
                            }
                            small {
                                "{game_text(en,&r.replay.last().map(|s|s.action_text.clone()).unwrap_or_default())}"
                            }
                        }
                    }
                }
                if let Some((r, step)) = item {
                    div { class: "replay-viewer",
                        section { class: "replay-stage",
                            div { class: "replay-meta",
                                span { "{t(\"步骤\")} {index()+1} / {last+1}" }
                                strong { "{t(\"主底池\")} {step.pot}" }
                            }
                            div { class: "community-cards",
                                for i in 0..5 {
                                    Face {
                                        card: step.community_cards.get(i).copied(),
                                        slot: true,
                                    }
                                }
                            }
                            div { class: "replay-hero",
                                span { "{t(\"你当时可见的底牌\")}" }
                                div { class: "hole-cards static",
                                    for c in &r.hero_cards {
                                        Face { card: *c, small: true }
                                    }
                                }
                            }
                            div { class: "replay-action", "{game_text(en,&step.action_text)}" }
                            div { class: "replay-stacks",
                                for p in &r.players {
                                    span {
                                        "{tr(en,&p.name)}"
                                        strong {
                                            "{step.player_chips.get(&p.id).copied().unwrap_or_default()}"
                                        }
                                        if index() == last && r.result.reason == Reason::Showdown && p.id != "hero" {
                                            if let Some(cards) = r.revealed_hole_cards.get(&p.id) {
                                                for c in cards {
                                                    " {card_text(c)}"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "replay-controls",
                            for (label, n) in [
                                ("⏮", 0),
                                ("◀", index().saturating_sub(1)),
                                ("▶", (index() + 1).min(last)),
                                ("⏭", last),
                            ]
                            {
                                button {
                                    onclick: move |_| {
                                        playing.set(false);
                                        index.set(n)
                                    },
                                    "{label}"
                                }
                            }
                            button {
                                class: "primary",
                                onclick: move |_| {
                                    if index() == last {
                                        index.set(0)
                                    }
                                    playing.toggle()
                                },
                                if playing() {
                                    "{t(\"暂停\")}"
                                } else {
                                    "{t(\"自动播放\")}"
                                }
                            }
                        }
                        aside { class: "analysis-card",
                            span { class: "eyebrow", "{t(\"复盘分析\")}" }
                            if let Ok(hand) = evaluate(
                                &[r.hero_cards.as_slice(), step.community_cards.as_slice()].concat(),
                            )
                            {
                                h3 { "{tr(en,&hand.name)}" }
                            }
                        }
                    }
                } else {
                    div { class: "empty-state",
                        if en {
                            "No hands yet"
                        } else {
                            "暂无历史牌局"
                        }
                    }
                }
            }
        }
    }
}
