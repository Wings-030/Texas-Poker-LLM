use super::*;
#[component]
pub(super) fn Logs() -> Element {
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
    let mut selected = use_signal(String::new);
    let mut confirm = use_signal(|| false);
    let refresh = move |clear: bool| {
        spawn(async move {
            selected.set(String::new());
            content.set(String::new());
            if clear {
                if let Err(e) = app.io().request(Api::ClearLogs).await {
                    content.set(e.message);
                    return;
                }
                confirm.set(false);
            }
            match app.io().request(Api::Logs).await {
                Ok(ApiReply::Logs(list)) => rows.set(list),
                Ok(_) => content.set(invalid.into()),
                Err(e) => content.set(e.message),
            }
        });
    };
    use_hook(move || refresh(false));
    rsx! {
        div { class: "ai-settings-panel",
            div { class: "log-toolbar",
                if PRIVATE {
                    h3 {
                        if en {
                            "Requests"
                        } else {
                            "请求记录"
                        }
                        small { "{rows.read().len()}" }
                    }
                } else {
                    h3 { "{t(\"调试与日志\")}" }
                }
                button { class: "link-btn", onclick: move |_| refresh(false), "{t(\"刷新列表\")}" }
                button {
                    class: "link-btn negative",
                    disabled: rows.read().is_empty(),
                    onclick: move |_| if confirm() { refresh(true) } else { confirm.set(true) },
                    if confirm() {
                        if en {
                            "Confirm deletion"
                        } else {
                            "确认清空"
                        }
                    } else {
                        "{t(\"清空日志\")}"
                    }
                }
            }
            if rows.read().is_empty() && content.read().is_empty() {
                div { class: "empty-logs",
                    if PRIVATE {
                        span { aria_hidden: "true", "♤" }
                    }
                    p { "{t(\"暂无 AI 请求日志\")}" }
                    if PRIVATE {
                        small {
                            if en {
                                "Connection tests and model decisions appear here."
                            } else {
                                "测试连接或使用大模型对局后，可在这里查看请求详情。"
                            }
                        }
                    }
                }
            }
            div { class: "log-feed",
                for r in rows() {
                    {
                        let id = r.id.clone();
                        let status = match (en, r.status.as_str()) {
                            (false, "success") => "成功",
                            (false, "failed") => "失败",
                            (false, "fallback") => "已回退",
                            (false, "cancelled") => "已取消",
                            (_, status) => status,
                        };
                        let name = if !en && r.character == "Connection Test" {
                            "连接测试"
                        } else {
                            tr(en, &r.character)
                        };
                        let timestamp = r.timestamp.replace('T', " ");
                        rsx! {
                            div { class: "log-entry",
                                button {
                                    aria_pressed: selected() == r.id,
                                    onclick: move |_| {
                                        let id = id.clone();
                                        selected.set(id.clone());
                                        content.set("…".into());
                                        let task = app.io().request(Api::Log(id.clone()));
                                        spawn(async move {
                                            let result = task.await;
                                            if *selected.peek() == id {
                                                content
                                                    .set(
                                                        match result {
                                                            Ok(ApiReply::Log(text)) => text,
                                                            Ok(_) => invalid.into(),
                                                            Err(e) => e.message,
                                                        },
                                                    )
                                            }
                                        });
                                    },
                                    "{name} · {r.model}"
                                    small {
                                        span { class: if r.status == "success" { "positive" } else { "negative" }, "{status}" }
                                        " · {r.duration_ms} ms · {timestamp}"
                                    }
                                }
                                button {
                                    class: "link-btn",
                                    onclick: move |_| {
                                        let task = app.io().request(Api::Download(r.id.clone()));
                                        spawn(async move {
                                            if let Err(e) = task.await {
                                                content.set(e.message)
                                            }
                                        });
                                    },
                                    "{t(\"下载 TXT\")}"
                                }
                            }
                        }
                    }
                }
            }
            if !content.read().is_empty() {
                pre { class: "log-output", "{content}" }
            } else if !rows.read().is_empty() {
                p { class: "muted", "{t(\"选择一条日志查看\")}" }
            }
        }
    }
}
