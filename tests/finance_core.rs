use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

use cashcompass::modules::finance::format::{parse_budget_limit, parse_cents};
use cashcompass::modules::finance::models::TransactionFilter;
use cashcompass::modules::finance::services::account::AccountService;
use cashcompass::modules::finance::services::backup::BackupService;
use cashcompass::modules::finance::services::category::CategoryService;
use cashcompass::modules::finance::services::dashboard::{
    parse_dashboard_filters, DashboardMetricsService, DEFAULT_DATE_PRESET,
};
use cashcompass::modules::finance::services::transaction::TransactionService;
use cashcompass::modules::tasks::service::TasksService;
use cashcompass::platform::db::Database;
use cashcompass::platform::error::AppError;
use cashcompass::{build_router, init_app};
use jiff::civil::Date;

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
    assert!(body.contains("/static/tailwind.css"));
    assert!(body.contains("/static/htmx.min.js"));
    assert!(!body.contains("cdn.jsdelivr.net"));
    assert!(!body.contains("unpkg.com"));
    assert!(body.contains("dashboard.js"));

    // Verify HTMX partial swap returns only #dashboard-content without full HTML shell
    let partial_resp = app
        .oneshot(
            Request::get("/finance/dashboard?date_preset=all_time")
                .header("hx-request", "true")
                .header("hx-target", "dashboard-content")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(partial_resp.status(), StatusCode::OK);
    let partial_body = String::from_utf8(
        partial_resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(partial_body.contains("id=\"dashboard-content\""));
    assert!(!partial_body.contains("<!DOCTYPE html>"));
}

#[test]
fn dashboard_metrics_default_preset_aggregation_and_tables() {
    let db = Database::open_in_memory().unwrap();
    let _state = init_app(db.clone(), true).unwrap();

    db.with_conn(|conn| {
        let accounts = AccountService::list(conn)?;
        let categories = CategoryService::list(conn)?;
        let today = Date::new(2026, 4, 15).unwrap();

        // Default preset is last_year_and_ytd (Jan 1 of previous year through end of current month)
        let default_filters = parse_dashboard_filters(&[], &accounts, &categories, today);
        assert_eq!(default_filters.date_preset, DEFAULT_DATE_PRESET);
        assert_eq!(default_filters.date_from, "2025_01_01");
        assert_eq!(default_filters.date_to, "2026_04_30");

        // Add multi-month expenses (including a refund) and net worth balances
        let exp_acct = accounts
            .iter()
            .find(|a| a.account_type == "expenses" && !a.is_archived)
            .unwrap();
        let nw_acct = accounts
            .iter()
            .find(|a| a.account_type == "net_worth" && !a.is_archived)
            .unwrap();
        let cat = &categories[0];

        // Add an earlier lookback expense in Jan 2026 (outside Feb-Apr display window)
        // so Feb 2026's trailing 12-month average includes Jan 2026 ($300 + $100) / 2 = $200.
        TransactionService::create(
            conn,
            "2026-01-10",
            "2026_01_10",
            -30000,
            "Jan lookback spend",
            Some(exp_acct.id),
            &exp_acct.label,
            Some(cat.id),
            &cat.label,
        )?;
        TransactionService::create(
            conn,
            "2026-02-10",
            "2026_02_10",
            -10000,
            "Feb spend",
            Some(exp_acct.id),
            &exp_acct.label,
            Some(cat.id),
            &cat.label,
        )?;
        TransactionService::create(
            conn,
            "2026-03-10",
            "2026_03_10",
            -25000,
            "Mar spend",
            Some(exp_acct.id),
            &exp_acct.label,
            Some(cat.id),
            &cat.label,
        )?;
        TransactionService::create(
            conn,
            "2026-03-12",
            "2026_03_12",
            5000,
            "Mar refund",
            Some(exp_acct.id),
            &exp_acct.label,
            Some(cat.id),
            &cat.label,
        )?;
        TransactionService::create(
            conn,
            "2026-03-01",
            "2026_03_01",
            100000,
            "Mar deposit",
            Some(nw_acct.id),
            &nw_acct.label,
            None,
            "",
        )?;
        TransactionService::create(
            conn,
            "2026-04-01",
            "2026_04_01",
            25000,
            "Apr growth",
            Some(nw_acct.id),
            &nw_acct.label,
            None,
            "",
        )?;

        let params = vec![
            ("date_preset".to_string(), "custom".to_string()),
            ("date_from".to_string(), "2026-02-01".to_string()),
            ("date_to".to_string(), "2026-04-30".to_string()),
        ];
        let vm = DashboardMetricsService::build(conn, &params, &accounts, &categories, today)?;

        // Category table months are newest-first, and drill-down link targets /finance/transactions
        assert_eq!(vm.cat_months.first().map(String::as_str), Some("Mar '26"));
        assert_eq!(vm.cat_months.last().map(String::as_str), Some("Feb '26"));
        assert_eq!(vm.cat_footer_totals.len(), vm.cat_months.len());
        assert!(!vm.cat_footer_total.is_empty());
        assert!(vm.cat_month_rows[0]
            .drilldown_href
            .starts_with("/finance/transactions?account_type=expenses&category_id="));

        // First displayed expense bar (Feb '26) trailing avg includes Jan '26 lookback ($300 + $100)/2 = $200
        assert_eq!(vm.expense_bars[0].month, "Feb '26");
        assert_eq!(vm.expense_bars[0].trailing_avg_fmt, "$200.00");

        // Net worth table months are newest-first with MoM delta, sorted by latest balance descending
        assert_eq!(
            vm.nw_table_months.first().map(String::as_str),
            Some("Apr '26")
        );
        assert_eq!(
            vm.nw_table_months.last().map(String::as_str),
            Some("Feb '26")
        );
        assert_eq!(vm.nw_footer_balances.len(), vm.nw_table_months.len());
        assert_eq!(vm.nw_footer_mom_delta, "+$250.00");
        assert_eq!(vm.nw_footer_mom_positive, Some(true));
        assert!(vm.net_worth_mom_subtitle.contains("+$250.00"));
        assert_eq!(vm.nw_table_rows[0].label, nw_acct.label);

        Ok(())
    })
    .unwrap();
}
