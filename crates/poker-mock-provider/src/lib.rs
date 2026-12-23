//! Loopback-only OpenAI-compatible fixture server.
use axum::{
    body::Body,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use std::{io, net::SocketAddr, time::Duration};
use tokio::net::TcpListener;
pub const MODELS: &[&str] = &[
    "mock-normal",
    "mock-markdown",
    "mock-stream",
    "mock-reasoning",
    "mock-401",
    "mock-404",
    "mock-429",
    "mock-500",
    "mock-timeout",
    "mock-disconnect",
    "mock-garbled",
    "mock-invalid-action",
    "mock-invalid-amount",
    "mock-no-done",
    "mock-redirect",
    "mock-slow",
];
pub fn router() -> Router {
    Router::new().route("/v1/models",get(async||Json(json!({"object":"list","data":MODELS.iter().map(|id|json!({"id":id,"object":"model"})).collect::<Vec<_>>()}))))
    .route("/v1/chat/completions",post(complete))
}
pub async fn spawn() -> io::Result<(SocketAddr, tokio::task::JoinHandle<io::Result<()>>)> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let addr = listener.local_addr()?;
    Ok((
        addr,
        tokio::spawn(async move { axum::serve(listener, router()).await }),
    ))
}
async fn complete(Json(body): Json<Value>) -> Response {
    let model = body["model"].as_str().unwrap_or("mock-normal");
    let error = match model {
        "mock-401" => Some((StatusCode::UNAUTHORIZED, "invalid key")),
        "mock-404" => Some((StatusCode::NOT_FOUND, "model not found")),
        "mock-429" => Some((StatusCode::TOO_MANY_REQUESTS, "rate limited")),
        "mock-500" => Some((StatusCode::INTERNAL_SERVER_ERROR, "provider failure")),
        "mock-redirect" => {
            return axum::response::Redirect::temporary("/v1/models").into_response()
        }
        "mock-garbled" => return "\0\x01not-json".into_response(),
        _ => None,
    };
    if let Some((status, message)) = error {
        return (status, Json(json!({"error":{"message":message}}))).into_response();
    }
    if matches!(model, "mock-timeout" | "mock-slow") {
        tokio::time::sleep(Duration::from_millis(if model == "mock-slow" {
            30000
        } else {
            1000
        }))
        .await
    }
    let (action,amount,talk)=match model{
        "mock-invalid-action"=>("dance",0,"这个动作不太对，我得重新考虑一下。"),
        "mock-invalid-amount"=>("raise",999999999,"这一轮我想把压力再提高一些，看看你是否愿意继续。"),
        _=>("check",0,"现在没有必要急着扩大底池，我想先看看后面的牌面变化。你可以继续行动，不过我还没有打算轻易退出这一局。")
    };
    let mut content = json!({"action":action,"amount":amount,"table_talk":talk}).to_string();
    if model == "mock-markdown" {
        content = format!("Here is the decision:\n\n```json\n{content}\n```")
    }
    let reasoning = if model == "mock-reasoning" {
        "Private provider reasoning."
    } else {
        ""
    };
    let usage = json!({"prompt_tokens":10,"completion_tokens":20,"total_tokens":30});
    if body["stream"] == true || matches!(model, "mock-stream" | "mock-no-done" | "mock-disconnect")
    {
        let middle = content
            .char_indices()
            .nth(content.chars().count() / 2)
            .unwrap()
            .0;
        let (a, b) = content.split_at(middle);
        let event = |data: Value| Ok::<_, io::Error>(format!("data: {data}\n\n"));
        let mut parts = vec![event(
            json!({"id":"mock","choices":[{"delta":{"content":a,"reasoning_content":reasoning}}]}),
        )];
        if model == "mock-disconnect" {
            parts.push(Err(io::ErrorKind::ConnectionReset.into()))
        } else {
            parts.push(event(json!({"id":"mock","choices":[{"delta":{"content":b},"finish_reason":"stop"}],"usage":usage})));
            if model != "mock-no-done" {
                parts.push(Ok("data: [DONE]\n\n".into()))
            }
        }
        use futures_util::StreamExt;
        let stream = futures_util::stream::iter(parts).then(|part| async move {
            tokio::time::sleep(Duration::from_millis(5)).await;
            part
        });
        return (
            [("content-type", "text/event-stream; charset=utf-8")],
            Body::from_stream(stream),
        )
            .into_response();
    }
    Json(json!({"id":"mock","object":"chat.completion","model":model,"choices":[{"message":{"content":content,"reasoning_content":reasoning},"finish_reason":"stop"}],"usage":usage})).into_response()
}
