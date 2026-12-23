use super::*;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub api_base_url: String,
    pub model: String,
    pub stream: bool,
    pub timeout_ms: u64,
    pub max_retries: u32,
    pub retry_delay_ms: u64,
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub max_tokens: Option<u32>,
    pub reasoning_effort: String,
    pub custom_headers: Object,
    pub custom_parameters: Object,
    pub log_retention_days: u32,
    pub detailed_logging: bool,
    pub raw_stream_logging: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            api_base_url: String::new(),
            model: String::new(),
            stream: true,
            timeout_ms: 120000,
            max_retries: 2,
            retry_delay_ms: 1500,
            temperature: Some(0.7),
            top_p: Some(1.),
            max_tokens: Some(1200),
            reasoning_effort: String::new(),
            custom_headers: Object::new(),
            custom_parameters: Object::new(),
            log_retention_days: 30,
            detailed_logging: true,
            raw_stream_logging: true,
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackendConfigInput {
    #[serde(flatten)]
    pub settings: Settings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clear_api_key: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicConfig {
    #[serde(flatten)]
    pub settings: Settings,
    pub api_key_configured: bool,
    pub api_key_preview: String,
}
pub const REDACTED: &str = "[REDACTED]";
pub fn sensitive(field: &str) -> bool {
    let name: String = field
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    name != "maxtokens"
        && [
            "authorization",
            "apikey",
            "token",
            "cookie",
            "password",
            "secret",
            "credential",
        ]
        .iter()
        .any(|k| name.contains(k))
}

pub fn redact(value: &mut Value, key: &str) {
    match value {
        Value::Array(items) => {
            for item in items {
                redact(item, key)
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                if sensitive(k) {
                    *v = Value::from(REDACTED)
                } else {
                    redact(v, key)
                }
            }
        }
        Value::String(text) if !key.is_empty() => *text = text.replace(key, REDACTED),
        _ => {}
    }
}
impl BackendConfigInput {
    pub fn public(&self) -> PublicConfig {
        let key = self.api_key.as_deref().unwrap_or_default();
        let mut fields = serde_json::to_value(&self.settings).expect("serializable settings");
        redact(&mut fields, key);
        let preview = match key.chars().count() {
            0 => String::new(),
            1..=8 => "****".into(),
            n => format!("****{}", key.chars().skip(n - 4).collect::<String>()),
        };
        PublicConfig {
            settings: serde_json::from_value(fields).expect("settings shape"),
            api_key_configured: !key.is_empty(),
            api_key_preview: preview,
        }
    }
}
