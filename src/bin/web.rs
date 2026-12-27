//! Weekend 2 web binary. The CLI (src/main.rs) stays the offline/eval
//! entry point; this serves the same pipeline over HTTP.
//!
//! Usage:
//!     cargo run --bin web            # http://127.0.0.1:8080
//!     PORT=3000 cargo run --bin web

use std::net::SocketAddr;

use eligibility_checker::web::app;

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(8080);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind web port");
    println!("listening on http://{addr}");
    axum::serve(listener, app()).await.expect("serve web app");
}
