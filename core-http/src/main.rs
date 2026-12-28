use std::net::SocketAddr;

use core_rust::CoreEngine;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = std::env::var("CORE_DATA_DIR").unwrap_or_else(|_| "./core_data".to_string());
    let bind_addr =
        std::env::var("CORE_HTTP_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
    let addr: SocketAddr = bind_addr.parse()?;

    let engine = CoreEngine::new(data_dir)?;
    let app = core_http::build_router(engine);

    let listener = TcpListener::bind(addr).await?;
    println!("core-http listening on http://{addr}/api/v1");

    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;

    Ok(())
}
