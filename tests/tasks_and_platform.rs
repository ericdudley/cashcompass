use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use jiff::civil::Date;
use serde_json::Value;
use tower::ServiceExt;

use cashcompass::modules::tasks::models::{TasksError, DEFAULT_LIST_NAME};
use cashcompass::modules::tasks::recurrence::{format_recurrence, next_occurrence_date};
use cashcompass::modules::tasks::service::TasksService;
use cashcompass::platform::db::Database;
use cashcompass::{build_router, init_app};

fn d(y: i16, m: i8, day: i8) -> Date {
    Date::new(y, m, day).unwrap()
}

#[test]
fn recurrence_daily_and_interval() {
    let today = d(2026, 4, 10);
    assert_eq!(
        next_occurrence_date(Some("2026-04-10"), "daily", 1, today).unwrap(),
        "2026-04-11"
    );
    assert_eq!(
        next_occurrence_date(Some("2026-04-10"), "daily", 3, today).unwrap(),
        "2026-04-13"
    );
    // Overdue by 5 days with every-2-days cadence: 5 -> 7 -> 9 -> 11
    assert_eq!(
        next_occurrence_date(Some("2026-04-05"), "daily", 2, today).unwrap(),
        "2026-04-11"
    );
}

#[test]
fn recurrence_weekly_preserves_weekday_when_overdue() {
    let today = d(2026, 4, 10);
    assert_eq!(
        next_occurrence_date(Some("2026-03-30"), "weekly", 1, today).unwrap(),
        "2026-04-13"
    );
    assert_eq!(
        next_occurrence_date(Some("2026-03-30"), "weekly", 2, today).unwrap(),
        "2026-04-13"
    );
}

#[test]
fn recurrence_monthly_and_yearly_clamp_month_end_without_drifting() {
    assert_eq!(
        next_occurrence_date(Some("2026-01-31"), "monthly", 1, d(2026, 1, 31)).unwrap(),
        "2026-02-28"
    );
    assert_eq!(
        next_occurrence_date(Some("2026-01-31"), "monthly", 1, d(2026, 3, 5)).unwrap(),
        "2026-03-31"
    );
    assert_eq!(
        next_occurrence_date(Some("2024-02-29"), "yearly", 1, d(2024, 2, 29)).unwrap(),
        "2025-02-28"
    );
}

#[test]
fn recurrence_formatting() {
    assert_eq!(format_recurrence(Some("daily"), 1), "Daily");
    assert_eq!(format_recurrence(Some("weekly"), 2), "Every 2 weeks");
    assert_eq!(format_recurrence(Some("monthly"), 3), "Every 3 months");
    assert_eq!(format_recurrence(Some("yearly"), 1), "Yearly");
    assert_eq!(format_recurrence(None, 1), "");
}

#[test]
fn service_crud_sort_reorder_recurrence_and_conflicts() {
    let db = Database::open_in_memory().unwrap();
    let _state = init_app(db.clone(), true).unwrap();
    let today = d(2026, 4, 10);

    // Verify schema_migrations version key parity
    let migration_exists: i64 = db
        .with_conn(|conn| {
            Ok(conn.query_row(
                "SELECT COUNT(1) FROM schema_migrations WHERE version = 'tasks:0001-initial'",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(migration_exists, 1);

    db.with_conn(|conn| {
        let lists = TasksService::get_lists(conn).unwrap();
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].name, DEFAULT_LIST_NAME);

        // Cannot delete last list
        assert!(matches!(
            TasksService::delete_list(conn, &lists[0].id, None, false),
            Err(TasksError::Validation(_))
        ));

        let groceries = TasksService::create_list(conn, "Groceries").unwrap();
        assert_eq!(TasksService::get_lists(conn).unwrap().len(), 2);

        let renamed = TasksService::update_list(
            conn,
            &groceries.id,
            Some("Weekly Groceries"),
            None,
            Some(groceries.version),
            false,
        )
        .unwrap();
        assert_eq!(renamed.name, "Weekly Groceries");
        assert_eq!(renamed.version, groceries.version + 1);

        let my_tasks = &lists[0];
        let t1 = TasksService::create_task(
            conn,
            &my_tasks.id,
            "Zebra",
            "",
            Some("2026-04-20"),
            None,
            None,
            today,
        )
        .unwrap();
        let t2 = TasksService::create_task(
            conn,
            &my_tasks.id,
            "Apple",
            "",
            Some("2026-04-12"),
            None,
            None,
            today,
        )
        .unwrap();
        let t3 =
            TasksService::create_task(conn, &my_tasks.id, "Mango", "", None, None, None, today)
                .unwrap();

        // Manual order prepends new tasks: t3, t2, t1
        let manual =
            TasksService::get_tasks_for_list(conn, &my_tasks.id, false, Some("manual")).unwrap();
        assert_eq!(
            manual.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec![t3.id.as_str(), t2.id.as_str(), t1.id.as_str()]
        );

        // Reorder to t1, t3, t2
        let latest_list = TasksService::get_list(conn, &my_tasks.id).unwrap().unwrap();
        TasksService::reorder_tasks(
            conn,
            &my_tasks.id,
            &[t1.id.clone(), t3.id.clone(), t2.id.clone()],
            Some(latest_list.version),
            false,
        )
        .unwrap();
        let reordered =
            TasksService::get_tasks_for_list(conn, &my_tasks.id, false, Some("manual")).unwrap();
        assert_eq!(
            reordered.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec![t1.id.as_str(), t3.id.as_str(), t2.id.as_str()]
        );

        // Sort by due_date puts undated last
        let by_date =
            TasksService::get_tasks_for_list(conn, &my_tasks.id, false, Some("due_date")).unwrap();
        assert_eq!(
            by_date.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec![t2.id.as_str(), t1.id.as_str(), t3.id.as_str()]
        );

        // Sort by title
        let by_title =
            TasksService::get_tasks_for_list(conn, &my_tasks.id, false, Some("title")).unwrap();
        assert_eq!(
            by_title.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec![t2.id.as_str(), t3.id.as_str(), t1.id.as_str()]
        );

        // Recurring task spawns next occurrence on completion, not on uncomplete
        let rec = TasksService::create_task(
            conn,
            &my_tasks.id,
            "Replace air filter",
            "20x25x1 MERV 11",
            Some("2026-04-01"),
            Some("weekly"),
            Some("1"),
            today,
        )
        .unwrap();
        let (done, spawned) =
            TasksService::toggle_task(conn, &rec.id, Some(rec.version), false, today).unwrap();
        assert!(done.completed);
        let spawned = spawned.expect("recurring task should spawn next occurrence");
        assert_eq!(spawned.due_date.as_deref(), Some("2026-04-15"));
        assert_eq!(spawned.notes, "20x25x1 MERV 11");

        let (reopened, second_spawn) =
            TasksService::toggle_task(conn, &done.id, Some(done.version), false, today).unwrap();
        assert!(!reopened.completed);
        assert!(second_spawn.is_none());

        // Scratchpad optimistic concurrency
        let saved = TasksService::save_scratchpad(conn, "Tab A", Some(1), false).unwrap();
        assert_eq!(saved.version, 2);
        assert!(matches!(
            TasksService::save_scratchpad(conn, "Tab B stale", Some(1), false),
            Err(TasksError::Conflict(ref info)) if info.current_version == 2
        ));
        let forced = TasksService::save_scratchpad(conn, "Tab B forced", Some(1), true).unwrap();
        assert_eq!(forced.version, 3);

        Ok(())
    })
    .unwrap();
}

async fn body_string(resp: axum::response::Response) -> String {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[tokio::test]
async fn http_routes_platform_assets_and_conflict_flows() {
    let db = Database::open_in_memory().unwrap();
    let state = init_app(db.clone(), true).unwrap();
    let app = build_router(state);

    // Healthz
    let resp = app
        .clone()
        .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_string(resp).await, "ok");

    // Hub home
    let resp = app
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let html = body_string(resp).await;
    assert!(html.contains("hub-module-card-tasks"));

    // Settings
    let resp = app
        .clone()
        .oneshot(Request::get("/settings").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(body_string(resp)
        .await
        .contains("hub-settings-theme-section"));

    // Static assets (shared + module)
    for path in [
        "/static/app.css",
        "/static/hub.js",
        "/static/modules/tasks/tasks.css",
        "/static/modules/tasks/tasks.js",
    ] {
        let resp = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "failed to load {path}");
    }

    // Legacy /scratchpad redirect
    let resp = app
        .clone()
        .oneshot(Request::get("/scratchpad").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert!(resp.status().is_redirection());
    assert_eq!(
        resp.headers().get(header::LOCATION).unwrap(),
        "/tasks?scratchpad=open"
    );

    // Scratchpad 409 conflict & force overwrite
    let r1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/tasks/scratchpad")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("content=v2+content&expected_version=1"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r1.status(), StatusCode::OK);
    let j1: Value = serde_json::from_str(&body_string(r1).await).unwrap();
    assert_eq!(j1["version"], 2);

    let r2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/tasks/scratchpad")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("content=stale&expected_version=1"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r2.status(), StatusCode::CONFLICT);
    let j2: Value = serde_json::from_str(&body_string(r2).await).unwrap();
    assert_eq!(j2["status"], "conflict");
    assert_eq!(j2["current"]["content"], "v2 content");

    let r3 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/tasks/scratchpad")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("content=forced&expected_version=1&force=true"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r3.status(), StatusCode::OK);
    let j3: Value = serde_json::from_str(&body_string(r3).await).unwrap();
    assert_eq!(j3["version"], 3);

    // Dev reset
    let reset_resp = app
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
    assert_eq!(reset_resp.status(), StatusCode::OK);
}
