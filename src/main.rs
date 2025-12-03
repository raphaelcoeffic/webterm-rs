use std::net::SocketAddr;

use axum::{Router, routing::get};
use tower_http::services::ServeDir;

use crate::handler::ws_handler;

mod handler;
mod term;

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/ws", get(ws_handler))
        .nest_service("/", ServeDir::new("."));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .unwrap();

    println!("Server starting on http://127.0.0.1:8080");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}
