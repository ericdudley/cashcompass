use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Account {
    pub id: i64,
    pub uid: String,
    pub label: String,
    pub account_type: String,
    pub is_archived: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Category {
    pub id: i64,
    pub uid: String,
    pub label: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct AnnualIncome {
    pub id: i64,
    pub uid: String,
    pub tax_year: i64,
    pub gross_income_cents: i64,
    pub federal_tax_cents: i64,
    pub state_tax_cents: i64,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

impl AnnualIncome {
    pub fn after_tax_income_cents(&self) -> i64 {
        self.gross_income_cents - self.federal_tax_cents - self.state_tax_cents
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Transaction {
    pub id: i64,
    pub uid: String,
    pub iso8601: String,
    pub date: String,
    pub amount: i64,
    pub label: String,
    pub account_id: Option<i64>,
    pub account_uid: Option<String>,
    pub account_label: String,
    pub category_id: Option<i64>,
    pub category_uid: Option<String>,
    pub category_label: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Default)]
pub struct TransactionFilter {
    pub date_from: String,
    pub date_to: String,
    pub label: String,
    pub account_ids: Vec<i64>,
    pub category_ids: Vec<i64>,
    pub account_type: String,
}

#[derive(Clone, Debug, Default)]
pub struct MonthSum {
    pub month: String,
    pub amount: i64,
}

#[derive(Clone, Debug, Default)]
pub struct ExpenseMonthCategoryTotal {
    pub month: String,
    pub category_id: Option<i64>,
    pub category_label: String,
    pub total_cents: i64,
    pub positive_cents: i64,
}

#[derive(Clone, Debug, Default)]
pub struct AccountMonthBalance {
    pub account_id: i64,
    pub account_label: String,
    pub month: String,
    pub balance: i64,
}

#[derive(Clone, Debug, Default)]
pub struct CategoryTotal {
    pub category_id: Option<i64>,
    pub label: String,
    pub spending: i64,
    pub credits: i64,
    pub count: i64,
}

impl CategoryTotal {
    pub fn net_expenses(&self) -> i64 {
        self.spending - self.credits
    }
}

#[derive(Clone, Debug, Default)]
pub struct CategoryBreakdown {
    pub rows: Vec<CategoryTotal>,
    pub spending: i64,
    pub credits: i64,
    pub count: i64,
}

impl CategoryBreakdown {
    pub fn net_expenses(&self) -> i64 {
        self.spending - self.credits
    }
}

#[derive(Clone, Debug, Default)]
pub struct MonthlyBudget {
    pub month: String,
    pub category_id: Option<i64>,
    pub amount_cents: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct BudgetPlan {
    pub year: i64,
    pub category_id: Option<i64>,
    pub period: String,
    pub annual_amount_cents: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct MonthlyRolloverChange {
    pub month: String,
    pub category_id: Option<i64>,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct RecommendationResult {
    pub category_id: Option<i64>,
    pub category_label: String,
    pub rationale: String,
}

impl RecommendationResult {
    pub fn has_recommendation(&self) -> bool {
        self.category_id.is_some() && !self.category_label.is_empty()
    }
}
