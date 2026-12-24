use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, put};
use axum::Router;

use crate::modules::finance::components::categories::{
    categories_list, categories_page, category_card, category_card_edit,
};
use crate::modules::finance::services::category::CategoryService;
use crate::platform::error::AppError;
use crate::platform::forms::{pair_get, parse_form_pairs};
use crate::platform::layout::page_layout;
use crate::AppState;

async fn get_categories(State(state): State<AppState>) -> Result<Response, AppError> {
    let cats = state.db.run(|conn| CategoryService::list(conn)).await?;
    let fin_mod = state.registry.get("finance");
    let page = page_layout(
        &state.registry,
        fin_mod,
        "categories",
        categories_page(&cats),
        None,
    );
    Ok(Html(page.into_string()).into_response())
}

async fn post_category(State(state): State<AppState>, body: Bytes) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let label = pair_get(&pairs, "label").unwrap_or("").to_string();

    let result = state
        .db
        .run(move |conn| match CategoryService::create(conn, &label) {
            Ok(_) => Ok(Ok(CategoryService::list(conn)?)),
            Err(AppError::Validation(msg)) => Ok(Err(msg)),
            Err(e) => Err(e),
        })
        .await?;

    match result {
        Ok(cats) => Ok(Html(categories_list(&cats).into_string()).into_response()),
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
            move |conn| match CategoryService::update_label(conn, id, &label) {
                Ok(()) => Ok(Ok(CategoryService::get_by_id(conn, id)?)),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            },
        )
        .await?;

    match result {
        Ok(cat) => Ok(Html(category_card(&cat).into_string()).into_response()),
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn delete_category(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    state
        .db
        .run(move |conn| CategoryService::delete(conn, id))
        .await?;
    Ok((StatusCode::OK, "").into_response())
}

async fn get_list_partial(State(state): State<AppState>) -> Result<Response, AppError> {
    let cats = state.db.run(|conn| CategoryService::list(conn)).await?;
    Ok(Html(categories_list(&cats).into_string()).into_response())
}

async fn get_card_partial(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let cat = state
        .db
        .run(move |conn| CategoryService::get_by_id(conn, id))
        .await?;
    Ok(Html(category_card(&cat).into_string()).into_response())
}

async fn get_card_edit_partial(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let cat = state
        .db
        .run(move |conn| CategoryService::get_by_id(conn, id))
        .await?;
    Ok(Html(category_card_edit(&cat).into_string()).into_response())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/finance/categories",
            get(get_categories).post(post_category),
        )
        .route("/finance/categories/{id}/label", put(put_label))
        .route("/finance/categories/{id}", delete(delete_category))
        .route("/finance/partials/categories", get(get_list_partial))
        .route("/finance/partials/categories/{id}", get(get_card_partial))
        .route(
            "/finance/partials/categories/{id}/edit",
            get(get_card_edit_partial),
        )
}
