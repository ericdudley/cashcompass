use std::collections::{HashMap, HashSet};

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::Router;
use serde::Deserialize;

use crate::modules::finance::components::reconciliation::reconciliation_page;
use crate::modules::finance::format::parse_cents;
use crate::modules::finance::services::reconciliation::ReconciliationService;
use crate::platform::dates::local_today;
use crate::platform::error::AppError;
use crate::platform::forms::{pair_get, parse_form_pairs};
use crate::platform::layout::page_layout;
use crate::AppState;

#[derive(Deserialize, Default)]
struct ReconcileQuery {
    #[serde(default)]
    saved: String,
    #[serde(default)]
    status: String,
}

async fn get_reconcile(
    State(state): State<AppState>,
    Query(q): Query<ReconcileQuery>,
) -> Result<Response, AppError> {
    let saved_count: usize = q.saved.parse().unwrap_or(0);
    let status_msg = if q.status == "no_changes" {
        "No balance adjustments were needed."
    } else {
        ""
    };
    let rows = state
        .db
        .run(|conn| ReconciliationService::list_rows(conn))
        .await?;
    let fin_mod = state.registry.get("finance");
    let page = page_layout(
        &state.registry,
        fin_mod,
        "accounts",
        reconciliation_page(
            &rows,
            &HashMap::new(),
            &HashSet::new(),
            saved_count,
            status_msg,
            "",
        ),
        None,
    );
    Ok(Html(page.into_string()).into_response())
}

async fn post_reconcile(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let rows = state
        .db
        .run(|conn| ReconciliationService::list_rows(conn))
        .await?;

    let mut latest_values: HashMap<i64, String> = HashMap::new();
    let mut invalid_accounts: HashSet<i64> = HashSet::new();
    let mut latest_balance_cents: HashMap<i64, Option<i64>> = HashMap::new();

    for row in &rows {
        let field_name = format!("latest_balance_{}", row.account.id);
        let raw_value = pair_get(&pairs, &field_name)
            .unwrap_or("")
            .trim()
            .to_string();
        latest_values.insert(row.account.id, raw_value.clone());
        if raw_value.is_empty() {
            latest_balance_cents.insert(row.account.id, None);
            continue;
        }
        match parse_cents(&raw_value) {
            Ok(cents) => {
                latest_balance_cents.insert(row.account.id, Some(cents));
            }
            Err(_) => {
                invalid_accounts.insert(row.account.id);
            }
        }
    }

    if !invalid_accounts.is_empty() {
        let fin_mod = state.registry.get("finance");
        let page = page_layout(
            &state.registry,
            fin_mod,
            "accounts",
            reconciliation_page(
                &rows,
                &latest_values,
                &invalid_accounts,
                0,
                "",
                "Enter valid balances for every non-blank row.",
            ),
            None,
        );
        return Ok((StatusCode::BAD_REQUEST, Html(page.into_string())).into_response());
    }

    let today_iso = local_today().to_string();
    let result = state
        .db
        .run(move |conn| {
            match ReconciliationService::create_adjustments(conn, &latest_balance_cents, &today_iso)
            {
                Ok(saved) => Ok(Ok(saved)),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            }
        })
        .await?;

    match result {
        Ok(0) => Ok(Redirect::to("/finance/accounts/reconcile?status=no_changes").into_response()),
        Ok(saved) => {
            Ok(Redirect::to(&format!("/finance/accounts/reconcile?saved={saved}")).into_response())
        }
        Err(msg) => {
            let fin_mod = state.registry.get("finance");
            let page = page_layout(
                &state.registry,
                fin_mod,
                "accounts",
                reconciliation_page(&rows, &latest_values, &HashSet::new(), 0, "", &msg),
                None,
            );
            Ok((StatusCode::BAD_REQUEST, Html(page.into_string())).into_response())
        }
    }
}

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/finance/accounts/reconcile",
        get(get_reconcile).post(post_reconcile),
    )
}
