use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, put};
use axum::Router;

use crate::modules::finance::components::accounts::{
    account_card, account_card_edit, accounts_list, accounts_page,
};
use crate::modules::finance::models::Account;
use crate::modules::finance::services::account::AccountService;
use crate::platform::error::AppError;
use crate::platform::forms::{pair_get, parse_form_pairs};
use crate::platform::layout::page_layout;
use crate::AppState;

fn split_accounts(accts: Vec<Account>) -> (Vec<Account>, Vec<Account>) {
    accts.into_iter().partition(|a| !a.is_archived)
}

async fn get_accounts(State(state): State<AppState>) -> Result<Response, AppError> {
    let accts = state.db.run(|conn| AccountService::list(conn)).await?;
    let (active, archived) = split_accounts(accts);
    let fin_mod = state.registry.get("finance");
    let page = page_layout(
        &state.registry,
        fin_mod,
        "accounts",
        accounts_page(&active, &archived),
        None,
    );
    Ok(Html(page.into_string()).into_response())
}

async fn post_account(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let label = pair_get(&pairs, "label").unwrap_or("").to_string();
    let raw_type = pair_get(&pairs, "account_type").unwrap_or("net_worth");
    let account_type = if raw_type == "expenses" || raw_type == "net_worth" {
        raw_type.to_string()
    } else {
        "net_worth".to_string()
    };

    let result = state
        .db
        .run(
            move |conn| match AccountService::create(conn, &label, &account_type) {
                Ok(_) => Ok(Ok(AccountService::list(conn)?)),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            },
        )
        .await?;

    match result {
        Ok(accts) => {
            let (active, archived) = split_accounts(accts);
            Ok(Html(accounts_list(&active, &archived).into_string()).into_response())
        }
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn put_label(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let label = pair_get(&pairs, "label").unwrap_or("").to_string();

    let result = state
        .db
        .run(
            move |conn| match AccountService::update_label(conn, id, &label) {
                Ok(()) => Ok(Ok(AccountService::get_by_id(conn, id)?)),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            },
        )
        .await?;

    match result {
        Ok(acct) => Ok(Html(account_card(&acct).into_string()).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn put_type(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let raw_type = pair_get(&pairs, "account_type").unwrap_or("net_worth");
    let account_type = if raw_type == "expenses" || raw_type == "net_worth" {
        raw_type.to_string()
    } else {
        "net_worth".to_string()
    };

    let acct = state
        .db
        .run(move |conn| {
            AccountService::update_type(conn, id, &account_type)?;
            AccountService::get_by_id(conn, id)
        })
        .await?;
    Ok(Html(account_card(&acct).into_string()).into_response())
}

async fn put_archive(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let accts = state
        .db
        .run(move |conn| {
            AccountService::toggle_archived(conn, id)?;
            AccountService::list(conn)
        })
        .await?;
    let (active, archived) = split_accounts(accts);
    Ok(Html(accounts_list(&active, &archived).into_string()).into_response())
}

async fn delete_account(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let result = state
        .db
        .run(move |conn| match AccountService::delete(conn, id) {
            Ok(()) => Ok(Ok(())),
            Err(AppError::Validation(msg)) => Ok(Err(msg)),
            Err(e) => Err(e),
        })
        .await?;

    match result {
        Ok(()) => Ok((StatusCode::OK, "").into_response()),
        Err(msg) => Ok((StatusCode::CONFLICT, msg).into_response()),
    }
}

async fn get_list_partial(State(state): State<AppState>) -> Result<Response, AppError> {
    let accts = state.db.run(|conn| AccountService::list(conn)).await?;
    let (active, archived) = split_accounts(accts);
    Ok(Html(accounts_list(&active, &archived).into_string()).into_response())
}

async fn get_card_partial(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let acct = state
        .db
        .run(move |conn| AccountService::get_by_id(conn, id))
        .await?;
    Ok(Html(account_card(&acct).into_string()).into_response())
}

async fn get_card_edit_partial(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let acct = state
        .db
        .run(move |conn| AccountService::get_by_id(conn, id))
        .await?;
    Ok(Html(account_card_edit(&acct).into_string()).into_response())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/finance/accounts", get(get_accounts).post(post_account))
        .route("/finance/accounts/{id}/label", put(put_label))
        .route("/finance/accounts/{id}/type", put(put_type))
        .route("/finance/accounts/{id}/archive", put(put_archive))
        .route("/finance/accounts/{id}", delete(delete_account))
        .route("/finance/partials/accounts", get(get_list_partial))
        .route("/finance/partials/accounts/{id}", get(get_card_partial))
        .route(
            "/finance/partials/accounts/{id}/edit",
            get(get_card_edit_partial),
        )
}
