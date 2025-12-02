# Simple Web Terminal with xterm.js and Rust

A minimal example of a web-based terminal using xterm.js on the frontend and Rust with WebSockets on the backend.

## Requirements

- Rust 1.70 or later
- A web browser

## Setup

1. Build and run the server:
```bash
cargo run --release
```

2. Open your browser and navigate to:
```
http://127.0.0.1:8080
```

You should see a terminal interface that's connected to a bash shell running on the server.

## How it works

- **Frontend (index.html)**: Uses xterm.js to render a terminal in the browser and establishes a WebSocket connection to the server.

- **Backend (src/main.rs)**: 
  - Serves the HTML file using `tower-http`
  - Handles WebSocket connections at `/ws` using `axum`
  - Spawns a bash shell with a pseudo-terminal (PTY) using `portable-pty`
  - Pipes data between the WebSocket and the PTY

## Files

- `src/main.rs` - Rust server with WebSocket handler
- `index.html` - Frontend with xterm.js
- `Cargo.toml` - Rust dependencies

## Key Dependencies

- `axum` - Web framework with WebSocket support
- `tokio` - Async runtime
- `portable-pty` - Cross-platform PTY handling
- `tower-http` - Serving static files
- `futures` - Stream utilities
- `serde/serde_json` - JSON parsing for resize messages

## Notes

- This is a simple example and should not be used in production without proper security measures
- In production, you should implement authentication, authorization, and proper origin checking
- The server accepts WebSocket connections from any origin for simplicity
