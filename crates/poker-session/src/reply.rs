use super::{Api, ApiResult};
use poker_protocol::{BackendError, ChatResponse, HealthResponse, LogSummary, PublicConfig};
use serde::de::DeserializeOwned;
use serde_json::Value;

pub enum ApiReply {
    Config(Box<PublicConfig>),
    Models(Vec<String>),
    Logs(Vec<LogSummary>),
    Log(String),
    Test { model: String, log_file: String },
    Health(HealthResponse),
    Chat(ChatResponse),
    Acknowledged(bool),
}
fn malformed() -> Box<BackendError> {
    Box::new(BackendError {
        kind: "INVALID_RESPONSE".into(),
        message: "Invalid backend response".into(),
        ..Default::default()
    })
}
fn decode<T: DeserializeOwned>(v: Value) -> ApiResult<T> {
    serde_json::from_value(v).map_err(|_| malformed())
}
impl Api {
    /// Called at the transport boundary. Missing fields must not look like empty lists.
    pub fn decode_reply(&self, mut response: Value) -> ApiResult<ApiReply> {
        let ok = response
            .get("ok")
            .and_then(Value::as_bool)
            .ok_or_else(malformed)?;
        if !ok && !matches!(self, Self::Cancel(_)) {
            return Err(malformed());
        }
        Ok(match self {
            Self::Config | Self::Update(_) | Self::ClearConfig => {
                let cfg = response["config"].take();
                // Settings defaults are for partial inputs. A public response must be complete.
                for key in [
                    "apiBaseUrl",
                    "model",
                    "customHeaders",
                    "customParameters",
                    "stream",
                    "timeoutMs",
                ] {
                    if cfg.get(key).is_none() {
                        return Err(malformed());
                    }
                }
                ApiReply::Config(decode(cfg)?)
            }
            Self::Models(_) => ApiReply::Models(decode(response["models"].take())?),
            Self::Logs => ApiReply::Logs(decode(response["logs"].take())?),
            Self::Log(_) | Self::Download(_) => ApiReply::Log(decode(response["content"].take())?),
            Self::Test(_) => ApiReply::Test {
                model: decode(response["model"].take())?,
                log_file: decode(response["logFile"].take())?,
            },
            Self::Health => ApiReply::Health(decode(response)?),
            Self::Chat(_) => ApiReply::Chat(decode(response)?),
            Self::Cancel(_) | Self::Stale(_) | Self::ClearLogs => ApiReply::Acknowledged(ok),
        })
    }
}

#[test]
fn empty_lists_are_valid_but_missing_or_invalid_fields_fail() {
    use serde_json::json;
    assert!(
        matches!(Api::Logs.decode_reply(json!({"ok":true,"logs":[]})),Ok(ApiReply::Logs(rows)) if rows.is_empty())
    );
    assert!(
        matches!(Api::Models(json!({})).decode_reply(json!({"ok":true,"models":[]})),Ok(ApiReply::Models(rows)) if rows.is_empty())
    );
    for api in [
        Api::Config,
        Api::Models(json!({})),
        Api::Logs,
        Api::Log("id".into()),
        Api::Test(json!({})),
    ] {
        for body in [
            json!(null),
            json!({"ok":true}),
            json!({"ok":true,"models":[42],"config":{},"logs":[{}],"content":32,"model":true}),
        ] {
            assert!(api.decode_reply(body).is_err());
        }
    }
}
