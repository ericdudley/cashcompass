pub mod components;
pub mod format;
pub mod models;
pub mod repository;
pub mod routes;
pub mod seed;
pub mod services;

use axum::Router;

use crate::platform::db::Database;
use crate::platform::error::AppError;
use crate::platform::module::{ModuleDescriptor, NavItem};
use crate::AppState;

pub const MIGRATIONS: &[(&str, &str)] = &[
    ("0001-initial", include_str!("migrations/0001-initial.sql")),
    (
        "0002-stable-uids",
        include_str!("migrations/0002-stable-uids.sql"),
    ),
    (
        "0003-annual-income",
        include_str!("migrations/0003-annual-income.sql"),
    ),
    (
        "0004-monthly-budgets",
        include_str!("migrations/0004-monthly-budgets.sql"),
    ),
    (
        "0005-recurring-budgets",
        include_str!("migrations/0005-recurring-budgets.sql"),
    ),
    (
        "0006-budget-plans",
        include_str!("migrations/0006-budget-plans.sql"),
    ),
];

pub fn module_descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        id: "finance",
        name: "Finance",
        description: "Track accounts, transactions, budgets, annual income, and cash flow.",
        base_path: "/finance",
        entry_path: "/finance/dashboard",
        nav_items: vec![
            NavItem {
                id: "dashboard",
                label: "Dashboard",
                href: "/finance/dashboard",
            },
            NavItem {
                id: "flow",
                label: "Flow",
                href: "/finance/flow",
            },
            NavItem {
                id: "budget",
                label: "Budget",
                href: "/finance/budget",
            },
            NavItem {
                id: "income",
                label: "Annual Income",
                href: "/finance/income",
            },
            NavItem {
                id: "accounts",
                label: "Accounts",
                href: "/finance/accounts",
            },
            NavItem {
                id: "categories",
                label: "Categories",
                href: "/finance/categories",
            },
            NavItem {
                id: "transactions",
                label: "Transactions",
                href: "/finance/transactions",
            },
            NavItem {
                id: "settings",
                label: "Settings",
                href: "/finance/settings",
            },
        ],
        styles: vec!["finance.css"],
        scripts: vec![
            "dashboard.js",
            "budget.js",
            "transaction-filters.js",
            "transaction-form.js",
        ],
        badge: "",
    }
}

pub fn init(db: &Database) -> Result<(), AppError> {
    // Finance retains migration_namespace = None for backwards compatibility with existing DBs.
    db.run_migrations(MIGRATIONS, None)?;
    db.with_conn(|conn| {
        seed::seed_if_empty(conn)?;
        Ok(())
    })
}

pub fn reset(db: &Database) -> Result<(), AppError> {
    db.with_conn(seed::reset_finance_tables)
}

pub fn router() -> Router<AppState> {
    routes::router()
}
