//! Native-only provider services. No visitor credentials are persisted.
use poker_protocol::*;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
pub use tokio_util::sync::CancellationToken;
mod decisions;
pub use decisions::*;
pub type Result<T> = std::result::Result<T, Box<BackendError>>;
pub fn error(kind: &str, status: u16) -> Box<BackendError> {
    Box::new(BackendError {
        kind: kind.into(),
        message: kind.replace('_', " "),
        http_status: Some(status),
        timed_out: kind == "REQUEST_TIMEOUT",
        cancelled: kind == "REQUEST_CANCELLED",
        ..Default::default()
    })
}

#[derive(Clone, Default)]
pub struct Configs(Arc<Mutex<HashMap<String, BackendConfigInput>>>);
fn preserve(input: &mut Value, old: &Value) {
    match input {
        Value::Object(map) => {
            for (k, v) in map {
                preserve(v, &old[k])
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter_mut().enumerate() {
                preserve(v, &old[i])
            }
        }
        Value::String(s) if s == REDACTED => *input = old.clone(),
        _ => {}
    }
}
impl Configs {
    pub fn read(&self, scope: &str) -> BackendConfigInput {
        self.0
            .lock()
            .unwrap()
            .get(scope)
            .cloned()
            .unwrap_or_default()
    }
    pub fn clear(&self, scope: &str) {
        self.0.lock().unwrap().remove(scope);
    }
    pub fn update(&self, scope: &str, patch: Value) -> Result<PublicConfig> {
        let mut store = self.0.lock().unwrap();
        let old = store.get(scope).cloned().unwrap_or_default();
        let config = Self::merge(old, patch)?;
        let public = config.public();
        store.insert(scope.to_owned(), config);
        Ok(public)
    }
    pub fn preview(&self, scope: &str, patch: Value) -> Result<BackendConfigInput> {
        Self::merge(self.read(scope), patch)
    }
    fn merge(mut old: BackendConfigInput, patch: Value) -> Result<BackendConfigInput> {
        // Redacted values and blank keys may only refer to the same endpoint.
        if patch["apiBaseUrl"].as_str().is_some_and(|url| {
            url.trim().trim_end_matches('/') != old.settings.api_base_url.trim_end_matches('/')
        }) {
            old.api_key = None;
            old.settings.custom_headers.clear();
            old.settings.custom_parameters.clear();
        }
        let mut merged = json!(old);
        for (k, v) in patch
            .as_object()
            .ok_or_else(|| error("INVALID_CONFIG", 400))?
        {
            if k == "apiKey" && v.as_str().is_none_or(|s| s.trim().is_empty()) {
                continue;
            }
            let mut value = v.clone();
            preserve(&mut value, &merged[k]);
            merged[k] = value;
        }
        let mut config: BackendConfigInput =
            serde_json::from_value(merged).map_err(|_| error("INVALID_CONFIG", 400))?;
        config.api_key = if config.clear_api_key {
            None
        } else {
            config.api_key.map(|s| s.trim().to_owned())
        };
        config.clear_api_key = false;
        let s = &mut config.settings;
        s.api_base_url = s.api_base_url.trim().into();
        s.model = s.model.trim().into();
        s.max_retries = s.max_retries.min(5);
        s.timeout_ms = s.timeout_ms.clamp(1000, 600000);
        s.retry_delay_ms = s.retry_delay_ms.min(30000);
        s.log_retention_days = s.log_retention_days.clamp(1, 3650);
        s.temperature = s.temperature.map(|n| n.clamp(0., 2.));
        s.top_p = s.top_p.map(|n| n.clamp(0., 1.));
        s.max_tokens = s.max_tokens.map(|n| n.clamp(1, 200000));
        Ok(config)
    }
}

type Request = (String, String);
type Seat = (String, String, String);
#[derive(Default)]
struct Index {
    seats: std::collections::HashSet<Seat>,
    active: HashMap<Request, CancellationToken>,
}
#[derive(Clone, Default)]
pub struct Coordinator(Arc<Mutex<Index>>);
pub struct Guard {
    owner: Coordinator,
    seat: Seat,
    request: Request,
    pub token: CancellationToken,
}
impl Drop for Guard {
    fn drop(&mut self) {
        self.token.cancel();
        let mut index = self.owner.0.lock().unwrap();
        index.seats.remove(&self.seat);
        index.active.remove(&self.request);
    }
}
impl Coordinator {
    pub fn begin(&self, scope: &str, id: &Identity) -> Result<Guard> {
        if [
            &id.game_id,
            &id.hand_id,
            &id.turn_id,
            &id.character_id,
            &id.request_id,
        ]
        .iter()
        .any(|v| v.trim().is_empty())
        {
            return Err(error("INVALID_RESPONSE", 400));
        }
        let mut index = self.0.lock().unwrap();
        let seat = (scope.into(), id.game_id.clone(), id.character_id.clone());
        let request = (scope.into(), id.request_id.clone());
        if index.active.contains_key(&request) || !index.seats.insert(seat.clone()) {
            return Err(error("CONCURRENT_REQUEST", 409));
        }
        let token = CancellationToken::new();
        index.active.insert(request.clone(), token.clone());
        Ok(Guard {
            owner: self.clone(),
            seat,
            request,
            token,
        })
    }
    pub fn cancel(&self, scope: &str, id: &str) -> bool {
        let token = self
            .0
            .lock()
            .unwrap()
            .active
            .get(&(scope.into(), id.into()))
            .cloned();
        if let Some(t) = token {
            t.cancel();
            true
        } else {
            false
        }
    }
}
mod provider;
pub use provider::*;
mod stream;
pub use stream::Completion;
mod logs;
pub use logs::*;
mod service;
#[cfg(test)]
mod tests {
    use super::*;
    use poker_core::ActionType::*;
    #[test]
    fn config_and_coordinator() {
        let c = Configs::default();
        let v=c.update("a",json!({"apiKey":"test-secret","customHeaders":{"Authorization":"auth"},"maxRetries":99})).unwrap();
        assert_eq!(v.settings.max_retries, 5);
        assert_eq!(v.settings.custom_headers["Authorization"], REDACTED);
        c.update(
            "a",
            json!({"apiKey":"","customHeaders":v.settings.custom_headers}),
        )
        .unwrap();
        assert_eq!(c.read("a").settings.custom_headers["Authorization"], "auth");
        assert!(c.read("b").api_key.is_none());
        let co = Coordinator::default();
        let mut id = Identity {
            game_id: "game".into(),
            hand_id: "hand".into(),
            turn_id: "turn".into(),
            request_id: "request".into(),
            character_id: "ai".into(),
        };
        let a = co.begin("a", &id).unwrap();
        let b = co.begin("b", &id).unwrap();
        id.request_id = "other".into();
        assert!(co.begin("a", &id).is_err());
        id.game_id = "other".into();
        id.request_id = "request".into();
        assert!(co.begin("a", &id).is_err());
        assert!(co.cancel("a", "request"));
        assert!(a.token.is_cancelled() && !b.token.is_cancelled());
        drop(a);
        assert!(co.begin("a", &id).is_ok());
    }
    #[test]
    fn validate_actions() {
        let l = Legal {
            actions: vec![Call, Fold, Raise],
            to_call: 50,
            min_raise_to: Some(100),
            max_raise_to: 500,
        };
        assert_eq!(
            parse("Decision: {'action':'call','amount':7,} thanks", &l)
                .unwrap()
                .amount,
            0
        );
        assert_eq!(
            parse("```json\n{\"action\":\"raise\",\"amount\":999}\n```", &l)
                .unwrap()
                .amount,
            500
        );
        assert!(parse("{\"action\":\"all_in\"}", &l).is_err());
        assert_eq!(fallback(&l).action, Call);
    }
}

#[test]
fn credentials_belong_to_the_configured_endpoint() {
    let configs = Configs::default();
    configs.update("visitor",json!({"apiBaseUrl":"https://old.example/v1","apiKey":"fake-credential","customHeaders":{"Authorization":"private"},"customParameters":{"token":"private"}})).unwrap();
    let same = configs
        .preview(
            "visitor",
            json!({"apiKey":"","customHeaders":{"Authorization":"[REDACTED]"}}),
        )
        .unwrap();
    assert_eq!(same.settings.custom_headers["Authorization"], "private");
    assert!(same.api_key.is_some());
    let change = json!({"apiBaseUrl":"https://new.example/v1","apiKey":""});
    let other = configs.preview("visitor", change.clone()).unwrap();
    assert!(other.api_key.is_none());
    assert!(
        other.settings.custom_headers.is_empty() && other.settings.custom_parameters.is_empty()
    );
    assert!(configs.read("visitor").api_key.is_some());
    assert!(
        !configs
            .update("visitor", change)
            .unwrap()
            .api_key_configured
    );
}
