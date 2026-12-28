use poker_core::*;
use poker_protocol::*;
use reqwest::{Client, RequestBuilder};
use serde_json::{json, Value};
use std::time::Duration;

fn request() -> PokerAiRequest {
    let g = GameState::start(
        "game".into(),
        GameConfig {
            mode: GameMode::Quick,
            speed: GameSpeed::Instant,
            small_blind: 50,
            big_blind: 100,
            hands_per_level: 5,
        },
        vec![
            ("hero".into(), "H".into(), 1000),
            ("ai-sakiko".into(), "B".into(), 1000),
        ],
        1,
        standard(),
    )
    .unwrap()
    .act("hero", Move::Call, 1)
    .unwrap();
    let mut setting = characters().unwrap()[0].settings();
    setting.personality = "custom style".into();
    setting.prompt = "special request".into();
    build_poker_ai_request(&g, "same".into(), Some(&setting), "").unwrap()
}
async fn read(b: RequestBuilder) -> Value {
    let r = b.send().await.unwrap();
    assert!(r.headers()["cache-control"]
        .to_str()
        .unwrap()
        .contains("no-store"));
    assert!(r.headers().contains_key("x-request-id"));
    let body = r.text().await.unwrap();
    serde_json::from_str(&body).unwrap_or_else(|_| panic!("expected JSON: {body}"))
}

#[tokio::test]
async fn http_contract() {
    let (provider, task) = poker_mock_provider::spawn().await.unwrap();
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let app = poker_server::router(root.clone(), root.join("dist"), true);
    let tcp = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let base = format!("http://{}/api", tcp.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(tcp, app).await.unwrap() });
    let client = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(6))
        .build()
        .unwrap();
    let api = |who: &str, path: &str, method: &str| {
        client
            .request(method.parse().unwrap(), format!("{base}/{path}"))
            .header("X-Poker-Client-Token", who.repeat(64))
    };
    assert_eq!(read(api("", "health", "GET")).await["ok"], true);
    assert_eq!(
        read(api("A", "config", "GET")).await["error"]["type"],
        "VISITOR_REQUIRED"
    );
    assert_eq!(
        api("a", "config", "POST")
            .json(&json!({"x":"a".repeat(2097152)}))
            .send()
            .await
            .unwrap()
            .status(),
        413
    );
    let save = |user: &str, model: &str, stream: bool| {
        api(user,"config","POST").json(&json!({"apiBaseUrl":format!("http://{provider}"),"apiKey":"fake-credential-1234","model":model,"stream":stream,"maxRetries":1,"retryDelayMs":1}))
    };
    let config = read(save("a", "mock-normal", false)).await;
    assert_eq!(config["config"]["apiKeyConfigured"], true);
    assert!(!config.to_string().contains("fake-credential"));
    assert_eq!(
        read(api("b", "config", "GET")).await["config"]["apiKeyConfigured"],
        false
    );
    assert!(
        read(api("a", "models", "GET")).await["models"]
            .as_array()
            .unwrap()
            .len()
            >= 13
    );
    assert_eq!(read(api("a", "test", "POST")).await["ok"], true);
    let draft = json!({"apiBaseUrl":format!("http://{provider}"),"apiKey":"fake-draft","model":"unlisted-alias","stream":false});
    assert!(read(api("c", "models", "POST").json(&draft)).await["models"].is_array());
    assert_eq!(
        read(api("c", "test", "POST").json(&draft)).await["ok"],
        true
    );
    assert_eq!(
        read(api("c", "config", "GET")).await["config"]["apiKeyConfigured"],
        false
    );
    let previous = read(save("d", "mock-normal", false)).await;
    let bad = read(api("d", "test", "POST").json(&json!({"model":"mock-401","apiKey":""}))).await;
    assert_eq!(bad["error"]["type"], "INVALID_API_KEY");
    assert_eq!(read(api("d", "config", "GET")).await, previous);
    let change = read(
        api("d", "test", "POST").json(&json!({"apiBaseUrl":"https://changed.invalid","apiKey":""})),
    )
    .await;
    assert_eq!(change["error"]["type"], "CONFIG_MISSING");
    assert_eq!(read(api("d", "config", "GET")).await, previous);
    let chat = read(
        api("a", "ai/chat", "POST")
            .json(&json!({"messages":[{"role":"user","content":"private test"}]})),
    )
    .await;
    assert_eq!(chat["ok"], true);
    let input = request();
    let decision = |who: &str| api(who, "ai/decision", "POST").json(&input);
    let r: DecisionResponse = serde_json::from_value(read(decision("a")).await).unwrap();
    assert_eq!(r.identity, input.identity);
    assert!(!r.fallback);
    let content = poker_llm::messages(&input).unwrap()[0].content.to_string();
    assert!(
        content.contains("custom style")
            && content.contains("special request")
            && !content.contains("Composed, proud")
    );
    let list = read(api("a", "logs", "GET")).await;
    assert_eq!(list["logs"].as_array().unwrap().len(), 3);
    for log in list["logs"].as_array().unwrap() {
        let path = format!("logs/{}", log["id"].as_str().unwrap());
        let text = read(api("a", &path, "GET")).await["content"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            text.contains("TOKEN USAGE")
                && !text.contains("fake-credential")
                && !text.contains(&"a".repeat(64))
        );
        assert_eq!(
            api("a", &format!("{path}?download=1"), "GET")
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap(),
            text
        );
        assert_eq!(read(api("b", &path, "GET")).await["ok"], false);
    }
    assert_eq!(read(api("a", "logs/bad__file", "GET")).await["ok"], false);
    assert_eq!(
        read(api("a", "ai/stale", "POST").json(&input)).await["ok"],
        true
    );
    read(save("a", "mock-invalid-action", false)).await;
    let invalid = read(decision("a")).await;
    assert_eq!(invalid["fallback"], true);
    assert_eq!(invalid["debug"]["retryCount"], 1);
    read(save("a", "mock-invalid-amount", false)).await;
    let fixed = read(decision("a")).await;
    assert_eq!(fixed["decision"]["amount"], 1000);
    read(save("a", "mock-stream", true)).await;
    let s = decision("a").send().await.unwrap();
    assert_eq!(s.headers()["cache-control"], "no-store, no-transform");
    let stream = s.text().await.unwrap();
    assert!(stream.contains("event: status") && stream.contains("event: final"));
    read(save("a", "mock-slow", true)).await;
    let mut held = decision("a").send().await.unwrap();
    assert!(held.chunk().await.unwrap().is_some());
    assert_eq!(decision("a").send().await.unwrap().status(), 409);
    read(save("b", "mock-normal", false)).await;
    assert_eq!(read(decision("b")).await["fallback"], false);
    let cancel = |who: &str| api(who, "ai/requests/same", "DELETE");
    assert_eq!(read(cancel("b")).await["ok"], false);
    assert_eq!(read(cancel("a")).await["ok"], true);
    assert!(held.text().await.unwrap().contains("REQUEST_CANCELLED"));
    assert_eq!(
        read(api("a", "logs", "DELETE").json(&json!({}))).await["ok"],
        false
    );
    assert_eq!(
        read(api("a", "logs", "DELETE").json(&json!({"confirm":"CLEAR"}))).await["ok"],
        true
    );
    assert_eq!(read(api("a", "logs", "GET")).await["logs"], json!([]));
    assert_eq!(
        read(api("a", "config", "DELETE")).await["config"]["apiKeyConfigured"],
        false
    );
    server.abort();
    task.abort();
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn restart_keeps_only_scoped_logs_and_serves_wasm() {
    let (provider, task) = poker_mock_provider::spawn().await.unwrap();
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let dist = root.join("dist");
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::write(dist.join("index.html"), "lobby").unwrap();
    std::fs::write(dist.join("app.wasm"), b"\0asm").unwrap();
    let client = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(6))
        .build()
        .unwrap();
    let mut log_id = String::new();
    for restart in [false, true] {
        let app = poker_server::router(root.join("logs"), dist.clone(), true);
        let tcp = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let base = format!("http://{}", tcp.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(tcp, app).await.unwrap() });
        assert_eq!(
            client
                .get(&base)
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap(),
            "lobby"
        );
        let wasm = client.get(format!("{base}/app.wasm")).send().await.unwrap();
        assert_eq!(wasm.headers()["content-type"], "application/wasm");
        let api = |verb: &str, path: &str, who: &str| {
            client
                .request(verb.parse().unwrap(), format!("{base}/api/{path}"))
                .header("X-Poker-Client-Token", who.repeat(64))
        };
        assert_eq!(
            read(api("GET", "config", "a")).await["config"]["apiKeyConfigured"],
            false
        );
        if !restart {
            let config=read(api("POST","config","a").json(&json!({"apiBaseUrl":format!("http://{provider}"),"apiKey":"fake-restart-test","model":"mock-normal"}))).await;
            assert_eq!(config["config"]["apiKeyConfigured"], true);
            assert_eq!(read(api("POST", "test", "a")).await["ok"], true);
            log_id = read(api("GET", "logs", "a")).await["logs"][0]["id"]
                .as_str()
                .unwrap()
                .into();
        } else {
            let path = format!("logs/{log_id}");
            assert_eq!(read(api("GET", &path, "a")).await["ok"], true);
            assert_eq!(read(api("GET", &path, "b")).await["ok"], false);
            assert_eq!(read(api("GET", "logs", "b")).await["logs"], json!([]));
        }
        server.abort();
        let _ = server.await;
    }
    task.abort();
    std::fs::remove_dir_all(root).unwrap();
}
