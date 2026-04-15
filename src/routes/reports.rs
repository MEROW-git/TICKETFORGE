use askama::Template;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Router,
};

use crate::{
    db,
    models::{DashboardStats, ReportsData},
    routes::render_template,
};

pub fn router() -> Router {
    Router::new()
        .route("/", get(dashboard))
        .route("/reports", get(reports))
}

#[derive(Template)]
#[template(path = "dashboard.html")]
struct DashboardTemplate {
    page_title: &'static str,
    active_page: &'static str,
    has_recent_sales: bool,
    has_recent_checkins: bool,
    stats: DashboardStats,
}

#[derive(Template)]
#[template(path = "reports.html")]
struct ReportsTemplate {
    page_title: &'static str,
    active_page: &'static str,
    reports: ReportsData,
}

async fn dashboard() -> Response {
    match db::dashboard_stats() {
        Ok(stats) => render_template(&DashboardTemplate {
            page_title: "Dashboard",
            active_page: "dashboard",
            has_recent_sales: !stats.recent_sales.is_empty(),
            has_recent_checkins: !stats.recent_checkins.is_empty(),
            stats,
        }),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to load dashboard: {error}"),
        )
            .into_response(),
    }
}

async fn reports() -> Response {
    match db::reports_data() {
        Ok(reports) => render_template(&ReportsTemplate {
            page_title: "Reports",
            active_page: "reports",
            reports,
        }),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to load reports: {error}"),
        )
            .into_response(),
    }
}
