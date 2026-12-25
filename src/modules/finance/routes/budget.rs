use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;

use crate::modules::finance::components::budget::{budget_edit, budget_page, context_url};
use crate::modules::finance::services::budget::BudgetService;
use crate::platform::dates::local_today;
use crate::platform::error::AppError;
use crate::platform::forms::{encode_query, pair_get, parse_form_pairs, parse_uri_query};
use crate::platform::layout::page_layout;
use crate::AppState;

async fn get_budget(State(state): State<AppState>, uri: Uri) -> Result<Response, AppError> {
    let params = parse_uri_query(&uri);
    let month = pair_get(&params, "month").unwrap_or("").to_string();
    let view = pair_get(&params, "view").unwrap_or("monthly").to_string();
    let year = pair_get(&params, "year").unwrap_or("").to_string();
    let saved = pair_get(&params, "saved") == Some("1");
    let today = local_today();

    let result = state
        .db
        .run(
            move |conn| match BudgetService::build(conn, &month, &view, &year, today) {
                Ok(data) => Ok(Ok(data)),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            },
        )
        .await?;

    match result {
        Ok(data) => {
            let fin_mod = state.registry.get("finance");
            let page = page_layout(
                &state.registry,
                fin_mod,
                "budget",
                budget_page(&data, saved),
                None,
            );
            Ok(Html(page.into_string()).into_response())
        }
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn get_budget_edit(
    State(state): State<AppState>,
    Path(category_id): Path<i64>,
    uri: Uri,
) -> Result<Response, AppError> {
    let params = parse_uri_query(&uri);
    let month = pair_get(&params, "month").unwrap_or("").to_string();
    let view = pair_get(&params, "view").unwrap_or("monthly").to_string();
    let year = pair_get(&params, "year").unwrap_or("").to_string();
    let today = local_today();

    let result = state
        .db
        .run(move |conn| {
            let data = match BudgetService::build(conn, &month, &view, &year, today) {
                Ok(d) => d,
                Err(AppError::Validation(msg)) => return Ok(Err(msg)),
                Err(e) => return Err(e),
            };
            let cat_opt = match BudgetService::validate_category(conn, category_id) {
                Ok(c) => c,
                Err(AppError::Validation(msg)) => return Ok(Err(msg)),
                Err(e) => return Err(e),
            };
            Ok(Ok((data, cat_opt)))
        })
        .await?;

    match result {
        Ok((data, cat_opt)) => {
            let Some(budget) = data.find_budget(cat_opt) else {
                return Ok((StatusCode::BAD_REQUEST, "budget category not found").into_response());
            };
            let fin_mod = state.registry.get("finance");
            let page = page_layout(
                &state.registry,
                fin_mod,
                "budget",
                budget_edit(&data, budget),
                None,
            );
            Ok(Html(page.into_string()).into_response())
        }
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn post_save_category(
    State(state): State<AppState>,
    Path(category_id): Path<i64>,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let month = pair_get(&pairs, "month").unwrap_or("").to_string();
    let view = pair_get(&pairs, "view").unwrap_or("monthly").to_string();
    let year = pair_get(&pairs, "year").unwrap_or("").to_string();
    let period = pair_get(&pairs, "period").unwrap_or("").to_string();
    let effective_override = pair_get(&pairs, "effective_month").map(str::to_string);
    let rollover_str = pair_get(&pairs, "rollover").unwrap_or("false").to_string();
    let amount = pair_get(&pairs, "amount").unwrap_or("").to_string();
    let today = local_today();

    let result = state
        .db
        .run(move |conn| {
            let data = match BudgetService::build(conn, &month, &view, &year, today) {
                Ok(d) => d,
                Err(AppError::Validation(msg)) => return Ok(Err(msg)),
                Err(e) => return Err(e),
            };
            let effective = if period == "monthly" {
                effective_override.unwrap_or_else(|| data.month.clone())
            } else {
                data.month.clone()
            };
            let expected_year = format!("{:04}", data.year);
            if effective.get(..4) != Some(expected_year.as_str()) {
                return Ok(Err(
                    "effective month must be in the selected year".to_string()
                ));
            }
            let rollover = match rollover_str.as_str() {
                "true" => true,
                "false" => false,
                _ => return Ok(Err("invalid rollover setting".to_string())),
            };
            match BudgetService::save_category(
                conn,
                category_id,
                &effective,
                &period,
                &amount,
                rollover,
            ) {
                Ok(()) => Ok(Ok(context_url(&data))),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            }
        })
        .await?;

    match result {
        Ok(url) => Ok(Redirect::to(&format!("{url}&saved=1")).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn post_limits(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let month = pair_get(&pairs, "month").unwrap_or("").to_string();
    if month.is_empty() {
        return Ok((StatusCode::BAD_REQUEST, "budget month is required").into_response());
    }

    let mut limits: HashMap<i64, String> = HashMap::new();
    for (k, v) in &pairs {
        if let Some(rest) = k.strip_prefix("limit_") {
            let Ok(cid) = rest.parse::<i64>() else {
                return Ok((StatusCode::BAD_REQUEST, "invalid category id").into_response());
            };
            limits.insert(cid, v.clone());
        }
    }

    let month_clone = month.clone();
    let result = state
        .db
        .run(
            move |conn| match BudgetService::save_limits(conn, &month_clone, &limits) {
                Ok(()) => Ok(Ok(())),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            },
        )
        .await?;

    match result {
        Ok(()) => {
            let qs = encode_query(&[("month", month.as_str()), ("saved", "1")]);
            Ok(Redirect::to(&format!("/finance/budget?{qs}")).into_response())
        }
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/finance/budget", get(get_budget))
        .route(
            "/finance/budget/categories/{category_id}/edit",
            get(get_budget_edit),
        )
        .route(
            "/finance/budget/categories/{category_id}",
            post(post_save_category),
        )
        .route("/finance/budget/limits", post(post_limits))
}
