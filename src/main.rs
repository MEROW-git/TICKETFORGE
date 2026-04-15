mod routes;

use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let app = routes::router();
    let address = SocketAddr::from(([127, 0, 0, 1], 3000));

    println!("Rusticket running at http://{address}");

    let listener = tokio::net::TcpListener::bind(address)
        .await
        .expect("failed to bind TCP listener");

    axum::serve(listener, app)
        .await
        .expect("server error");
}
