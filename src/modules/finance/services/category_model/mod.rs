pub mod features;
pub mod solver;

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Instant;

use jiff::Zoned;
use rusqlite::Connection;

use crate::modules::finance::models::{Account, Category, RecommendationResult};
use crate::modules::finance::services::category_model::features::{
    parse_calendar_date, time_decay_weights, FeaturePipeline, InferenceInput, TrainingRecord,
    HALF_LIFE_DAYS,
};
use crate::modules::finance::services::category_model::solver::MultinomialLogisticRegression;
use crate::modules::finance::services::category_recommendation::CategoryRecommender;
use crate::platform::dates::local_timezone;
use crate::platform::db::Database;
use crate::platform::error::AppError;

pub const DEFAULT_C: f64 = 3.0;
pub const TRAINING_HOUR: i8 = 3;

#[derive(Clone, Debug)]
pub struct TrainedModel {
    pub classes: Vec<String>,
    pub pipeline: FeaturePipeline,
    pub classifier: MultinomialLogisticRegression,
}

impl TrainedModel {
    pub fn predict_proba(&self, input: &InferenceInput<'_>) -> Vec<f64> {
        let row = self.pipeline.transform(input);
        self.classifier.predict_proba(&row)
    }
}

pub fn load_training_snapshot(conn: &Connection) -> Result<Vec<TrainingRecord>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT t.uid AS transaction_id,
                COALESCE(NULLIF(t.iso8601, ''), REPLACE(t.yyyy_mm_dd, '_', '-')) AS occurred_at,
                t.label,
                t.amount AS amount_cents,
                a.uid AS account_id,
                a.account_type,
                c.uid AS category_id
         FROM transactions t
         JOIN accounts a ON a.id = t.account_id
         JOIN categories c ON c.id = t.category_id
         WHERE a.account_type = 'expenses'
         ORDER BY t.id",
    )?;

    let raw_rows: Vec<(String, String, String, i64, String, String, String)> = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>("transaction_id")?,
                row.get::<_, String>("occurred_at")?,
                row.get::<_, String>("label")?,
                row.get::<_, i64>("amount_cents")?,
                row.get::<_, String>("account_id")?,
                row.get::<_, String>("account_type")?,
                row.get::<_, String>("category_id")?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut valid = Vec::with_capacity(raw_rows.len());
    for (
        transaction_id,
        occurred_raw,
        label,
        amount_cents,
        account_id,
        account_type,
        category_id,
    ) in raw_rows
    {
        if account_type != "expenses" || account_id.is_empty() || category_id.is_empty() {
            continue;
        }
        let Some(occurred_at) = parse_calendar_date(&occurred_raw) else {
            continue;
        };
        valid.push(TrainingRecord {
            transaction_id,
            occurred_at,
            label,
            amount_cents,
            account_id,
            account_type,
            category_id,
        });
    }
    Ok(valid)
}

pub fn train_model(
    records: &[TrainingRecord],
) -> Result<(Option<TrainedModel>, usize, usize), String> {
    let classes: Vec<String> = records
        .iter()
        .map(|r| r.category_id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if classes.len() < 2 {
        return Ok((None, records.len(), classes.len()));
    }

    let class_to_idx: HashMap<&str, usize> = classes
        .iter()
        .enumerate()
        .map(|(i, c)| (c.as_str(), i))
        .collect();
    let labels: Vec<usize> = records
        .iter()
        .map(|r| class_to_idx[r.category_id.as_str()])
        .collect();

    let (pipeline, rows) = FeaturePipeline::fit_transform(records);
    let weights = time_decay_weights(records, HALF_LIFE_DAYS);

    let classifier = MultinomialLogisticRegression::fit(
        &rows,
        &labels,
        &weights,
        classes.len(),
        pipeline.num_features,
        DEFAULT_C,
        1000,
    )?;

    let model = TrainedModel {
        classes,
        pipeline,
        classifier,
    };

    // Sanity check probabilities on first row
    let first = &records[0];
    let probs = model.predict_proba(&InferenceInput {
        occurred_at: first.occurred_at,
        label: &first.label,
        amount_cents: first.amount_cents,
        account_id: &first.account_id,
        account_type: &first.account_type,
    });
    let sum: f64 = probs.iter().sum();
    if !probs.iter().all(|p| p.is_finite()) || (sum - 1.0).abs() > 1e-4 {
        return Err("Invalid model probabilities.".to_string());
    }

    let n_classes = model.classes.len();
    Ok((Some(model), records.len(), n_classes))
}

pub struct LocalCategoryRecommender {
    db: Database,
    model: RwLock<Option<Arc<TrainedModel>>>,
    generation: AtomicU64,
    fit_lock: tokio::sync::Mutex<()>,
}

impl LocalCategoryRecommender {
    pub fn new(db: Database) -> Arc<Self> {
        Arc::new(Self {
            db,
            model: RwLock::new(None),
            generation: AtomicU64::new(0),
            fit_lock: tokio::sync::Mutex::new(()),
        })
    }

    pub fn is_ready(&self) -> bool {
        self.model.read().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    pub fn invalidate(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut guard) = self.model.write() {
            *guard = None;
        }
    }

    /// Synchronous training helper (used by `/dev/reset` and unit tests).
    pub fn retrain_sync(&self) -> bool {
        let gen_at_start = self.generation.load(Ordering::SeqCst);
        let started = Instant::now();
        let snapshot = match self.db.with_conn(|conn| load_training_snapshot(conn)) {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("Category snapshot failed: {e}");
                return false;
            }
        };
        match train_model(&snapshot) {
            Ok((trained, row_count, category_count)) => {
                if self.generation.load(Ordering::SeqCst) != gen_at_start {
                    return false;
                }
                let ready = trained.is_some();
                if let Ok(mut guard) = self.model.write() {
                    *guard = trained.map(Arc::new);
                }
                tracing::info!(
                    "Category training status={} rows={} categories={} duration_seconds={:.3}",
                    if ready { "ready" } else { "insufficient_data" },
                    row_count,
                    category_count,
                    started.elapsed().as_secs_f64()
                );
                ready
            }
            Err(_) => {
                tracing::error!(
                    "Category training failed duration_seconds={:.3}",
                    started.elapsed().as_secs_f64()
                );
                false
            }
        }
    }

    pub async fn retrain(self: &Arc<Self>) -> bool {
        let gen_at_start = self.generation.load(Ordering::SeqCst);
        let _guard = self.fit_lock.lock().await;
        if self.generation.load(Ordering::SeqCst) != gen_at_start {
            return false;
        }
        let me = Arc::clone(self);
        tokio::task::spawn_blocking(move || me.retrain_sync())
            .await
            .unwrap_or(false)
    }

    pub fn spawn_background_retrain(self: &Arc<Self>) {
        let me = Arc::clone(self);
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                me.retrain().await;
            });
        } else {
            me.retrain_sync();
        }
    }

    pub fn start_scheduler(self: &Arc<Self>) {
        let me = Arc::clone(self);
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            // Startup background training
            let startup_me = Arc::clone(&me);
            handle.spawn(async move {
                startup_me.retrain().await;
            });

            // Nightly 3 AM local time training loop
            handle.spawn(async move {
                let tz = local_timezone();
                let now = Zoned::now().with_time_zone(tz.clone());
                let mut last_nightly_date = if now.hour() >= TRAINING_HOUR {
                    Some(now.date())
                } else {
                    None
                };

                let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
                loop {
                    interval.tick().await;
                    let current = Zoned::now().with_time_zone(tz.clone());
                    if current.hour() >= TRAINING_HOUR && last_nightly_date != Some(current.date())
                    {
                        last_nightly_date = Some(current.date());
                        me.retrain().await;
                    }
                }
            });
        }
    }
}

impl CategoryRecommender for LocalCategoryRecommender {
    fn is_enabled(&self) -> bool {
        true
    }

    fn recommend_category(
        &self,
        date: &str,
        amount_cents: i64,
        label: &str,
        categories: &[Category],
        account: Option<&Account>,
    ) -> RecommendationResult {
        let model = match self.model.read() {
            Ok(guard) => guard.clone(),
            Err(_) => None,
        };
        let Some(model) = model else {
            return RecommendationResult::default();
        };
        let Some(acct) = account else {
            return RecommendationResult::default();
        };
        if acct.account_type != "expenses" || acct.uid.is_empty() {
            return RecommendationResult::default();
        }
        if label.trim().is_empty() || amount_cents == 0 {
            return RecommendationResult::default();
        }
        let Some(occurred_at) = parse_calendar_date(date) else {
            return RecommendationResult::default();
        };

        let probs = model.predict_proba(&InferenceInput {
            occurred_at,
            label,
            amount_cents,
            account_id: &acct.uid,
            account_type: &acct.account_type,
        });

        let allowed: HashMap<&str, &Category> = categories
            .iter()
            .filter(|c| !c.uid.is_empty())
            .map(|c| (c.uid.as_str(), c))
            .collect();

        let mut indices: Vec<usize> = (0..probs.len()).collect();
        indices.sort_by(|&a, &b| probs[b].total_cmp(&probs[a]).then_with(|| a.cmp(&b)));

        for idx in indices {
            if let Some(uid) = model.classes.get(idx) {
                if let Some(cat) = allowed.get(uid.as_str()) {
                    return RecommendationResult {
                        category_id: Some(cat.id),
                        category_label: cat.label.clone(),
                        rationale: String::new(),
                    };
                }
            }
        }

        RecommendationResult::default()
    }

    fn rebuild(&self) {
        self.invalidate();
        let db = self.db.clone();
        // Spawn background retrain when inside Tokio runtime, or run inline in sync contexts.
        let gen_at_start = self.generation.load(Ordering::SeqCst);
        let started = Instant::now();
        if let Ok(snapshot) = db.with_conn(|conn| load_training_snapshot(conn)) {
            if let Ok((trained, row_count, category_count)) = train_model(&snapshot) {
                if self.generation.load(Ordering::SeqCst) == gen_at_start {
                    let ready = trained.is_some();
                    if let Ok(mut guard) = self.model.write() {
                        *guard = trained.map(Arc::new);
                    }
                    tracing::info!(
                        "Category training status={} rows={} categories={} duration_seconds={:.3}",
                        if ready { "ready" } else { "insufficient_data" },
                        row_count,
                        category_count,
                        started.elapsed().as_secs_f64()
                    );
                }
            }
        }
    }
}
