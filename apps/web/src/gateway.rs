use super::*;
use serde_json::{json, Value};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{ReadableStreamDefaultReader, Request, RequestInit, Response};
fn failure<T>(_: T) -> Box<BackendError> {
    Box::new(BackendError {
        kind: "NETWORK_ERROR".into(),
        message: "Cannot read backend response".into(),
        ..Default::default()
    })
}
fn token(window: &web_sys::Window) -> ApiResult<String> {
    const KEY: &str = "poker-ai-client-token";
    let storage = window
        .local_storage()
        .map_err(failure)?
        .ok_or_else(|| failure(()))?;
    if let Some(value) = storage.get_item(KEY).map_err(failure)? {
        if value.len() == 64
            && value
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Ok(value);
        }
    }
    let mut bytes = [0u8; 32];
    window
        .crypto()
        .map_err(failure)?
        .get_random_values_with_u8_array(&mut bytes)
        .map_err(failure)?;
    let value: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    storage.set_item(KEY, &value).map_err(failure)?;
    Ok(value)
}
async fn fetch(method: &str, path: &str, body: Value) -> ApiResult<Response> {
    let window = web_sys::window().ok_or_else(|| failure(()))?;
    let init = RequestInit::new();
    init.set_method(method);
    init.set_redirect(web_sys::RequestRedirect::Error);
    if !body.is_null() {
        init.set_body(&body.to_string().into())
    }
    let req = Request::new_with_str_and_init(&format!("/api/{path}"), &init).map_err(failure)?;
    req.headers()
        .set("Content-Type", "application/json")
        .map_err(failure)?;
    if path != "health" {
        req.headers()
            .set("X-Poker-Client-Token", &token(&window)?)
            .map_err(failure)?;
    }
    JsFuture::from(window.fetch_with_request(&req))
        .await
        .map_err(failure)?
        .dyn_into()
        .map_err(failure)
}
async fn json_body(response: Response) -> ApiResult<Value> {
    let text = JsFuture::from(response.text().map_err(failure)?)
        .await
        .map_err(failure)?
        .as_string()
        .ok_or_else(|| failure(()))?;
    let value: Value = serde_json::from_str(&text).map_err(failure)?;
    if !response.ok() {
        return Err(serde_json::from_value(value["error"].clone()).unwrap_or_else(failure));
    }
    Ok(value)
}
async fn stream(
    response: Response,
    status: Rc<dyn Fn(AiStatusEvent)>,
) -> ApiResult<DecisionResponse> {
    let reader = response
        .body()
        .ok_or_else(|| failure(()))?
        .get_reader()
        .dyn_into::<ReadableStreamDefaultReader>()
        .map_err(failure)?;
    // Keep partial UTF-8 bytes until the entire SSE line has arrived.
    let mut pending = Vec::new();
    let mut kind = String::new();
    let mut data = String::new();
    loop {
        let chunk = JsFuture::from(reader.read()).await.map_err(failure)?;
        let value = js_sys::Reflect::get(&chunk, &JsValue::from_str("value")).map_err(failure)?;
        if value.is_undefined() {
            return Err(failure(()));
        }
        for byte in js_sys::Uint8Array::new(&value).to_vec() {
            if byte != b'\n' {
                pending.push(byte);
                continue;
            }
            let line = std::str::from_utf8(&pending)
                .map_err(failure)?
                .trim_end_matches('\r');
            if let Some(event) = line.strip_prefix("event:") {
                kind = event.trim().into()
            } else if let Some(field) = line.strip_prefix("data:") {
                data.push_str(field);
                data.push('\n')
            } else if line.is_empty() {
                match kind.as_str() {
                    "status" => status(serde_json::from_str(&data).map_err(failure)?),
                    "final" => return serde_json::from_str(&data).map_err(failure),
                    "error" => return Err(serde_json::from_str(&data).unwrap_or_else(failure)),
                    _ => (),
                }
                kind.clear();
                data.clear()
            }
            pending.clear()
        }
    }
}
impl AiGateway for Web {
    fn request(&self, api: Api) -> session::Task<ApiResult<ApiReply>> {
        Box::pin(async move {
            let download = matches!(api, Api::Download(_));
            let enc = |s: &str| String::from(js_sys::encode_uri_component(s));
            let (method, path, body) = match &api {
                Api::Health => ("GET", "health".into(), Value::Null),
                Api::Config => ("GET", "config".into(), Value::Null),
                Api::ClearConfig => ("DELETE", "config".into(), Value::Null),
                Api::Update(v) => ("POST", "config".into(), v.clone()),
                Api::Models(v) => ("POST", "models".into(), v.clone()),
                Api::Test(v) => ("POST", "test".into(), v.clone()),
                Api::Cancel(id) => ("DELETE", format!("ai/requests/{}", enc(id)), Value::Null),
                Api::Stale(id) => ("POST", "ai/stale".into(), json!(id)),
                Api::Chat(r) => ("POST", "ai/chat".into(), json!(r)),
                Api::Logs => ("GET", "logs".into(), Value::Null),
                Api::ClearLogs => ("DELETE", "logs".into(), json!({"confirm":"CLEAR"})),
                Api::Log(id) | Api::Download(id) => {
                    ("GET", format!("logs/{}", enc(id)), Value::Null)
                }
            };
            let value = json_body(fetch(method, &path, body).await?).await?;
            let reply = api.decode_reply(value)?;
            if download {
                let ApiReply::Log(content) = reply else {
                    return Err(failure(()));
                };
                storage::download(content, "poker-log.txt").map_err(failure)?;
                return Ok(ApiReply::Acknowledged(true));
            }
            Ok(reply)
        })
    }
    fn decision(
        &self,
        r: PokerAiRequest,
        status: Rc<dyn Fn(AiStatusEvent)>,
    ) -> session::Task<ApiResult<DecisionResponse>> {
        Box::pin(async move {
            let response = fetch("POST", "ai/decision", json!(r)).await?;
            if response.ok()
                && response
                    .headers()
                    .get("content-type")
                    .map_err(failure)?
                    .is_some_and(|s| s.starts_with("text/event-stream"))
            {
                stream(response, status).await
            } else {
                serde_json::from_value(json_body(response).await?).map_err(failure)
            }
        })
    }
}
