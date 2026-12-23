#[tokio::main]
async fn main() -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 3999)).await?;
    axum::serve(listener, poker_mock_provider::router()).await
}
