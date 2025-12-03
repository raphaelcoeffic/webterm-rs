use std::net::SocketAddr;

use axum::{Router, routing::get};
use tower_http::services::ServeDir;

use crate::handler::ws_handler;

mod handler;
mod term;

#[tokio::main]
async fn main() -> Result<(), std::io::Error> {
    let app = Router::new()
        .route("/ws", get(ws_handler))
        .nest_service("/", ServeDir::new("."));

    let addr = "localhost:8080";
    let listener = tokio::net::TcpListener::bind(addr).await?;

    println!("Server starting on http://{addr}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}
