use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Operation {
    Load,
    Models,
    Test,
    Save,
}

#[derive(Default)]
pub(super) struct Draft {
    pub fields: Value,
    original: Value,
    pub busy: Option<Operation>,
    pub remove: bool,
    models: Vec<String>,
    message: String,
    failed: bool,
}

const NUMBERS: [(&str, &str, f64, f64); 7] = [
    ("temperature", "随机性 · Temperature", 0., 2.),
    ("topP", "采样范围 · Top P", 0., 1.),
    ("maxTokens", "最大输出 · Tokens", 1., 200000.),
    ("timeoutMs", "请求超时（毫秒）", 1000., 600000.),
    ("maxRetries", "最大重试次数", 0., 5.),
    ("retryDelayMs", "重试延迟（毫秒）", 0., 30000.),
    ("logRetentionDays", "日志保留天数", 1., 3650.),
];

impl Draft {
    fn load(&mut self, mut config: Value) {
        config["apiKey"] = json!("");
        for k in ["customHeaders", "customParameters"] {
            config[k] = json!(format!("{:#}", config[k]));
        }
        for (k, ..) in NUMBERS {
            config[k] = json!(if config[k].is_null() {
                String::new()
            } else {
                config[k].to_string()
            });
        }
        self.original = config.clone();
        self.fields = config;
    }
    fn edit(&mut self, key: &str, value: Value) {
        if key != "model" {
            self.models.clear();
        }
        if key == "apiBaseUrl" && self.fields[key] != value {
            self.fields["apiKey"] = json!("");
            for k in ["customHeaders", "customParameters"] {
                self.fields[k] = if value == self.original[key] {
                    self.original[k].clone()
                } else {
                    json!("{}")
                };
            }
        }
        self.message.clear();
        self.failed = false;
        self.fields[key] = value;
    }
    fn existing_key(&self) -> bool {
        self.fields["apiKeyConfigured"] == true
            && self.fields["apiBaseUrl"] == self.original["apiBaseUrl"]
    }
    fn patch(&self, op: Operation, en: bool) -> std::result::Result<Value, String> {
        let mut f = self.fields.clone();
        let t = |s: &'static str| tr(en, s).to_owned();
        let empty = |key: &str| f[key].as_str().unwrap_or_default().trim().is_empty();
        if empty("apiBaseUrl") {
            return Err(t("请填写 API 地址"));
        }
        if empty("apiKey") && !self.existing_key() {
            return Err(t("请填写 API 密钥"));
        }
        if op != Operation::Models && empty("model") {
            return Err(t("请选择或输入模型名称"));
        }
        for (key, title) in [
            ("customHeaders", "自定义请求头"),
            ("customParameters", "自定义参数"),
        ] {
            let text = f[key].as_str().unwrap_or_default().trim();
            let parsed: Value = if text.is_empty() {
                json!({})
            } else {
                serde_json::from_str(text).unwrap_or_default()
            };
            if !parsed.is_object() {
                return Err(format!("{} · {}", t(title), t("请输入有效的 JSON 对象")));
            }
            f[key] = parsed;
        }
        for (key, label, min, max) in NUMBERS {
            let text = f[key].as_str().unwrap_or_default();
            let decimal = matches!(key, "temperature" | "topP");
            f[key] = if text.is_empty() && (decimal || key == "maxTokens") {
                Value::Null
            } else if let Some(n) = text
                .parse::<f64>()
                .ok()
                .filter(|n| (min..=max).contains(n) && (decimal || n.fract() == 0.))
            {
                if decimal {
                    json!(n)
                } else {
                    json!(n as u64)
                }
            } else {
                return Err(format!("{} · {min} – {max}", t(label)));
            };
        }
        let map = f.as_object_mut().unwrap();
        map.remove("apiKeyConfigured");
        map.remove("apiKeyPreview");
        Ok(f)
    }
}

fn explain(e: &poker_protocol::BackendError, en: bool) -> String {
    let message = match e.kind.as_str() {
        "INVALID_API_KEY" => "密钥无效或无访问权限",
        "CONFIG_MISSING" => "请检查密钥和模型名称",
        "INVALID_BASE_URL" => "请检查 API 地址",
        "BLOCKED_API_ADDRESS" => "服务器不允许访问该地址",
        "MODEL_NOT_FOUND" => "找不到模型或接口，请检查地址和模型名称",
        "INSUFFICIENT_QUOTA" => "账户额度不足",
        "REQUEST_TIMEOUT" => "请求超时，请检查网络或调高超时时间",
        "RATE_LIMITED" => "请求过于频繁，请稍后重试",
        "DNS_ERROR" | "CONNECTION_REFUSED" | "NETWORK_ERROR" => "无法连接，请检查地址与网络",
        "INVALID_RESPONSE" => "服务返回的数据格式不兼容",
        "INVALID_CONFIG" => "请检查高级参数格式",
        _ => return e.message.clone(),
    };
    tr(en, message).into()
}

pub(super) fn submit(
    mut app: Room,
    mut api: Signal<Draft>,
    prefs: Signal<Preferences>,
    mut tab: Signal<Tab>,
    op: Operation,
) {
    if api.peek().busy.is_some() {
        return;
    }
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let request = {
        let d = api.peek();
        match op {
            Operation::Load => Ok(Api::Config),
            Operation::Save if d.remove => Ok(Api::ClearConfig),
            Operation::Save if d.fields == d.original => {
                app.send(Command::Settings(prefs()));
                app.modal.set(None);
                return;
            }
            Operation::Save => d.patch(op, en).map(Api::Update),
            Operation::Models => d.patch(op, en).map(Api::Models),
            Operation::Test => d.patch(op, en).map(Api::Test),
        }
    };
    let mut fail = move |message: String| {
        tab.set(Tab::Api);
        let mut d = api.write();
        d.message = message;
        d.failed = true;
    };
    let request = match request {
        Ok(r) => r,
        Err(e) => {
            fail(e);
            return;
        }
    };
    api.write().busy = Some(op);
    spawn(async move {
        let start = app.io().now();
        let result = app.io().request(request).await;
        api.write().busy = None;
        match result {
            Err(e) => {
                let mut message = explain(&e, en);
                if op == Operation::Models {
                    message += t("。也可以手动输入模型名称。")
                }
                fail(message)
            }
            Ok(v) => {
                let mut d = api.write();
                d.failed = false;
                d.message.clear();
                match (op, v) {
                    (Operation::Load, ApiReply::Config(config)) => d.load(json!(config)),
                    (Operation::Models, ApiReply::Models(models)) => {
                        d.models = models;
                        d.message = t("已获取 {count} 个模型。")
                            .replace("{count}", &d.models.len().to_string())
                    }
                    (Operation::Test, ApiReply::Test { .. }) => {
                        d.message = format!(
                            "✓ {} · {} ms",
                            t("连接成功"),
                            app.io().now().saturating_sub(start)
                        )
                    }
                    (Operation::Save, ApiReply::Config(_)) => {
                        app.send(Command::Settings(prefs()));
                        app.modal.set(None)
                    }
                    _ => {
                        drop(d);
                        fail(t("服务返回的数据格式不兼容").into())
                    }
                }
            }
        }
    });
}

#[component]
pub(super) fn Connection(
    mut api: Signal<Draft>,
    prefs: Signal<Preferences>,
    tab: Signal<Tab>,
) -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let d = api.read();
    let f = &d.fields;
    let run = move |op| submit(app, api, prefs, tab, op);
    let key_hint = if d.existing_key() {
        format!(
            "{} · {}",
            f["apiKeyPreview"].as_str().unwrap_or(""),
            t("留空保留原密钥")
        )
    } else {
        t("输入 API Key").into()
    };
    let status = match d.busy {
        Some(Operation::Load) => t("读取配置中…"),
        Some(Operation::Models) => t("获取模型中…"),
        Some(Operation::Test) => t("测试连接中…"),
        Some(Operation::Save) => t("正在保存…"),
        None if d.message.is_empty() => t("尚未测试"),
        None => &d.message,
    };
    rsx! {
        div { class: "api-head",
            h3 { "{t(\"OpenAI 兼容接口\")}" }
            span {
                role: "status",
                class: if d.failed { "negative" } else if status.starts_with('✓') { "positive" } else { "" },
                "{status}"
            }
        }
        if f.is_null() {
            if d.busy.is_none() {
                button { class: "plain", onclick: move |_| run(Operation::Load), "{t(\"重试\")}" }
            }
        } else if d.remove {
            button { class: "plain", onclick: move |_| api.write().remove = false,
                "{t(\"撤销清除\")}"
            }
        } else {
            fieldset { class: "connection", disabled: d.busy.is_some(),
                div { class: "pair",
                    label {
                        if en {
                            "API Base URL"
                        } else {
                            "接口地址 · Base URL"
                        }
                        input {
                            id: "field-apiBaseUrl",
                            placeholder: "https://api.example.com/v1",
                            value: f["apiBaseUrl"].as_str().unwrap_or_default(),
                            oninput: move |e| api.write().edit("apiBaseUrl", json!(e.value())),
                        }
                    }
                    label {
                        if en {
                            "API Key"
                        } else {
                            "密钥 · API Key"
                        }
                        input {
                            id: "field-apiKey",
                            r#type: "password",
                            autocomplete: "new-password",
                            placeholder: key_hint,
                            value: f["apiKey"].as_str().unwrap_or_default(),
                            oninput: move |e| api.write().edit("apiKey", json!(e.value())),
                        }
                    }
                }
                if f["apiBaseUrl"] != d.original["apiBaseUrl"]
                    && d.original["apiKeyConfigured"] == true
                {
                    small { "{t(\"更换地址后，请重新填写密钥和自定义参数。\")}" }
                }
                div { class: "model-select",
                    label {
                        "{t(\"模型名称\")}"
                        input {
                            id: "field-model",
                            list: "provider-models",
                            autocomplete: "off",
                            placeholder: t("搜索或手动输入模型名称"),
                            value: f["model"].as_str().unwrap_or_default(),
                            oninput: move |e| api.write().edit("model", json!(e.value())),
                        }
                    }
                    datalist { id: "provider-models",
                        for model in &d.models {
                            option { value: "{model}" }
                        }
                    }
                    button {
                        class: "plain",
                        onclick: move |_| run(Operation::Models),
                        "{t(\"获取模型列表\")}"
                    }
                }
                div { class: "test-line",
                    button {
                        class: "plain",
                        onclick: move |_| run(Operation::Test),
                        "{t(\"测试连接\")}"
                    }
                    small {
                        "{t(\"测试可能产生费用。配置仅保存在服务器内存中，重启后失效。\")}"
                    }
                }
                for (index, (title, numbers)) in [
                    ("模型参数", &NUMBERS[..3]),
                    ("网络与重试", &NUMBERS[3..6]),
                    ("自定义请求", &NUMBERS[..0]),
                    ("日志设置", &NUMBERS[6..]),
                ]
                    .into_iter()
                    .enumerate()
                {
                    details {
                        summary {
                            span { "{t(title)}" }
                            if PRIVATE {
                                small {
                                    match index {
                                        0 => {
                                            if en {
                                                "Sampling, tokens and streaming"
                                            } else {
                                                "采样、输出长度与流式响应"
                                            }
                                        }
                                        1 => if en { "Timeout and retry policy" } else { "超时时间与重试间隔" }
                                        2 => if en { "Headers and JSON parameters" } else { "请求头与 JSON 参数" }
                                        _ => {
                                            if en {
                                                "Retention and prompt logging"
                                            } else {
                                                "保留天数与提示词记录"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        div { class: "advanced",
                            for (key, label, min, max) in numbers.iter().copied() {
                                label {
                                    "{t(label)}"
                                    input {
                                        r#type: "number",
                                        min: "{min}",
                                        max: "{max}",
                                        step: if matches!(key, "topP" | "temperature") { "any" } else { "1" },
                                        placeholder: "{min} – {max}",
                                        value: f[key].as_str().unwrap_or_default(),
                                        oninput: move |e| api.write().edit(key, json!(e.value())),
                                    }
                                }
                            }
                            if index == 0 {
                                label {
                                    "{t(\"推理强度\")}"
                                    input {
                                        placeholder: "low / medium / high",
                                        value: f["reasoningEffort"].as_str().unwrap_or_default(),
                                        oninput: move |e| api.write().edit("reasoningEffort", json!(e.value())),
                                    }
                                }
                            }
                            if index == 2 {
                                for (key, label) in [("customHeaders", "自定义请求头"), ("customParameters", "自定义参数")] {
                                    label {
                                        "{t(label)} · JSON"
                                        textarea {
                                            rows: 4,
                                            value: f[key].as_str().unwrap_or_default(),
                                            oninput: move |e| api.write().edit(key, json!(e.value())),
                                        }
                                    }
                                }
                            }
                            for (group, key, label) in [(0, "stream", "流式输出"), (3, "detailedLogging", "记录完整提示词")] {
                                if group == index {
                                    label { class: "pref-line",
                                        "{t(label)}"
                                        input {
                                            r#type: "checkbox",
                                            checked: f[key] == true,
                                            onchange: move |e| api.write().edit(key, json!(e.checked())),
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if d.original["apiKeyConfigured"] == true || d.original["apiBaseUrl"] != "" {
                    button {
                        class: "link-btn negative",
                        onclick: move |_| api.write().remove = true,
                        "{t(\"清除配置\")}"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draft() -> Draft {
        let mut d = Draft::default();
        let mut c = poker_protocol::BackendConfigInput::default();
        c.settings.api_base_url = "https://example.com/v1".into();
        c.api_key = Some("mock-credential-1234".into());
        c.settings
            .custom_headers
            .insert("Authorization".into(), json!("secret"));
        d.load(json!(c.public()));
        d
    }
    #[test]
    fn api_form_round_trip() {
        let mut d = draft();
        let patch = d.patch(Operation::Models, false).unwrap();
        assert_eq!(patch["customHeaders"]["Authorization"], "[REDACTED]");
        assert_eq!(patch["apiKey"], "");
        assert!(d.patch(Operation::Test, false).is_err());
        d.edit("model", json!("mock-normal"));
        d.edit("maxRetries", json!("0"));
        d.edit("temperature", json!(""));
        let saved = d.patch(Operation::Save, false).unwrap();
        assert_eq!(saved["maxRetries"], 0);
        assert!(saved["temperature"].is_null());
        d.edit("customHeaders", json!("invalid"));
        assert!(d.patch(Operation::Test, false).is_err());
    }
    #[test]
    fn change_endpoint_invalidates_key_and_test() {
        let mut d = draft();
        d.models.push("old".into());
        d.message = "connected".into();
        d.edit("apiBaseUrl", json!("https://other.example"));
        assert!(d.models.is_empty() && d.message.is_empty());
        assert!(d.patch(Operation::Models, false).is_err());
        d.edit("apiKey", json!("new"));
        assert_eq!(
            d.patch(Operation::Models, false).unwrap()["customHeaders"],
            json!({})
        );
    }
}
