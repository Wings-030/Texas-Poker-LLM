use std::{env, path::PathBuf};
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let port = env::var("PORT").unwrap_or_else(|_| "3000".into());
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}")).await?;
    let path =
        |name, default: &str| PathBuf::from(env::var(name).unwrap_or_else(|_| default.into()));
    let app = poker_server::router(
        path("AI_LOG_DIR", "logs"),
        path("POKER_DIST", "dist"),
        env::var("AI_ALLOW_PRIVATE_ENDPOINTS").is_ok_and(|s| s == "true"),
    );
    axum::serve(listener, app).await
}
