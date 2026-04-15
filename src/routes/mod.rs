use askama::Template;
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    Router,
};

pub mod reports;
pub mod tickets;

pub fn router() -> Router {
    Router::new()
        .merge(reports::router())
        .merge(tickets::router())
}

pub fn render_template<T: Template>(template: &T) -> Response {
    match template.render() {
        Ok(html) => Html(html).into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Template rendering failed: {error}"),
        )
            .into_response(),
    }
}
