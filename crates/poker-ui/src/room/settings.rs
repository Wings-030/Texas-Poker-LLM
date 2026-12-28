use super::*;
use poker_protocol::{system_prompt, CharacterPrompt, CharacterSetting};
mod connection;
mod logs;
use connection::{Connection, Draft, Operation};
use logs::Logs;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tab {
    Table,
    Roles,
    Api,
    Logs,
}

const TABS: [(Tab, &str, &str); 4] = [
    (Tab::Table, "牌桌设置", "M3 7h7m4 0h7M3 17h3m4 0h11M14 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0M10 17a2 2 0 1 1-4 0 2 2 0 1 1 4 0"),
    (Tab::Roles, "角色与提示词", "M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0M4 21a8 7 0 0 1 16 0"),
    (Tab::Api, "API 连接", "M10 13a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-2 2m3 6a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l2-2"),
    (Tab::Logs, "调试与日志", "M5 3h14v18H5zM9 8h6m-6 4h6m-6 4h4"),
];

#[component]
pub(super) fn SettingsModal(initial: Tab) -> Element {
    let mut app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let mut tab = use_signal(|| initial);
    let prefs = use_signal(|| app.prefs());
    let title = TABS.iter().find(|(id, ..)| *id == tab()).unwrap().1;
    let selected = use_signal(|| 0usize);
    let api = use_signal(Draft::default);
    let saving = api.read().busy == Some(Operation::Save);
    let close = move |_| {
        if !saving {
            app.modal.set(None)
        }
    };
    rsx! {
        div { class: "modal-backdrop preferences-backdrop",
            section {
                class: "preferences",
                role: "dialog",
                aria_modal: "true",
                aria_label: t("偏好设置"),
                onkeydown: move |e| {
                    if e.key() == Key::Escape && !saving {
                        app.modal.set(None)
                    }
                },
                div { class: "prefs-head",
                    h2 {
                        if PRIVATE {
                            "{t(title)}"
                        } else {
                            "{t(\"偏好设置\")}"
                        }
                    }
                    button {
                        class: "icon-button",
                        onmounted: move |e| async move {
                            let _ = e.set_focus(true).await;
                        },
                        aria_label: t("关闭"),
                        disabled: saving,
                        onclick: close,
                        "×"
                    }
                }
                nav { class: "prefs-nav", aria_label: t("偏好设置"),
                    if PRIVATE {
                        div { class: "prefs-brand",
                            div { class: "club-brand",
                                span { "♤" }
                                "TEXAS HOLD’EM LLM"
                            }
                            strong { "{t(\"偏好设置\")}" }
                        }
                    }
                    for (id, label, path) in TABS {
                        button {
                            aria_pressed: tab() == id,
                            aria_label: t(label),
                            disabled: api.read().busy.is_some(),
                            onclick: move |_| {
                                tab.set(id);
                                if id == Tab::Api && api.peek().fields.is_null() {
                                    connection::submit(app, api, prefs, tab, Operation::Load);
                                }
                            },
                            svg {
                                view_box: "0 0 24 24",
                                fill: "none",
                                stroke: "currentColor",
                                stroke_width: "1.7",
                                stroke_linecap: "round",
                                stroke_linejoin: "round",
                                path { d: path }
                            }
                            if PRIVATE && en {
                                span { class: "full-tab", "{t(label)}" }
                                span { class: "short-tab",
                                    match id {
                                        Tab::Table => "Table",
                                        Tab::Roles => "Characters",
                                        Tab::Api => "API",
                                        Tab::Logs => "Logs",
                                    }
                                }
                            } else {
                                "{t(label)}"
                            }
                        }
                    }
                    if PRIVATE {
                        div { class: "prefs-scene", aria_hidden: "true",
                            if tab() == Tab::Roles {
                                CharacterPortrait { selected }
                            }
                        }
                    }
                }
                div {
                    class: "prefs-page",
                    inert: saving.then_some(""),
                    key: "{tab():?}",
                    match tab() {
                        Tab::Table => rsx! {
                            General { prefs }
                        },
                        Tab::Roles => rsx! {
                            Roles { prefs, selected }
                        },
                        Tab::Api => rsx! {
                            Connection { api, prefs, tab }
                        },
                        Tab::Logs => rsx! {
                            Logs {}
                        },
                    }
                }
                div { class: "prefs-foot",
                    if api.read().remove {
                        span { class: "negative", "{t(\"保存后将清除 API 配置\")}" }
                    }
                    button { class: "plain", disabled: saving, onclick: close, "{t(\"取消\")}" }
                    button {
                        class: "primary",
                        disabled: api.read().busy.is_some(),
                        onclick: move |_| connection::submit(app, api, prefs, tab, Operation::Save),
                        if saving {
                            "…"
                        } else {
                            "{t(\"保存更改\")}"
                            if PRIVATE {
                                i { aria_hidden: "true", "→" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn CharacterPortrait(selected: Signal<usize>) -> Element {
    let bots = use_hook(|| Rc::new(characters().unwrap()));
    let code = bots[selected()].code.clone();
    rsx! {
        club::Actor { key: "{code}", code }
    }
}

#[component]
fn General(mut prefs: Signal<Preferences>) -> Element {
    let en = room().en();
    let t = move |s: &'static str| tr(en, s);
    let p = prefs();
    rsx! {
        h3 { "{t(\"游戏体验\")}" }
        for (key, title, hint, value) in [
            ("sound", "音效", "发牌、下注与结算音效", p.sound),
            ("animation", "动画", "显示发牌和筹码移动", p.animation),
            ("next", "自动下一手", "结算后自动开始下一手", p.auto_next_hand),
            ("hints", "显示提示", "显示操作提示", p.show_hints),
            ("hand", "显示牌型", "显示当前最佳牌型", p.show_hand_name),
            ("help", "新手辅助", "显示胜率、赔率和建议", p.beginner_help),
            (
                "cards",
                "简约牌面",
                "使用精简的扑克牌样式",
                p.card_style == "minimal",
            ),
        ]
        {
            if key == "hints" {
                h3 { "{t(\"牌桌显示\")}" }
            }
            label { class: "pref-line",
                span {
                    "{t(title)}"
                    small { "{t(hint)}" }
                }
                input {
                    r#type: "checkbox",
                    checked: value,
                    onchange: move |e| {
                        let mut p = prefs.write();
                        let on = e.checked();
                        match key {
                            "sound" => p.sound = on,
                            "animation" => p.animation = on,
                            "next" => p.auto_next_hand = on,
                            "hints" => p.show_hints = on,
                            "hand" => p.show_hand_name = on,
                            "help" => p.beginner_help = on,
                            _ => p.card_style = if on { "minimal" } else { "classic" }.into(),
                        }
                    },
                }
            }
            if key == "animation" {
                label { class: "pref-line",
                    "{t(\"游戏速度\")}"
                    select {
                        onchange: move |e| {
                            prefs.write().speed = match e.value().as_str() {
                                "fast" => GameSpeed::Fast,
                                "instant" => GameSpeed::Instant,
                                _ => GameSpeed::Normal,
                            };
                        },
                        for (id, name, s) in [
                            ("normal", "正常", GameSpeed::Normal),
                            ("fast", "快速", GameSpeed::Fast),
                            ("instant", "即时", GameSpeed::Instant),
                        ]
                        {
                            option { value: id, selected: s == p.speed, "{t(name)}" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Roles(mut prefs: Signal<Preferences>, mut selected: Signal<usize>) -> Element {
    let en = room().en();
    let t = move |s: &'static str| tr(en, s);
    let registry = use_signal(|| characters().unwrap());
    let bots = registry.read();
    let index = selected();
    let bot = &bots[index];
    let name = tr(en, &bot.name);
    let defaults = bot.settings();
    let current = prefs
        .read()
        .ai_characters
        .get(&bot.id)
        .cloned()
        .unwrap_or_else(|| defaults.clone());
    let mut preview = use_signal(|| false);
    let mut edit = move |change: fn(&mut CharacterSetting, String), value: String| {
        let bot = &registry.peek()[index];
        change(
            prefs
                .write()
                .ai_characters
                .entry(bot.id.clone())
                .or_insert_with(|| bot.settings()),
            value,
        )
    };
    let system = if preview() {
        system_prompt(bot, Some(&CharacterPrompt::from(&current)))
    } else {
        String::new()
    };
    rsx! {
        div { class: "roster",
            for (i, b) in bots.iter().enumerate() {
                button {
                    aria_pressed: i == index,
                    onclick: move |_| selected.set(i),
                    if PRIVATE {
                        club::Actor { code: b.code.clone() }
                    } else {
                        {avatar(&b.code, "role-icon")}
                    }
                    "{tr(en,&b.name)}"
                }
            }
        }
        div { class: "role-editor",
            div { class: "role-summary",
                strong { "{name}" }
                button {
                    class: "link-btn",
                    onclick: move |_| {
                        preview.toggle();
                    },
                    if PRIVATE {
                        svg { view_box: "0 0 24 24", "aria-hidden": "true",
                            if preview() {
                                path { d: "M4 16 17 3l4 4-13 13-5 1zM14 6l4 4" }
                            } else {
                                path { d: "M2 12q10-15 20 0-10 15-20 0z" }
                                circle { cx: "12", cy: "12", r: "3" }
                            }
                        }
                    }
                    if preview() {
                        "{t(\"返回编辑\")}"
                    } else {
                        "{t(\"预览系统提示词\")}"
                    }
                }
                label {
                    "{t(\"启用大模型\")}"
                    input {
                        r#type: "checkbox",
                        checked: current.use_model,
                        onchange: move |_| edit(|s, _| s.use_model = !s.use_model, String::new()),
                    }
                }
            }
            if !current.use_model {
                p { class: "muted",
                    "{t(\"当前使用内置策略。启用大模型后，角色提示词才会生效。\")}"
                }
            }
            if preview() {
                p { class: "muted", "{t(\"预览不包含实时牌局数据。\")}" }
                pre { class: "system-preview", "{system}" }
            } else {
                fieldset { disabled: !current.use_model,
                    for (i, label, placeholder, value, original) in [
                        (
                            0,
                            "角色性格",
                            "控制角色的性格、语气和桌上表达方式。",
                            current.personality,
                            defaults.personality,
                        ),
                        (
                            1,
                            "打牌风格",
                            "描述起手牌范围、进攻性和风险偏好",
                            current.playing_style,
                            defaults.playing_style,
                        ),
                        (
                            2,
                            "附加提示词",
                            "例如：本局更重视位置优势，不要轻易全下。",
                            current.prompt,
                            String::new(),
                        ),
                    ]
                    {
                        {
                            let mut update = move |value| edit(
                                match i {
                                    0 => |s, v| s.personality = v,
                                    1 => |s, v| s.playing_style = v,
                                    _ => |s, v| s.prompt = v,
                                },
                                value,
                            );
                            let count = value.encode_utf16().count();
                            rsx! {
                                div { class: "prompt-field",
                                    div { class: "prompt-head",
                                        label { r#for: "prompt-{i}", "{t(label)}" }
                                        small { "{count} / 12000" }
                                        button {
                                            class: "link-btn",
                                            disabled: value == original,
                                            title: format!("{} · {}", t(label), if i == 2 { t("清空") } else { t("恢复默认") }),
                                            onclick: move |_| update(original.clone()),
                                            if i == 2 {
                                                "{t(\"清空\")}"
                                            } else {
                                                "{t(\"恢复默认\")}"
                                            }
                                        }
                                    }
                                    textarea {
                                        id: "prompt-{i}",
                                        maxlength: 12000,
                                        rows: 3,
                                        placeholder: t(placeholder),
                                        value: "{value}",
                                        oninput: move |e| update(e.value()),
                                    }
                                }
                            }
                        }
                    }
                    button {
                        class: "link-btn reset-role",
                        onclick: move |_| {
                            let bot = &registry.peek()[index];
                            prefs.write().ai_characters.remove(&bot.id);
                        },
                        "{t(\"恢复该角色的全部提示词\")}"
                    }
                }
            }
        }
    }
}
