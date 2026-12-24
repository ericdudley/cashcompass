pub mod modules;
pub mod platform;

use std::sync::Arc;

use axum::routing::{get, post};
use axum::Router;

use crate::modules::finance::services::category_model::LocalCategoryRecommender;
use crate::modules::finance::services::category_recommendation::CategoryRecommender;
use crate::modules::{finance, tasks};
use crate::platform::assets::{get_favicon, get_static};
use crate::platform::db::Database;
use crate::platform::dev::post_dev_reset;
use crate::platform::error::AppError;
use crate::platform::hub::get_hub_home;
use crate::platform::module::ModuleRegistry;
use crate::platform::settings::get_hub_settings;

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub registry: ModuleRegistry,
    pub dev_mode: bool,
    pub recommender: Arc<dyn CategoryRecommender>,
}

async fn get_healthz() -> &'static str {
    "ok"
}

pub fn init_app(db: Database, dev_mode: bool) -> Result<AppState, AppError> {
    let mut registry = ModuleRegistry::new("Cash Compass");
    registry.add(finance::module_descriptor());
    registry.add(tasks::module_descriptor());

    finance::init(&db)?;
    tasks::init(&db)?;

    let local_recommender = LocalCategoryRecommender::new(db.clone());
    local_recommender.start_scheduler();

    let rec_for_reset = Arc::clone(&local_recommender);
    registry.add_reset_hook(move |target_db| {
        finance::reset(target_db)?;
        rec_for_reset.rebuild();
        Ok(())
    });
    registry.add_reset_hook(tasks::reset);

    let recommender: Arc<dyn CategoryRecommender> = local_recommender;

    Ok(AppState {
        db,
        registry,
        dev_mode,
        recommender,
    })
}

pub fn build_router(state: AppState) -> Router {
    let mut router = Router::new()
        .route("/healthz", get(get_healthz))
        .route("/", get(get_hub_home))
        .route("/settings", get(get_hub_settings))
        .route("/static/{*path}", get(get_static))
        .route("/favicon.ico", get(get_favicon))
        .merge(finance::router())
        .merge(tasks::router());

    if state.dev_mode {
        router = router.route("/dev/reset", post(post_dev_reset));
    }

    router.with_state(state)
}
