use axum::{
    Router,
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    response::IntoResponse,
    routing::get,
};
use futures::{sink::SinkExt, stream::StreamExt};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::io::{Read, Write};
use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/ws", get(ws_handler))
        .nest_service("/", ServeDir::new("."));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .unwrap();

    println!("Server starting on http://127.0.0.1:8080");
    axum::serve(listener, app).await.unwrap();
}

async fn ws_handler(ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(handle_socket)
}

async fn handle_socket(socket: WebSocket) {
    println!("WebSocket connection established");

    // Create PTY
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();

    // Spawn shell
    let cmd = CommandBuilder::new("/bin/bash");
    let _child = pair.slave.spawn_command(cmd).unwrap();
    drop(pair.slave);

    let mut reader = pair.master.try_clone_reader().unwrap();
    let mut writer = pair.master.take_writer().unwrap();

    let (mut ws_sender, mut ws_receiver) = socket.split();

    // Task to read from PTY and send to WebSocket
    let read_task = tokio::spawn(async move {
        let mut buf = [0u8; 1024];
        loop {
            match reader.read(&mut buf) {
                Ok(n) if n > 0 => {
                    let msg = Message::Binary(buf[0..n].into());
                    if ws_sender.send(msg).await.is_err() {
                        break;
                    }
                }
                _ => break,
            }
        }
        println!("PTY read task ended");
    });

    // Task to read from WebSocket and write to PTY
    let write_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_receiver.next().await {
            match msg {
                Message::Text(text) => {
                    // Check if it's a resize message
                    if let Ok(resize_msg) = serde_json::from_str::<ResizeMessage>(&text)
                        && resize_msg.r#type == "resize"
                    {
                        let size = PtySize {
                            rows: resize_msg.rows,
                            cols: resize_msg.cols,
                            pixel_width: 0,
                            pixel_height: 0,
                        };
                        if let Err(e) = pair.master.resize(size) {
                            eprintln!("Resize error: {}", e);
                        }
                        continue;
                    }

                    // Regular terminal input
                    if writer.write_all(text.as_bytes()).is_err() {
                        break;
                    }
                }
                Message::Binary(data) => {
                    if writer.write_all(&data).is_err() {
                        break;
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
        println!("WebSocket read task ended");
    });

    // Wait for either task to complete
    tokio::select! {
        _ = read_task => {},
        _ = write_task => {},
    }

    println!("Terminal session ended");
}

#[derive(serde::Deserialize)]
struct ResizeMessage {
    r#type: String,
    cols: u16,
    rows: u16,
}
