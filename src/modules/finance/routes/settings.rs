use axum::extract::{Multipart, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use jiff::Timestamp;
use serde::Deserialize;

use crate::modules::finance::components::settings::settings_page;
use crate::modules::finance::services::backup::BackupService;
use crate::modules::finance::services::budget::BudgetService;
use crate::platform::error::AppError;
use crate::platform::forms::encode_query;
use crate::platform::layout::page_layout;
use crate::AppState;

#[derive(Deserialize, Default)]
struct SettingsQuery {
    #[serde(default)]
    imported: String,
    #[serde(default)]
    error: String,
    #[serde(default)]
    reset: String,
}

async fn get_settings(
    State(state): State<AppState>,
    Query(q): Query<SettingsQuery>,
) -> Result<Response, AppError> {
    let fin_mod = state.registry.get("finance");
    let page = page_layout(
        &state.registry,
        fin_mod,
        "settings",
        settings_page(&q.imported, &q.error, state.dev_mode, q.reset == "1"),
        None,
    );
    Ok(Html(page.into_string()).into_response())
}

fn redirect_settings_error(msg: &str) -> Response {
    let qs = encode_query(&[("error", msg)]);
    Redirect::to(&format!("/finance/settings?{qs}")).into_response()
}

async fn post_import_backup(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() == Some("file") {
            match field.bytes().await {
                Ok(b) => {
                    file_bytes = Some(b.to_vec());
                    break;
                }
                Err(e) => {
                    return Ok(redirect_settings_error(&format!(
                        "backup restore failed: {e}"
                    )))
                }
            }
        }
    }

    let Some(content) = file_bytes else {
        return Ok(redirect_settings_error("no file uploaded"));
    };

    let payload = match BackupService::parse_backup_upload(&content) {
        Ok(p) => p,
        Err(AppError::Validation(msg)) => return Ok(redirect_settings_error(&msg)),
        Err(e) => {
            return Ok(redirect_settings_error(&format!(
                "backup restore failed: {e}"
            )))
        }
    };

    let res = state
        .db
        .run(
            move |conn| match BackupService::restore_backup(conn, &payload) {
                Ok(()) => Ok(Ok(())),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Ok(Err(format!("backup restore failed: {e}"))),
            },
        )
        .await?;

    match res {
        Ok(()) => {
            state.recommender.rebuild();
            Ok(Redirect::to("/finance/settings?imported=backup").into_response())
        }
        Err(msg) => Ok(redirect_settings_error(&msg)),
    }
}

async fn get_export_backup(State(state): State<AppState>) -> Result<Response, AppError> {
    let json_body = state
        .db
        .run(|conn| BackupService::export_backup_json(conn))
        .await?;
    let today = Timestamp::now().strftime("%Y-%m-%d").to_string();
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!(r#"attachment; filename="cashcompass-backup-{today}.json""#),
            ),
        ],
        json_body,
    )
        .into_response())
}

async fn get_export_transactions_csv(State(state): State<AppState>) -> Result<Response, AppError> {
    let csv_body = state
        .db
        .run(|conn| BackupService::export_transactions_csv(conn))
        .await?;
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv".to_string()),
            (
                header::CONTENT_DISPOSITION,
                r#"attachment; filename="transactions.csv""#.to_string(),
            ),
        ],
        csv_body,
    )
        .into_response())
}

async fn post_reset_database(State(state): State<AppState>) -> Result<Response, AppError> {
    if !state.dev_mode {
        return Ok((StatusCode::FORBIDDEN, "not available").into_response());
    }

    state
        .db
        .run(|conn| {
            BudgetService::clear_limits(conn)?;
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM annual_incomes", [])?;
            tx.execute("DELETE FROM transactions", [])?;
            tx.execute("DELETE FROM categories", [])?;
            tx.execute("DELETE FROM accounts", [])?;
            tx.commit()?;
            Ok(())
        })
        .await?;

    state.recommender.rebuild();
    Ok(Redirect::to("/finance/settings?reset=1").into_response())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/finance/settings", get(get_settings))
        .route("/finance/settings/import/backup", post(post_import_backup))
        .route("/finance/settings/export/backup", get(get_export_backup))
        .route(
            "/finance/settings/export/transactions.csv",
            get(get_export_transactions_csv),
        )
        .route(
            "/finance/settings/reset-database",
            post(post_reset_database),
        )
}
