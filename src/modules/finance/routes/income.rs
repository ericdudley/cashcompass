use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, put};
use axum::Router;

use crate::modules::finance::components::income::{
    annual_income_card, annual_income_card_edit, annual_income_list, annual_income_page,
};
use crate::modules::finance::format::parse_cents;
use crate::modules::finance::services::annual_income::AnnualIncomeService;
use crate::platform::error::AppError;
use crate::platform::forms::{pair_get, parse_form_pairs};
use crate::platform::layout::page_layout;
use crate::AppState;

fn parse_income_form(pairs: &[(String, String)]) -> Result<(i64, i64, i64, i64, String), String> {
    let tax_year: i64 = pair_get(pairs, "tax_year")
        .unwrap_or("")
        .trim()
        .parse()
        .map_err(|_| "tax year must be a number".to_string())?;

    let parse_money = |field: &str, label: &str, default: &str| -> Result<i64, String> {
        let raw = pair_get(pairs, field)
            .filter(|s| !s.is_empty())
            .unwrap_or(default);
        parse_cents(raw).map_err(|_| format!("{label} must be a valid amount"))
    };

    let gross = parse_money("gross_income", "gross income", "")?;
    let fed = parse_money("federal_tax", "federal tax", "0")?;
    let state_tax = parse_money("state_tax", "state tax", "0")?;
    let notes = pair_get(pairs, "notes").unwrap_or("").to_string();
    Ok((tax_year, gross, fed, state_tax, notes))
}

async fn get_income(State(state): State<AppState>) -> Result<Response, AppError> {
    let incomes = state.db.run(|conn| AnnualIncomeService::list(conn)).await?;
    let fin_mod = state.registry.get("finance");
    let page = page_layout(
        &state.registry,
        fin_mod,
        "income",
        annual_income_page(&incomes),
        None,
    );
    Ok(Html(page.into_string()).into_response())
}

async fn post_income(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let (tax_year, gross, fed, state_tax, notes) = match parse_income_form(&pairs) {
        Ok(v) => v,
        Err(msg) => return Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    };

    let result = state
        .db
        .run(move |conn| {
            match AnnualIncomeService::create(conn, tax_year, gross, fed, state_tax, &notes) {
                Ok(_) => Ok(Ok(AnnualIncomeService::list(conn)?)),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            }
        })
        .await?;

    match result {
        Ok(incomes) => Ok(Html(annual_income_list(&incomes).into_string()).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn put_income(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let (tax_year, gross, fed, state_tax, notes) = match parse_income_form(&pairs) {
        Ok(v) => v,
        Err(msg) => return Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    };

    let result = state
        .db
        .run(move |conn| {
            match AnnualIncomeService::update(conn, id, tax_year, gross, fed, state_tax, &notes) {
                Ok(_) => Ok(Ok(AnnualIncomeService::list(conn)?)),
                Err(AppError::Validation(msg) | AppError::NotFound(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            }
        })
        .await?;

    match result {
        Ok(incomes) => Ok(Html(annual_income_list(&incomes).into_string()).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn delete_income(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let result = state
        .db
        .run(move |conn| match AnnualIncomeService::delete(conn, id) {
            Ok(()) => Ok(Ok(AnnualIncomeService::list(conn)?)),
            Err(AppError::NotFound(msg)) => Ok(Err(msg)),
            Err(e) => Err(e),
        })
        .await?;

    match result {
        Ok(incomes) => Ok(Html(annual_income_list(&incomes).into_string()).into_response()),
        Err(msg) => Ok((StatusCode::NOT_FOUND, msg).into_response()),
    }
}

async fn get_card_partial(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let inc = state
        .db
        .run(move |conn| AnnualIncomeService::get_by_id(conn, id))
        .await?;
    Ok(Html(annual_income_card(&inc).into_string()).into_response())
}

async fn get_card_edit_partial(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let inc = state
        .db
        .run(move |conn| AnnualIncomeService::get_by_id(conn, id))
        .await?;
    Ok(Html(annual_income_card_edit(&inc).into_string()).into_response())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/finance/income", get(get_income).post(post_income))
        .route(
            "/finance/income/{id}",
            put(put_income).delete(delete_income),
        )
        .route("/finance/partials/income/{id}", get(get_card_partial))
        .route(
            "/finance/partials/income/{id}/edit",
            get(get_card_edit_partial),
        )
}
