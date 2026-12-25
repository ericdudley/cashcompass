use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use jiff::civil::Date;
use tower::ServiceExt;

use cashcompass::modules::finance::models::{Account, Category};
use cashcompass::modules::finance::services::category_model::features::{
    time_decay_weights, InferenceInput, TrainingRecord,
};
use cashcompass::modules::finance::services::category_model::{
    train_model, LocalCategoryRecommender,
};
use cashcompass::modules::finance::services::category_recommendation::CategoryRecommender;
use cashcompass::platform::db::Database;
use cashcompass::{build_router, init_app};

fn d(y: i16, m: i8, day: i8) -> Date {
    Date::new(y, m, day).unwrap()
}

#[test]
fn time_decay_weights_match_half_life_and_mean_one() {
    let records = vec![
        TrainingRecord {
            transaction_id: "t1".into(),
            occurred_at: d(2026, 1, 1),
            label: "Old".into(),
            amount_cents: -1000,
            account_id: "a1".into(),
            account_type: "expenses".into(),
            category_id: "c1".into(),
        },
        TrainingRecord {
            transaction_id: "t2".into(),
            occurred_at: d(2026, 5, 31), // 150 days later
            label: "New".into(),
            amount_cents: -1000,
            account_id: "a1".into(),
            account_type: "expenses".into(),
            category_id: "c2".into(),
        },
    ];
    let w = time_decay_weights(&records, 150.0);
    assert_eq!(w.len(), 2);
    let mean = (w[0] + w[1]) / 2.0;
    assert!((mean - 1.0).abs() < 1e-12);
    // 150 days older should be exactly half the weight of the newest record
    assert!(((w[1] / w[0]) - 2.0).abs() < 1e-12);
}

#[test]
fn pure_rust_model_trains_predicts_and_validates_inputs() {
    let db = Database::open_in_memory().unwrap();
    let _state = init_app(db.clone(), true).unwrap();
    let rec = LocalCategoryRecommender::new(db.clone());
    assert!(!rec.is_ready());
    assert!(rec.retrain_sync());
    assert!(rec.is_ready());

    let (acct, cats) = db
        .with_conn(|conn| {
            let accts =
                cashcompass::modules::finance::services::account::AccountService::list(conn)?;
            let cats =
                cashcompass::modules::finance::services::category::CategoryService::list(conn)?;
            let exp = accts
                .into_iter()
                .find(|a| a.account_type == "expenses")
                .unwrap();
            Ok((exp, cats))
        })
        .unwrap();

    let res = rec.recommend_category("2026-04-01", -5432, "Weekly shop", &cats, Some(&acct));
    assert_eq!(res.category_label, "Groceries");

    let res2 = rec.recommend_category("2026-04-02", -9800, "Electric bill", &cats, Some(&acct));
    assert_eq!(res2.category_label, "Utilities");

    let res3 = rec.recommend_category("2026-04-03", -3200, "Bus pass", &cats, Some(&acct));
    assert_eq!(res3.category_label, "Transport");

    // Unknown expense account still gets a prediction (handle_unknown='ignore')
    let new_acct = Account {
        id: 40,
        uid: "acct_new_unknown".into(),
        label: "New Card".into(),
        account_type: "expenses".into(),
        ..Default::default()
    };
    let res_unknown =
        rec.recommend_category("2026-04-01", -5432, "Weekly shop", &cats, Some(&new_acct));
    assert!(res_unknown.has_recommendation());

    // Renamed category resolved by UID
    let groc = cats.iter().find(|c| c.label == "Groceries").unwrap();
    let remapped = vec![Category {
        id: 99,
        uid: groc.uid.clone(),
        label: "Renamed groceries".into(),
        ..Default::default()
    }];
    let res_renamed =
        rec.recommend_category("2026-04-01", -5432, "Weekly shop", &remapped, Some(&acct));
    assert_eq!(res_renamed.category_id, Some(99));
    assert_eq!(res_renamed.category_label, "Renamed groceries");

    // Net-worth account or invalid inputs return no recommendation
    let nw_acct = Account {
        id: 1,
        uid: "acct_nw".into(),
        account_type: "net_worth".into(),
        ..Default::default()
    };
    assert!(!rec
        .recommend_category("2026-04-01", -5432, "Weekly shop", &cats, Some(&nw_acct))
        .has_recommendation());
    assert!(!rec
        .recommend_category("bad", -5432, "Weekly shop", &cats, Some(&acct))
        .has_recommendation());
    assert!(!rec
        .recommend_category("2026-04-01", 0, "Weekly shop", &cats, Some(&acct))
        .has_recommendation());
    assert!(!rec
        .recommend_category("2026-04-01", -5432, "", &cats, Some(&acct))
        .has_recommendation());
}

#[test]
fn pure_rust_model_high_accuracy_on_synthetic_ledger() {
    let templates = [
        ("cat_groceries", "Trader Joes Market", -6500),
        ("cat_groceries", "Whole Foods Groceries", -8200),
        ("cat_groceries", "Safeway Supermarket", -5400),
        ("cat_dining", "Chipotle Mexican Grill", -1650),
        ("cat_dining", "Starbucks Coffee", -675),
        ("cat_dining", "Local Sushi Bar", -4800),
        ("cat_utilities", "PG&E Electric Utility", -14500),
        ("cat_utilities", "Comcast Xfinity Internet", -7999),
        ("cat_transport", "Shell Gas Station", -5200),
        ("cat_transport", "Uber Trip Downtown", -2450),
        ("cat_transport", "Metro Transit Pass", -3500),
        ("cat_health", "CVS Pharmacy Prescription", -2900),
        ("cat_health", "Downtown Dental Clinic", -18000),
    ];

    let mut train = Vec::new();
    for cycle in 0..12 {
        for (i, &(cat, lbl, amt)) in templates.iter().enumerate() {
            let month = ((cycle % 12) + 1) as i8;
            let day = ((i % 25) + 1) as i8;
            train.push(TrainingRecord {
                transaction_id: format!("t_{cycle}_{i}"),
                occurred_at: d(2025, month, day),
                label: format!("{lbl} #{cycle}"),
                amount_cents: amt - (cycle as i64 * 10),
                account_id: "acct_exp".into(),
                account_type: "expenses".into(),
                category_id: cat.into(),
            });
        }
    }

    let (model_opt, count, n_classes) = train_model(&train).unwrap();
    assert_eq!(count, train.len());
    assert_eq!(n_classes, 5);
    let model = model_opt.unwrap();

    // Evaluate on held-out unseen phrasings
    let test_cases = [
        ("Trader Joes grocery run", -7100, "cat_groceries"),
        ("Whole Foods organic produce", -9000, "cat_groceries"),
        ("Starbucks latte", -625, "cat_dining"),
        ("Chipotle burrito bowl", -1700, "cat_dining"),
        ("PG&E monthly electric", -15000, "cat_utilities"),
        ("Xfinity internet bill", -8000, "cat_utilities"),
        ("Shell fuel station", -5500, "cat_transport"),
        ("Uber airport ride", -3200, "cat_transport"),
        ("CVS pharmacy refill", -2500, "cat_health"),
        ("Dental clinic checkup", -17500, "cat_health"),
    ];

    let mut correct = 0;
    for (lbl, amt, expected) in test_cases {
        let probs = model.predict_proba(&InferenceInput {
            occurred_at: d(2026, 2, 10),
            label: lbl,
            amount_cents: amt,
            account_id: "acct_exp",
            account_type: "expenses",
        });
        let best_idx = probs
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        if model.classes[best_idx] == expected {
            correct += 1;
        }
    }
    assert!(
        correct >= 9,
        "Expected >= 9/10 top-1 accuracy on held-out phrasings, got {correct}/10"
    );
}

#[tokio::test]
async fn recommend_category_http_route_works_end_to_end() {
    let db = Database::open_in_memory().unwrap();
    let state = init_app(db, true).unwrap();
    let app = build_router(state);

    // /dev/reset synchronously trains the model
    let reset = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/dev/reset")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reset.status(), StatusCode::OK);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/finance/partials/transactions/recommend-category")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(
                    "date=2026-04-01&amount=54.32&amount_mode=debit&label=Weekly+shop&account_id=3&category_id=0",
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let html = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("Groceries"), "Expected Groceries in {html}");
    assert!(html.contains("transaction-category-apply"));
}
