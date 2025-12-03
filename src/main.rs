use std::net::SocketAddr;

use axum::{
    Router,
    extract::{
        ConnectInfo,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
    routing::get,
};
use futures::{sink::SinkExt, stream::StreamExt};
use tower_http::services::ServeDir;

use crate::term::AsyncTerminal;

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

async fn ws_handler(
    ws: WebSocketUpgrade,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, addr))
}

async fn handle_socket(socket: WebSocket, who: SocketAddr) {
    println!("WebSocket connection from {}", who);
    let pty = match AsyncTerminal::new("/bin/bash").await {
        Err(err) => {
            eprintln!("Error spawning shell: {}", err);
            return;
        }
        Ok(pty) => pty,
    };

    let (pty_tx, mut pty_rx) = pty.split();
    let (mut ws_tx, mut ws_rx) = socket.split();

    loop {
        tokio::select! {
            pty_msg = pty_rx.recv() => {
                match pty_msg {
                    Some(buf) => {
                        let msg = Message::Binary(buf);
                        if ws_tx.send(msg).await.is_err() {
                            println!("Cannot send to WebSocket");
                            break;
                        }
                    },
                    _ => break, // channel closed
                };
            }
            Some(Ok(msg)) = ws_rx.next() => {
                match msg {
                    Message::Text(text) => {
                        if pty_tx.send(text.as_bytes().into()).await.is_err() {
                            println!("Cannot send to PTY");
                            break;
                        }
                    }
                    Message::Binary(data) => {
                        if pty_tx.send(data).await.is_err() {
                            println!("Cannot send to PTY");
                            break;
                        }
                    }
                    Message::Close(_) => {
                        println!("Close message received");
                        break;
                    }
                    _ => {}
                }
            }
            else => break,
        }
    }

    println!("WebSocket connection from {who} closed");
}
