use axum::http::Uri;
use axum::response::Redirect;
use axum::routing::get;
use axum::Router;

use crate::AppState;

fn redirect_with_query(dest: &'static str, uri: Uri) -> Redirect {
    let location = match uri.query() {
        Some(qs) if !qs.is_empty() => format!("{dest}?{qs}"),
        _ => dest.to_string(),
    };
    Redirect::temporary(&location)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/finance",
            get(|| async { Redirect::temporary("/finance/dashboard") }),
        )
        .route(
            "/dashboard",
            get(|uri: Uri| async move { redirect_with_query("/finance/dashboard", uri) }),
        )
        .route(
            "/flow",
            get(|uri: Uri| async move { redirect_with_query("/finance/flow", uri) }),
        )
        .route(
            "/budget",
            get(|uri: Uri| async move { redirect_with_query("/finance/budget", uri) }),
        )
        .route(
            "/income",
            get(|uri: Uri| async move { redirect_with_query("/finance/income", uri) }),
        )
        .route(
            "/accounts",
            get(|uri: Uri| async move { redirect_with_query("/finance/accounts", uri) }),
        )
        .route(
            "/accounts/reconcile",
            get(|uri: Uri| async move { redirect_with_query("/finance/accounts/reconcile", uri) }),
        )
        .route(
            "/categories",
            get(|uri: Uri| async move { redirect_with_query("/finance/categories", uri) }),
        )
        .route(
            "/transactions",
            get(|uri: Uri| async move { redirect_with_query("/finance/transactions", uri) }),
        )
}
