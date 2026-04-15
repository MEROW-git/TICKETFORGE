use axum::{routing::get, Router};

pub mod reports;
pub mod tickets;

pub fn router() -> Router {
    Router::new().route("/", get(index))
}

async fn index() -> &'static str {
    "Hello Rusticket"
}
