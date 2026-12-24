use crate::modules::finance::models::{Account, Category, RecommendationResult};

/// Trait for category recommendation. Phase 2 wires a no-op stub; Phase 3 swaps in
/// the pure-Rust TF-IDF + L2 multinomial logistic regression engine.
pub trait CategoryRecommender: Send + Sync {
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
    ) -> RecommendationResult;

    fn rebuild(&self) {}
}

#[derive(Default)]
pub struct StubCategoryRecommender;

impl CategoryRecommender for StubCategoryRecommender {
    fn is_enabled(&self) -> bool {
        true
    }

    fn recommend_category(
        &self,
        _date: &str,
        _amount_cents: i64,
        _label: &str,
        _categories: &[Category],
        _account: Option<&Account>,
    ) -> RecommendationResult {
        RecommendationResult::default()
    }
}
