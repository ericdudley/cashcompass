use axum::extract::State;

use crate::platform::error::AppError;
use crate::AppState;

pub async fn post_dev_reset(State(state): State<AppState>) -> Result<&'static str, AppError> {
    state.registry.reset_all(&state.db).await?;
    Ok("ok")
}
