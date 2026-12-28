use axum::{
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{sse::Event, IntoResponse, Response, Sse},
    routing::{delete, get, post},
    Extension, Json, Router,
};
use poker_llm::{error, Configs, Coordinator, Logs, Provider};
use poker_protocol::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, convert::Infallible, path::PathBuf};
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

#[derive(Clone, Default)]
pub struct App {
    configs: Configs,
    coordinator: Coordinator,
    provider: Provider,
    root: PathBuf,
}
#[derive(Clone)]
struct Visitor {
    scope: String,
    logs: Logs,
}

struct Failure(Box<BackendError>);
impl From<Box<BackendError>> for Failure {
    fn from(e: Box<BackendError>) -> Self {
        Self(e)
    }
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let code = StatusCode::from_u16(self.0.http_status.unwrap_or(500))
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (code, Json(json!({"ok":false,"error":self.0}))).into_response()
    }
}
type Reply = Result<Json<Value>, Failure>;
fn ok() -> Json<Value> {
    Json(json!({"ok":true}))
}

async fn context(State(app): State<App>, mut req: Request, next: Next) -> Response {
    let id = req
        .headers()
        .get("x-request-id")
        .cloned()
        .unwrap_or_else(|| Uuid::new_v4().to_string().parse().unwrap());
    let mut res = async {
        if req.uri().path() != "/health" {
            let Some(token) = req
                .headers_mut()
                .remove("x-poker-client-token")
                .filter(|v| {
                    v.len() == 64
                        && v.as_bytes()
                            .iter()
                            .all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
                })
            else {
                return Failure(error("VISITOR_REQUIRED", 401)).into_response();
            };
            let scope = format!("{:x}", Sha256::digest(token.as_bytes()));
            let logs = Logs::new(app.root, &scope).expect("SHA-256 scope");
            req.extensions_mut().insert(Visitor { scope, logs });
        }
        next.run(req).await
    }
    .await;
    res.headers_mut().insert("x-request-id", id);
    res.headers_mut()
        .entry("cache-control")
        .or_insert(HeaderValue::from_static("no-store"));
    res
}

pub fn router(root: PathBuf, dist: PathBuf, allow_private: bool) -> Router {
    let app = App {
        root,
        provider: Provider { allow_private },
        ..Default::default()
    };
    let api = Router::new()
        .route("/health", get(health))
        .route("/config", get(config).post(save).delete(clear))
        .route("/models", get(models).post(draft_models))
        .route("/test", post(test_connection))
        .route("/ai/decision", post(decision))
        .route("/ai/chat", post(chat))
        .route("/ai/requests/{id}", delete(cancel))
        .route("/ai/stale", post(stale))
        .route("/logs", get(logs).delete(clear_logs))
        .route("/logs/{id}", get(read_log))
        .fallback(async || Failure(error("NOT_FOUND", 404)))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(app.clone(), context))
        .with_state(app);
    Router::new()
        .nest("/api", api)
        .fallback_service(ServeDir::new(&dist).fallback(ServeFile::new(dist.join("index.html"))))
}
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        ok: true,
        service: "poker-ai-backend".into(),
        version: "1.0.0".into(),
        timestamp: chrono::Utc::now().to_rfc3339(),
        debug_ai: std::env::var("DEBUG_AI").is_ok_and(|s| s == "true"),
    })
}
type User = Extension<Visitor>;
async fn config(State(a): State<App>, Extension(v): User) -> Json<Value> {
    Json(json!({"ok":true,"config":a.configs.read(&v.scope).public()}))
}
async fn save(State(a): State<App>, Extension(v): User, Json(patch): Json<Value>) -> Reply {
    let c = a.configs.update(&v.scope, patch)?;
    v.logs.prune(Some(c.settings.log_retention_days)).await?;
    Ok(Json(json!({"ok":true,"config":c})))
}
async fn clear(a: State<App>, v: User) -> Json<Value> {
    a.configs.clear(&v.scope);
    config(a, v).await
}
async fn models(State(a): State<App>, Extension(v): User) -> Reply {
    let names = a.provider.models(&a.configs.read(&v.scope)).await?;
    Ok(Json(json!({"ok":true,"models":names})))
}
async fn draft_models(State(a): State<App>, Extension(v): User, Json(patch): Json<Value>) -> Reply {
    let c = a.configs.preview(&v.scope, patch)?;
    let names = a.provider.models(&c).await?;
    Ok(Json(json!({"ok":true,"models":names})))
}
async fn test_connection(
    State(a): State<App>,
    Extension(v): User,
    body: Option<Json<Value>>,
) -> Reply {
    let c = match body {
        Some(Json(patch)) => a.configs.preview(&v.scope, patch)?,
        None => a.configs.read(&v.scope),
    };
    if c.api_key.is_none() || c.settings.model.is_empty() {
        return Err(error("CONFIG_MISSING", 400).into());
    }
    // Catalogs can be incomplete or restricted. A chat request is authoritative.
    let supported = a.provider.models(&c).await.is_ok();
    let input = ChatRequest {
        request_id: None,
        game_id: None,
        hand_id: None,
        character_id: None,
        character_name: Some("Connection Test".into()),
        messages: vec![
            Message {
                role: "system".into(),
                content: json!("Return exactly the word OK."),
            },
            Message {
                role: "user".into(),
                content: json!("Connection test."),
            },
        ],
        stream: None,
        parameters: Object::from([("max_tokens".into(), json!(8))]),
    };
    let r = a.provider.chat(&c, &v.logs, input).await?;
    Ok(Json(
        json!({"ok":true,"requestId":r.request_id,"model":c.settings.model,"modelsSupported":supported,"streamSupported":c.settings.stream,"responsePreview":r.content.chars().take(120).collect::<String>(),"logFile":r.log_file}),
    ))
}
async fn chat(
    State(a): State<App>,
    Extension(v): User,
    Json(input): Json<ChatRequest>,
) -> Result<Json<ChatResponse>, Failure> {
    Ok(Json(
        a.provider
            .chat(&a.configs.read(&v.scope), &v.logs, input)
            .await?,
    ))
}
async fn cancel(State(a): State<App>, Extension(v): User, Path(id): Path<String>) -> Json<Value> {
    Json(json!({"ok":a.coordinator.cancel(&v.scope,&id),"requestId":id}))
}
async fn stale(State(a): State<App>, Extension(v): User, Json(input): Json<Identity>) -> Reply {
    v.logs
        .write(
            &a.configs.read(&v.scope),
            poker_llm::Record {
                request: &input.request_id,
                character: &input.character_id,
                status: "stale",
                duration: 0,
                messages: &[],
                completion: &Default::default(),
                decision: None,
                failure: None,
            },
        )
        .await?;
    Ok(ok())
}
fn event(kind: &str, value: Value) -> Result<Event, Infallible> {
    Ok(Event::default().event(kind).data(value.to_string()))
}
async fn decision(
    State(a): State<App>,
    Extension(v): User,
    Json(r): Json<PokerAiRequest>,
) -> Result<Response, Failure> {
    let c = a.configs.read(&v.scope);
    let guard = a.coordinator.begin(&v.scope, &r.identity)?;
    if !c.settings.stream {
        return Ok(Json(a.provider.decision(&c, &v.logs, r, guard, |_| {}).await?).into_response());
    }
    // The response body owns the provider future and guard. Disconnect drops both.
    let stream = async_stream::stream! {
        let id=r.identity.request_id.clone();
        let (tx,mut rx)=tokio::sync::mpsc::channel(32);
        let future=a.provider.decision(&c,&v.logs,r,guard,|s|{let _=tx.try_send(s.to_string());});
        tokio::pin!(future);
        let status=|s:String|event("status",json!(AiStatusEvent{status:s,request_id:Some(id.clone()),attempt:None}));
        let result=loop{tokio::select!{
            Some(s)=rx.recv()=>yield status(s),
            done=&mut future=>break done,
        }};
        while let Ok(s)=rx.try_recv(){yield status(s)}
        yield match result{Ok(value)=>event("final",json!(value)),Err(e)=>event("error",json!(e))};
    };
    Ok((
        [("cache-control", "no-store, no-transform")],
        Sse::new(stream),
    )
        .into_response())
}
async fn logs(Extension(v): User) -> Reply {
    Ok(Json(json!({"ok":true,"logs":v.logs.list().await?})))
}
async fn read_log(
    Extension(v): User,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Failure> {
    let (relative, content) = v.logs.read(&id).await?;
    if query.get("download").is_some_and(|x| x == "1") {
        return Ok((
            [(
                "content-disposition",
                format!(
                    "attachment; filename=\"{}\"",
                    relative.rsplit('/').next().unwrap()
                ),
            )],
            content,
        )
            .into_response());
    }
    Ok(Json(json!({"ok":true,"relativePath":relative,"content":content})).into_response())
}
async fn clear_logs(Extension(v): User, Json(data): Json<Value>) -> Reply {
    if data["confirm"] != "CLEAR" {
        return Err(error("CONFIRMATION_REQUIRED", 400).into());
    }
    v.logs.prune(None).await?;
    Ok(ok())
}
