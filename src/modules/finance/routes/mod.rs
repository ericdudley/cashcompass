pub mod accounts;
pub mod budget;
pub mod categories;
pub mod dashboard;
pub mod flow;
pub mod income;
pub mod legacy_redirects;
pub mod reconciliation;
pub mod settings;
pub mod transactions;

use axum::Router;

use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(accounts::router())
        .merge(categories::router())
        .merge(income::router())
        .merge(reconciliation::router())
        .merge(budget::router())
        .merge(flow::router())
        .merge(dashboard::router())
        .merge(settings::router())
        .merge(transactions::router())
        .merge(legacy_redirects::router())
}
