use axum::extract::State;
use axum::http::Uri;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use crate::modules::finance::components::dashboard::dashboard_page;
use crate::modules::finance::services::account::AccountService;
use crate::modules::finance::services::category::CategoryService;
use crate::modules::finance::services::dashboard::DashboardMetricsService;
use crate::platform::dates::local_today;
use crate::platform::error::AppError;
use crate::platform::forms::parse_uri_query;
use crate::platform::layout::page_layout;
use crate::AppState;

async fn get_dashboard(State(state): State<AppState>, uri: Uri) -> Result<Response, AppError> {
    let params = parse_uri_query(&uri);
    let today = local_today();
    let data = state
        .db
        .run(move |conn| {
            let accounts = AccountService::list(conn)?;
            let categories = CategoryService::list(conn)?;
            DashboardMetricsService::build(conn, &params, &accounts, &categories, today)
        })
        .await?;

    let fin_mod = state.registry.get("finance");
    let page = page_layout(
        &state.registry,
        fin_mod,
        "dashboard",
        dashboard_page(&data),
        None,
    );
    Ok(Html(page.into_string()).into_response())
}

pub fn router() -> Router<AppState> {
    Router::new().route("/finance/dashboard", get(get_dashboard))
}
