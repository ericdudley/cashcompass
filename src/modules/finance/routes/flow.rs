use axum::extract::{Query, State};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::Deserialize;

use crate::modules::finance::components::flow::flow_page;
use crate::modules::finance::services::flow::FlowService;
use crate::platform::error::AppError;
use crate::platform::layout::page_layout;
use crate::AppState;

#[derive(Deserialize, Default)]
struct FlowQuery {
    #[serde(default)]
    year: String,
}

async fn get_flow(
    State(state): State<AppState>,
    Query(q): Query<FlowQuery>,
) -> Result<Response, AppError> {
    let data = state
        .db
        .run(move |conn| FlowService::build(conn, &q.year))
        .await?;
    let fin_mod = state.registry.get("finance");
    let flow_script_url = fin_mod
        .map(|m| state.registry.static_url(m, "flow.js"))
        .unwrap_or_else(|| "/static/modules/finance/flow.js".to_string());
    let page = page_layout(
        &state.registry,
        fin_mod,
        "flow",
        flow_page(&data, &flow_script_url),
        None,
    );
    Ok(Html(page.into_string()).into_response())
}

pub fn router() -> Router<AppState> {
    Router::new().route("/finance/flow", get(get_flow))
}
