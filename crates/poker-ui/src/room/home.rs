use super::*;
fn defaults(mode: GameMode) -> TableConfig {
    let quick = mode == GameMode::Quick;
    TableConfig {
        rules: GameConfig {
            mode,
            speed: GameSpeed::Normal,
            small_blind: if quick { 25 } else { 50 },
            big_blind: if quick { 50 } else { 100 },
            hands_per_level: 5,
        },
        player_count: 6,
        ai_player_ids: characters()
            .unwrap()
            .into_iter()
            .take(5)
            .map(|c| c.id)
            .collect(),
        starting_chips: if quick { 5000 } else { 10000 },
        ai_difficulty: "normal".into(),
    }
}
fn valid_config(c: &TableConfig) -> bool {
    !c.ai_player_ids.is_empty()
        && c.starting_chips >= 200
        && c.rules.small_blind > 0
        && c.rules.big_blind > c.rules.small_blind
        && (2..=20).contains(&c.rules.hands_per_level)
}
#[component]
pub fn Home() -> Element {
    let mut app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let quick_config = use_signal(|| defaults(GameMode::Quick));
    let tournament = use_signal(|| defaults(GameMode::Tournament));
    let mut mode = use_signal(|| GameMode::Quick);
    let mut setup = use_signal(|| !PRIVATE);
    let mut cfg = if mode() == GameMode::Quick {
        quick_config
    } else {
        tournament
    };
    let c = cfg();
    let quick = c.rules.mode == GameMode::Quick;
    let count = c.ai_player_ids.len();
    let valid = valid_config(&c);
    let resume = app.session.read().can_resume();
    let summary = app.session.read().game().map(|g| {
        let mode = if g.tournament().is_some() {
            t("锦标赛")
        } else {
            t("快速游戏")
        };
        let hand = t("第 {count} 手").replace("{count}", &g.hand_number().to_string());
        format!("{mode}  ·  {hand}")
    });
    let heading = t(if quick {
        "建立快速牌桌"
    } else {
        "建立单桌锦标赛"
    });
    let badge = t(if quick { "现金模式" } else { "淘汰赛" });
    let seats = t("{count} 人牌桌").replace("{count}", &(count + 1).to_string());
    if !setup() {
        return rsx! {
            main { class:"club-lobby",
                private::Scene {}
                div { class:"lobby-nav",
                    div { class:"club-brand", span {"♤"} "TEXAS HOLD’EM LLM" }
                    h1 { "{t(\"德州扑克\")}" }
                    if resume {
                        if let Some(info)=summary {small {class:"club-resume","{info}"}}
                        button { class:"primary", onclick:move |_|app.open(Page::Game),
                            "{t(\"继续上次牌局\")}" span {"→"}
                        }
                        button { onclick:move |_|{mode.set(GameMode::Quick);setup.set(true);},
                            if en {"New game"} else {"新开牌局"}
                        }
                    } else {
                        button { class:"primary",onclick:move |_|{
                            let draft=quick_config();
                            if valid_config(&draft) {app.start(draft)} else {mode.set(GameMode::Quick);setup.set(true)}
                        },
                            if en {"Quick seat"} else {"快速入座"} span {"→"}
                        }
                    }
                    button {onclick:move |_|{mode.set(GameMode::Tournament);setup.set(true);},
                        svg {
                            view_box: "0 0 24 24", "aria-hidden": "true",
                            path { d: "M6 3h12v5a6 6 0 0 1-12 0ZM6 5H2v2a5 5 0 0 0 6 5m10-7h4v2a5 5 0 0 1-6 5m-4 2v6m-5 1h10" }
                        }
                        "{t(\"锦标赛\")}"
                    }
                    button {onclick:move |_|{mode.set(GameMode::Quick);setup.set(true);},
                        svg {
                            view_box: "0 0 24 24", "aria-hidden": "true",
                            path { d: "M2 5h3m4 0h13M2 12h12m4 0h4M2 19h5m4 0h11M9 5a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm9 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm-7 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z" }
                        }
                        "{t(\"牌桌设置\")}"
                    }
                    button {onclick:move |_|app.open(Page::Replay),
                        svg {
                            view_box: "0 0 24 24", "aria-hidden": "true",
                            path { d: "M2 10a10 10 0 1 1 4 10M2 5v6h6m4-4v6l4 2" }
                        }
                        "{t(\"历史复盘\")}"
                    }
                    footer {
                        button {onclick:move |_|app.update(|p|p.language=if en {"zh"}else{"en"}.into()), "中 / EN"}
                        button {onclick:move |_|app.open(Page::Stats),"{t(\"统计\")}"}
                        button {onclick:move |_|app.modal.set(Some(settings::Tab::Table)),"{t(\"偏好设置\")}"}
                    }
                }
            }
        };
    }
    rsx! {
        main { class: "home-page",
            if PRIVATE {
                button { class:"club-back", onclick:move |_|setup.set(false), "←  {t(\"主页\")}" }
            } else {
            section { class: "hero-section",
                img { class: "hero-art", src: "/art/poker-room.png", alt: "" }
                div { class: "hero-copy",
                    span { class: "eyebrow",
                        i {}
                        " THE PRIVATE TABLE"
                    }
                    h1 {
                        "{t(\"好牌，\")}"
                        br {}
                        em { "{t(\"更好的判断。\")}" }
                    }
                    p {
                        "{t(\"落座，读懂对手。在每一次下注之间，找到自己的节奏。\")}"
                    }
                    div { class: "hero-features",
                        span { "♠ {t(\"无限注德州扑克\")}" }
                        span { "{t(\"个性 AI 对手\")}" }
                        span { "{t(\"逐手复盘\")}" }
                    }
                    if resume {
                        button {
                            class: "resume-button",
                            onclick: move |_| app.open(Page::Game),
                            span { "{t(\"继续上次牌局\")}" }
                            i { class: "resume-arrow", "↗" }
                        }
                    }
                }
                div { class: "hero-caption",
                    span { "01 / THE CARD ROOM" }
                    span { "PLAY YOUR OWN HAND." }
                }
            }
            }
            section { class: "game-setup",
                aside { class: "setup-sidebar",
                    div { class: "setup-intro",
                        span { class: "eyebrow", "TAKE YOUR SEAT" }
                        h2 { "{t(\"今晚，打哪一局？\")}" }
                        p { "{t(\"选好模式，邀请对手，余下的交给牌桌。\")}" }
                    }
                    div { class: "mode-tabs",
                        for (m, icon, label, desc) in [
                            (GameMode::Quick, "♠", "快速游戏", "固定盲注，输光即结束"),
                            (GameMode::Tournament, "♜", "锦标赛", "盲注升级，决出最后冠军"),
                        ]
                        {
                            button {
                                class: if m == c.rules.mode { "selected" } else { "" },
                                onclick: move |_| mode.set(m),
                                i { "{icon}" }
                                span { "{t(label)}" }
                                small { "{t(desc)}" }
                                b { "↗" }
                            }
                        }
                    }
                    div { class: "room-note",
                        span { "♧" }
                        p { "{t(\"不急于每一手，专注每一步。\")}" }
                        small { "{t(\"自动存档 · 随时回来\")}" }
                    }
                }
                div { class: "setup-card",
                    div { class: "section-heading",
                        div {
                            span { class: "eyebrow", "{t(\"牌桌配置\")}" }
                            h2 { "{heading}" }
                        }
                        span { class: "mode-badge", "{badge}" }
                    }
                    div { class: "form-grid",
                        for (i, label, n) in [
                            (0, "初始筹码", c.starting_chips),
                            (1, "小盲注", c.rules.small_blind),
                            (2, "大盲注", c.rules.big_blind),
                            (3, "每级持续手数", c.rules.hands_per_level as u64),
                        ]
                        {
                            if i != 3 || !quick {
                                label {
                                    span { "{t(label)}" }
                                    input {
                                        r#type: "number",
                                        min: "1",
                                        value: "{n}",
                                        disabled: !quick && (i == 1 || i == 2),
                                        oninput: move |e| {
                                            let n = e.value().parse().unwrap_or(0);
                                            let mut x = cfg.write();
                                            match i {
                                                0 => x.starting_chips = n,
                                                1 => x.rules.small_blind = n,
                                                2 => x.rules.big_blind = n,
                                                _ => x.rules.hands_per_level = u32::try_from(n).unwrap_or(0),
                                            }
                                        },
                                    }
                                }
                            }
                        }
                        label {
                            span { "{t(\"电脑难度\")}" }
                            select { onchange: move |e| cfg.write().ai_difficulty = e.value(),
                                for (v, l) in [("easy", "简单"), ("normal", "普通"), ("hard", "困难")] {
                                    option {
                                        value: v,
                                        selected: c.ai_difficulty == v,
                                        "{t(l)}"
                                    }
                                }
                            }
                        }
                        label {
                            span { "{t(\"游戏速度\")}" }
                            select {
                                onchange: move |e| {
                                    cfg.write().rules.speed = match e.value().as_str() {
                                        "fast" => GameSpeed::Fast,
                                        "instant" => GameSpeed::Instant,
                                        _ => GameSpeed::Normal,
                                    };
                                },
                                for (v, l, speed) in [
                                    ("normal", "正常", GameSpeed::Normal),
                                    ("fast", "快速", GameSpeed::Fast),
                                    ("instant", "即时", GameSpeed::Instant),
                                ]
                                {
                                    option {
                                        value: v,
                                        selected: c.rules.speed == speed,
                                        "{t(l)}"
                                    }
                                }
                            }
                        }
                    }
                    section { class: "ai-player-picker",
                        div { class: "picker-heading",
                            div {
                                h3 { "{t(\"选择电脑玩家\")}" }
                                small { "{t(\"每局可选择 1 至 8 位电脑玩家\")}" }
                            }
                            strong { "{count} / 8" }
                        }
                        div { class: "ai-player-grid",
                            for bot in characters().unwrap() {
                                {
                                    let selected = c.ai_player_ids.contains(&bot.id);
                                    let name = tr(en, &bot.name).to_owned();
                                    rsx! {
                                        button {
                                            key: "{bot.id}",
                                            class: if selected { "selected" } else { "" },
                                            aria_pressed: "{selected}",
                                            onclick: move |_| {
                                                let mut x = cfg.write();
                                                if selected {
                                                    x.ai_player_ids.retain(|k| k != &bot.id)
                                                } else {
                                                    x.ai_player_ids.push(bot.id.clone())
                                                }
                                                x.player_count = x.ai_player_ids.len() + 1;
                                            },
                                            if PRIVATE {club::Actor{code:bot.code.clone()}}else{{avatar(&bot.code, "ai-avatar")}}
                                            strong { "{name}" }
                                            small {
                                                if selected {
                                                    "{t(\"已入座\")}"
                                                } else {
                                                    "{t(\"点击选择\")}"
                                                }
                                            }
                                            span { class: "selection-mark",
                                                if selected {
                                                    "✓"
                                                } else {
                                                    "+"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    button {
                        class: "open-roles",
                        onclick: move |_| app.modal.set(Some(settings::Tab::Roles)),
                        {t("角色与提示词")}
                        span { "→" }
                    }
                    if !valid {
                        p { class: "picker-error",
                            if en {
                                "Select opponents and check stacks and blinds."
                            } else {
                                "请检查对手、筹码和盲注设置。"
                            }
                        }
                    }
                    div { class: "setup-launch",
                        div {
                            strong { "{seats}" }
                            small {
                                "{t(\"初始筹码\")} {c.starting_chips} · {t(\"盲注\")} {c.rules.small_blind}/{c.rules.big_blind}"
                            }
                        }
                        button {
                            class: "primary start-game",
                            disabled: !valid,
                            onclick: move |_| app.start(cfg()),
                            "{t(\"坐下并开始\")} "
                            span { "↗" }
                        }
                    }
                }
            }
        }
    }
}
