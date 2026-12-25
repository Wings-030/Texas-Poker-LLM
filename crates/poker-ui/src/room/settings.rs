use super::*;
pub(super) fn roles(prompts: bool) -> Element {
    let app = room();
    let prefs = app.prefs();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    rsx! {
        div { class: "ai-character-settings",
            div { class: "character-ai-list",
                for bot in characters().unwrap() {
                    {
                        let setting = prefs
                            .ai_characters
                            .get(&bot.id)
                            .cloned()
                            .unwrap_or_else(|| bot.settings());
                        let id = bot.id.clone();
                        let default_setting = bot.settings();
                        let change = move |field: usize, value: String| {
                            app.update(|p| {
                                let v = p
                                    .ai_characters
                                    .entry(id.clone())
                                    .or_insert_with(|| default_setting.clone());
                                match field {
                                    0 => v.use_model = !v.use_model,
                                    1 => v.personality = value,
                                    2 => v.playing_style = value,
                                    _ => v.prompt = value,
                                }
                            })
                        };
                        let switch = change.clone();
                        let name = tr(en, &bot.name).to_owned();
                        rsx! {
                            article { class: if setting.use_model { "character-ai-card model-enabled" } else { "character-ai-card" },
                                div { class: "character-ai-heading",
                                    {avatar(&bot.code, "ai-avatar")}
                                    strong { "{name}" }
                                    label {
                                        input {
                                            r#type: "checkbox",
                                            checked: setting.use_model,
                                            onchange: move |_| switch(0, String::new()),
                                        }
                                        if en {
                                            "Use model"
                                        } else {
                                            "使用模型"
                                        }
                                    }
                                }
                                for (field, label, value) in [
                                    (1, "性格", setting.personality),
                                    (2, "打法", setting.playing_style),
                                    (3, "附加提示词", setting.prompt),
                                ]
                                {
                                    if prompts == (field != 3) {
                                        {
                                            let update = change.clone();
                                            rsx! {
                                                label {
                                                    span { "{t(label)}" }
                                                    textarea {
                                                        maxlength: 12000,
                                                        value: "{value}",
                                                        oninput: move |e| update(field, e.value()),
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
#[component]
fn General() -> Element {
    let app = room();
    let p = app.prefs();
    let en = app.en();
    rsx! {
        div { class: "setting-grid",
            for (idx, zh, eng, value) in [
                (0, "音效", "Audio", p.sound),
                (1, "动画", "Animations", p.animation),
                (2, "自动下一手", "Auto next hand", p.auto_next_hand),
                (3, "显示提示", "Hints", p.show_hints),
                (4, "显示牌型", "Hand names", p.show_hand_name),
                (5, "新手辅助", "Beginner help", p.beginner_help),
                (6, "简约牌面", "Minimal cards", p.card_style == "minimal"),
            ]
            {
                label { class: "toggle-row",
                    strong {
                        if en {
                            "{eng}"
                        } else {
                            "{zh}"
                        }
                    }
                    input {
                        r#type: "checkbox",
                        checked: value,
                        onchange: move |_| {
                            app.update(|p| match idx {
                                0 => p.sound = !value,
                                1 => p.animation = !value,
                                2 => p.auto_next_hand = !value,
                                3 => p.show_hints = !value,
                                4 => p.show_hand_name = !value,
                                5 => p.beginner_help = !value,
                                _ => p.card_style = if value { "classic" } else { "minimal" }.into(),
                            });
                            if idx == 0 && !value {
                                app.io().sound(Cue::Win)
                            }
                        },
                    }
                }
            }
            label { class: "toggle-row",
                "{tr(en,\"游戏速度\")}"
                select {
                    onchange: move |e| {
                        app
                            .update(|p| {
                                p.speed = match e.value().as_str() {
                                    "fast" => GameSpeed::Fast,
                                    "instant" => GameSpeed::Instant,
                                    _ => GameSpeed::Normal,
                                };
                            })
                    },
                    for (id, name, s) in [
                        ("normal", "正常", GameSpeed::Normal),
                        ("fast", "快速", GameSpeed::Fast),
                        ("instant", "即时", GameSpeed::Instant),
                    ]
                    {
                        option { value: id, selected: s == p.speed, "{tr(en,name)}" }
                    }
                }
            }
        }
    }
}
#[component]
fn Logs() -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let invalid = if en {
        "Invalid log response"
    } else {
        "日志响应格式错误"
    };
    let mut rows = use_signal(Vec::<poker_protocol::LogSummary>::new);
    let mut content = use_signal(String::new);
    let mut confirm = use_signal(|| false);
    let refresh = move |clear: bool| {
        spawn(async move {
            if clear {
                if let Err(e) = app.io().request(Api::ClearLogs).await {
                    content.set(e.message);
                    return;
                }
                content.set(String::new());
                confirm.set(false);
            }
            match app.io().request(Api::Logs).await {
                Ok(ApiReply::Logs(list)) => {
                    rows.set(list);
                    content.set(String::new())
                }
                Ok(_) => content.set(invalid.into()),
                Err(e) => content.set(e.message),
            }
        });
    };
    use_hook(move || refresh(false));
    rsx! {
        div { class: "ai-settings-panel",
            div { class: "settings-actions",
                button { onclick: move |_| refresh(false), "{t(\"刷新列表\")}" }
                button {
                    class: "danger",
                    onclick: move |_| if confirm() { refresh(true) } else { confirm.set(true) },
                    if confirm() {
                        "CLEAR"
                    } else {
                        "{t(\"清空日志\")}"
                    }
                }
            }
            if rows.read().is_empty() && content.read().is_empty() {
                p { "{t(\"暂无 AI 请求日志\")}" }
            }
            for r in rows() {
                {
                    let id = r.id.clone();
                    rsx! {
                        div { class: "settings-actions",
                            button {
                                onclick: move |_| {
                                    let task = app.io().request(Api::Log(id.clone()));
                                    spawn(async move {
                                        content
                                            .set(
                                                match task.await {
                                                    Ok(ApiReply::Log(text)) => text,
                                                    Ok(_) => invalid.into(),
                                                    Err(e) => e.message,
                                                },
                                            )
                                    });
                                },
                                "{r.timestamp} · {r.character} · {r.model} · {r.status}"
                            }
                            button {
                                onclick: move |_| {
                                    let task = app.io().request(Api::Download(r.id.clone()));
                                    spawn(async move {
                                        if let Err(e) = task.await {
                                            content.set(e.message)
                                        }
                                    });
                                },
                                "{t(\"下载\")}"
                            }
                        }
                    }
                }
            }
            pre { style: "white-space:pre-wrap;overflow-wrap:anywhere;", "{content}" }
        }
    }
}
fn form(v: &poker_protocol::PublicConfig) -> Value {
    let mut next = json!(v);
    next["apiKey"] = json!("");
    for k in ["customHeaders", "customParameters"] {
        next[k] = json!(next[k].to_string())
    }
    next
}
fn patch(mut f: Value) -> Option<Value> {
    if !f.is_object() {
        return None;
    }
    for k in ["customHeaders", "customParameters"] {
        let parsed: Value = serde_json::from_str(f[k].as_str()?).ok()?;
        if !parsed.is_object() {
            return None;
        }
        f[k] = parsed
    }
    Some(f)
}
#[test]
fn api_form_round_trip() {
    let data = json!({"config":{"customHeaders":{"Authorization":"[REDACTED]"},"customParameters":{"seed":5},"model":"mock"}});
    let mut data = data["config"].clone();
    data["apiKeyConfigured"] = json!(true);
    data["apiKeyPreview"] = json!("***");
    let mut f = form(&serde_json::from_value(data).unwrap());
    assert_eq!(
        patch(f.clone()).unwrap()["customHeaders"]["Authorization"],
        "[REDACTED]"
    );
    f["customHeaders"] = json!("invalid");
    assert!(patch(f).is_none());
}

#[component]
pub fn SettingsModal() -> Element {
    let mut app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let mut tab = use_signal(|| 0);
    let mut draft = use_signal(|| Value::Null);
    let mut message = use_signal(String::new);
    let mut models = use_signal(Vec::<String>::new);
    let mut busy = use_signal(|| false);
    let mut submit = move |action: usize| {
        if busy() {
            return;
        }
        busy.set(true);
        spawn(async move {
            let run = async {
                let op = match action {
                    0 => Api::Config,
                    4 => Api::ClearConfig,
                    _ => Api::Update(patch(draft()).ok_or_else(|| "Invalid JSON".to_owned())?),
                };
                let ApiReply::Config(saved) = app.io().request(op).await.map_err(|e| e.message)?
                else {
                    return Err("Invalid configuration response".into());
                };
                draft.set(form(&saved));
                if action == 2 {
                    let v = app.io().request(Api::Models).await.map_err(|e| e.message)?;
                    let ApiReply::Models(list) = v else {
                        return Err("Invalid model response".into());
                    };
                    models.set(list);
                    message.set(
                        t("已获取 {count} 个模型。")
                            .replace("{count}", &models.read().len().to_string()),
                    );
                } else if action == 3 {
                    let v = app.io().request(Api::Test).await.map_err(|e| e.message)?;
                    let ApiReply::Test { model, log_file } = v else {
                        return Err("Invalid test response".into());
                    };
                    message.set(format!("✓ {model} · {log_file}"));
                } else if action == 5 {
                    app.modal.set(false)
                } else {
                    message.set(
                        if action == 0 {
                            t("AI 服务已连接")
                        } else if en {
                            "Saved"
                        } else {
                            "已保存"
                        }
                        .into(),
                    )
                }
                Ok::<(), String>(())
            }
            .await;
            if let Err(e) = run {
                message.set(e)
            }
            busy.set(false)
        });
    };
    let f = draft();
    rsx! {
        div { class: "modal-backdrop", onkeydown:move |e|if e.key()==Key::Escape{app.modal.set(false)}, onclick: move |_| app.modal.set(false),
            section {
                class: "modal settings-modal",
                role: "dialog", aria_modal:"true", aria_label:t("偏好设置"),
                onclick: move |e| e.stop_propagation(),
                div { class: "modal-header",
                    h2 { "{t(\"偏好设置\")}" }
                    button {class:"icon-button",aria_label:if en {"Close"}else{"关闭"},onmounted:move|e|async move{let _=e.set_focus(true).await;}, onclick: move |_| app.modal.set(false), "×" }
                }
                div { class: "settings-tabs", role: "tablist",
                    for (i, label) in [
                        "牌桌设置",
                        "角色 AI",
                        "默认提示词",
                        "AI API 设置",
                        "AI 调试与日志",
                    ]
                        .into_iter()
                        .enumerate()
                    {
                        button {
                            role: "tab",aria_selected:"{i==tab()}",
                            class: if i == tab() { "active" } else { "" },
                            onclick: move |_| {
                                tab.set(i);
                                if i == 3 && draft().is_null() {
                                    submit(0)
                                }
                            },
                            "{t(label)}"
                        }
                    }
                }
                match tab() {
                    0 => rsx! {
                        General {}
                    },
                    1 => roles(false),
                    2 => roles(true),
                    4 => rsx! {
                        Logs {}
                    },
                    _ => rsx! {
                        div { class: "ai-settings-panel",
                            div { class: "api-status-card",
                                strong { "{t(\"使用您自己的 API\")}" }
                                span { "{message}" }
                            }
                            if !f.is_null() {
                                div { class: "api-form-grid",
                                    for (key, label) in [
                                        ("apiBaseUrl", "API Base URL"),
                                        ("apiKey", "API Key"),
                                        ("model", "模型名称"),
                                        ("reasoningEffort", "reasoning_effort"),
                                        ("customHeaders", "Custom Headers"),
                                        ("customParameters", "Custom Parameters"),
                                    ]
                                    {
                                        label {
                                            span { "{t(label)}" }
                                            input {
                                                id: "field-{key}",
                                                r#type: if key == "apiKey" { "password" } else { "text" },
                                                placeholder: if key == "apiKey" { f["apiKeyPreview"].as_str().unwrap_or_default() } else { "" },
                                                value: f[key].as_str().unwrap_or_default(),
                                                oninput: move |e| draft.write()[key] = json!(e.value()),
                                            }
                                        }
                                    }
                                    if !models.read().is_empty() {
                                        select { onchange: move |e| draft.write()["model"] = json!(e.value()),
                                            option { value: "", "—" }
                                            for name in models() {
                                                option { value: "{name}", "{name}" }
                                            }
                                        }
                                    }
                                    for k in [
                                        "timeoutMs",
                                        "maxRetries",
                                        "retryDelayMs",
                                        "temperature",
                                        "topP",
                                        "maxTokens",
                                        "logRetentionDays",
                                    ]
                                    {
                                        label {
                                            span { "{k}" }
                                            input {
                                                r#type: "number",
                                                step: "any",
                                                value: if f[k].is_null() { String::new() } else { f[k].to_string() },
                                                onchange: move |e| draft.write()[k] = serde_json::from_str(&e.value()).unwrap_or(Value::Null),
                                            }
                                        }
                                    }
                                    for k in ["stream", "detailedLogging", "rawStreamLogging"] {
                                        label { class: "toggle-row",
                                            "{k}"
                                            input {
                                                r#type: "checkbox",
                                                checked: f[k] == true,
                                                onchange: move |e| draft.write()[k] = json!(e.checked()),
                                            }
                                        }
                                    }
                                }
                                div { class: "settings-actions",
                                    for (i, label) in [
                                        (2, "获取模型列表"),
                                        (3, "测试连接"),
                                        (1, "保存配置"),
                                        (4, "清除配置"),
                                    ]
                                    {
                                        button { disabled: busy(), onclick: move |_| submit(i), "{t(label)}" }
                                    }
                                }
                            }
                        }
                    },
                }
                button {
                    class: "primary wide settings-close",
                    disabled: busy(),
                    onclick: move |_| if tab() == 3 { submit(5) } else { app.modal.set(false) },
                    "{t(\"保存并关闭\")}"
                }
            }
        }
    }
}
