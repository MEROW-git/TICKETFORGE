mod db;
mod models;
mod routes;
mod utils;

use std::net::SocketAddr;

use tower_http::services::ServeDir;

#[tokio::main]
async fn main() {
    db::init_database().expect("failed to initialize database");

    let app = routes::router().nest_service("/static", ServeDir::new("static"));
    let address = SocketAddr::from(([127, 0, 0, 1], 3000));

    println!("Rusticket running at http://{address}");

    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("failed to bind TCP listener");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    println!("Shutting down Rusticket...");
}
