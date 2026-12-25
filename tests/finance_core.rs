use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use cashcompass::modules::finance::format::{parse_budget_limit, parse_cents};
use cashcompass::modules::finance::models::TransactionFilter;
use cashcompass::modules::finance::services::account::AccountService;
use cashcompass::modules::finance::services::backup::BackupService;
use cashcompass::modules::finance::services::category::CategoryService;
use cashcompass::modules::finance::services::transaction::TransactionService;
use cashcompass::modules::tasks::service::TasksService;
use cashcompass::platform::db::Database;
use cashcompass::platform::error::AppError;
use cashcompass::{build_router, init_app};

#[test]
fn format_parse_cents_and_budget_limits() {
    assert_eq!(parse_cents("12.34").unwrap(), 1234);
    assert_eq!(parse_cents("$1,234.56").unwrap(), 123456);
    assert_eq!(parse_cents("-0.05").unwrap(), -5);
    assert_eq!(parse_cents("1.005").unwrap(), 101); // ROUND_HALF_UP
    assert!(parse_cents("abc").is_err());
    assert!(parse_cents("").is_err());

    assert_eq!(parse_budget_limit("").unwrap(), None);
    assert_eq!(parse_budget_limit("0").unwrap(), Some(0));
    assert_eq!(parse_budget_limit("250.50").unwrap(), Some(25050));
    assert!(parse_budget_limit("-10").is_err());
    assert!(parse_budget_limit("10.123").is_err());
}

#[test]
fn finance_invariants_and_backup_isolation() {
    let db = Database::open_in_memory().unwrap();
    let _state = init_app(db.clone(), true).unwrap();

    // 1. Verify unprefixed Finance migration keys
    let finance_mig_count: i64 = db
        .with_conn(|conn| {
            Ok(conn.query_row(
                "SELECT COUNT(1) FROM schema_migrations WHERE version IN (
                    '0001-initial', '0002-stable-uids', '0003-annual-income',
                    '0004-monthly-budgets', '0005-recurring-budgets', '0006-budget-plans'
                )",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(finance_mig_count, 6);

    db.with_conn(|conn| {
        // Save a scratchpad note to verify Finance backup/restore never touches tasks_* tables
        let sp =
            TasksService::save_scratchpad(conn, "Must survive finance restore", Some(1), false)
                .unwrap();
        assert_eq!(sp.version, 2);

        let accts = AccountService::list(conn)?;
        let daily = accts.iter().find(|a| a.label == "Daily Expenses").unwrap();
        let cats = CategoryService::list(conn)?;
        let groc = cats.iter().find(|c| c.label == "Groceries").unwrap();

        // 2. Deleting an account with transactions must fail
        assert!(matches!(
            AccountService::delete(conn, daily.id),
            Err(AppError::Validation(_))
        ));

        // 3. Renaming an account must sync transactions.account_label
        AccountService::update_label(conn, daily.id, "Everyday Card")?;
        let txns = TransactionService::list(conn, &TransactionFilter::default())?;
        assert!(txns
            .iter()
            .filter(|t| t.account_id == Some(daily.id))
            .all(|t| t.account_label == "Everyday Card"));

        // 4. Renaming a category must sync transactions.category_label
        CategoryService::update_label(conn, groc.id, "Supermarket")?;
        let txns = TransactionService::list(conn, &TransactionFilter::default())?;
        assert!(txns
            .iter()
            .filter(|t| t.category_id == Some(groc.id))
            .all(|t| t.category_label == "Supermarket"));

        // 5. Export backup, delete category, verify category cleared on transactions
        let backup_json = BackupService::export_backup_json(conn)?;
        CategoryService::delete(conn, groc.id)?;
        let txns = TransactionService::list(conn, &TransactionFilter::default())?;
        assert!(txns.iter().all(|t| t.category_id != Some(groc.id)));
        let weekly_shop = txns.iter().find(|t| t.label == "Weekly shop").unwrap();
        assert_eq!(weekly_shop.category_id, None);
        assert_eq!(weekly_shop.category_label, "");

        // 6. Restore backup: restores Supermarket category AND leaves tasks_scratchpad untouched
        let payload = BackupService::parse_backup_upload(backup_json.as_bytes())?;
        BackupService::restore_backup(conn, &payload)?;
        let restored_cats = CategoryService::list(conn)?;
        assert!(restored_cats.iter().any(|c| c.label == "Supermarket"));

        let sp_after = TasksService::get_scratchpad(conn).unwrap();
        assert_eq!(sp_after.content, "Must survive finance restore");
        assert_eq!(sp_after.version, 2);

        Ok(())
    })
    .unwrap();
}

#[tokio::test]
async fn legacy_finance_redirects_preserve_query_strings() {
    let db = Database::open_in_memory().unwrap();
    let state = init_app(db, true).unwrap();
    let app = build_router(state);

    let resp = app
        .clone()
        .oneshot(
            Request::get("/transactions?account_type=net_worth")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(resp.status().is_redirection());
    assert_eq!(
        resp.headers().get(header::LOCATION).unwrap(),
        "/finance/transactions?account_type=net_worth"
    );

    let resp = app
        .clone()
        .oneshot(
            Request::get("/finance/dashboard")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(body.contains("Dashboard"));
    assert!(body.contains("finance.css"));
}
