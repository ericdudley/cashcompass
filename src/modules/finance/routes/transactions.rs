use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::Router;

use crate::modules::finance::components::transactions::{
    transaction_category_recommendation_panel, transaction_results, transaction_row,
    transaction_row_edit, transactions_page, FilterState, TransactionFormData, TransactionGroup,
};
use crate::modules::finance::format::parse_cents;
use crate::modules::finance::models::{Transaction, TransactionFilter};
use crate::modules::finance::services::account::AccountService;
use crate::modules::finance::services::category::CategoryService;
use crate::modules::finance::services::transaction::TransactionService;
use crate::platform::dates::{local_today, preset_to_dates};
use crate::platform::error::AppError;
use crate::platform::forms::{
    encode_query_owned, pair_get, pair_get_all, parse_form_pairs, parse_query_pairs,
    parse_uri_query,
};
use crate::platform::layout::page_layout;
use crate::AppState;

fn parse_filter(
    query_pairs: &[(String, String)],
    form_pairs: &[(String, String)],
) -> (TransactionFilter, String) {
    let raw_at = pair_get(query_pairs, "account_type")
        .or_else(|| pair_get(form_pairs, "account_type"))
        .unwrap_or("expenses");
    let at = if raw_at == "expenses" || raw_at == "net_worth" {
        raw_at.to_string()
    } else {
        "expenses".to_string()
    };

    let mut date_preset = pair_get(query_pairs, "date_preset")
        .unwrap_or("")
        .to_string();
    let mut date_from = pair_get(query_pairs, "date_from").unwrap_or("").to_string();
    let mut date_to = pair_get(query_pairs, "date_to").unwrap_or("").to_string();

    if date_preset.is_empty() && date_from.is_empty() && date_to.is_empty() {
        date_preset = "this_month".to_string();
    }
    if matches!(
        date_preset.as_str(),
        "this_month" | "last_month" | "this_year" | "all_time"
    ) {
        date_from.clear();
        date_to.clear();
    }

    let label = pair_get(query_pairs, "label").unwrap_or("").to_string();
    let category_ids: Vec<i64> = pair_get_all(query_pairs, "category_id")
        .into_iter()
        .filter_map(|s| s.parse::<i64>().ok())
        .collect();

    (
        TransactionFilter {
            date_from,
            date_to,
            label,
            account_ids: Vec::new(),
            category_ids,
            account_type: at,
        },
        date_preset,
    )
}

fn mutation_filter(
    uri: &Uri,
    headers: &HeaderMap,
    form_pairs: &[(String, String)],
) -> (TransactionFilter, String) {
    let q = parse_uri_query(uri);
    if !q.is_empty() {
        return parse_filter(&q, form_pairs);
    }
    let hx_url = headers
        .get("hx-current-url")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let qs = hx_url.split_once('?').map(|(_, q)| q).unwrap_or("");
    let hx_pairs = parse_query_pairs(qs);
    parse_filter(&hx_pairs, form_pairs)
}

fn filter_to_model(f: &TransactionFilter, date_preset: &str) -> TransactionFilter {
    let mut mf = TransactionFilter {
        label: f.label.clone(),
        category_ids: f.category_ids.clone(),
        account_type: f.account_type.clone(),
        ..Default::default()
    };
    if matches!(date_preset, "this_month" | "last_month" | "this_year") {
        let (dfrom, dto) = preset_to_dates(date_preset);
        mf.date_from = dfrom;
        mf.date_to = dto;
    } else {
        if !f.date_from.is_empty() {
            mf.date_from = f.date_from.replace('-', "_");
        }
        if !f.date_to.is_empty() {
            mf.date_to = f.date_to.replace('-', "_");
        }
    }
    mf
}

fn filter_qs(f: &TransactionFilter, date_preset: &str) -> String {
    let mut params = vec![("account_type".to_string(), f.account_type.clone())];
    if !date_preset.is_empty() {
        params.push(("date_preset".to_string(), date_preset.to_string()));
    }
    if !f.date_from.is_empty() {
        params.push(("date_from".to_string(), f.date_from.clone()));
    }
    if !f.date_to.is_empty() {
        params.push(("date_to".to_string(), f.date_to.clone()));
    }
    if !f.label.is_empty() {
        params.push(("label".to_string(), f.label.clone()));
    }
    for &cid in &f.category_ids {
        params.push(("category_id".to_string(), cid.to_string()));
    }
    encode_query_owned(&params)
}

fn group_transactions(txns: Vec<Transaction>) -> Vec<TransactionGroup> {
    let mut groups: Vec<TransactionGroup> = Vec::new();
    let mut idx: HashMap<String, usize> = HashMap::new();
    for t in txns {
        let date = t.date.replace('_', "-")[..10.min(t.date.len())].to_string();
        let pos = match idx.get(&date) {
            Some(&i) => i,
            None => {
                let i = groups.len();
                idx.insert(date.clone(), i);
                groups.push(TransactionGroup {
                    date,
                    transactions: Vec::new(),
                    subtotal: 0,
                });
                i
            }
        };
        groups[pos].subtotal += t.amount;
        groups[pos].transactions.push(t);
    }
    groups
}

fn build_filter_state(f: &TransactionFilter, date_preset: &str) -> FilterState {
    FilterState {
        account_type: f.account_type.clone(),
        date_preset: date_preset.to_string(),
        date_from: f.date_from.clone(),
        date_to: f.date_to.clone(),
        label: f.label.clone(),
        category_ids: f.category_ids.clone(),
    }
}

fn parse_amount_cents(amount_str: &str, mode: &str) -> Result<i64, String> {
    if mode != "debit" && mode != "credit" {
        return Err("transaction amount mode is invalid".to_string());
    }
    let raw = parse_cents(amount_str)?;
    let abs = raw
        .checked_abs()
        .ok_or_else(|| "amount is outside the supported range".to_string())?;
    if mode == "debit" {
        abs.checked_neg()
            .ok_or_else(|| "amount is outside the supported range".to_string())
    } else {
        Ok(abs)
    }
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_header.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

async fn get_transactions(
    State(state): State<AppState>,
    uri: Uri,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let q = parse_uri_query(&uri);
    let (f, date_preset) = parse_filter(&q, &[]);
    let mf = filter_to_model(&f, &date_preset);
    let last_acct: i64 = cookie_value(&headers, "last_account_id")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    let (txns, cats, all_accts) = state
        .db
        .run(move |conn| {
            let txns = TransactionService::list(conn, &mf)?;
            let cats = CategoryService::list(conn)?;
            let accts = AccountService::list(conn)?;
            Ok((txns, cats, accts))
        })
        .await?;

    let groups = group_transactions(txns);
    let fs = build_filter_state(&f, &date_preset);
    let mode_accts = all_accts
        .into_iter()
        .filter(|a| a.account_type == f.account_type && !a.is_archived)
        .collect();
    let form_data = TransactionFormData {
        accounts: mode_accts,
        categories: cats.clone(),
        today: local_today().to_string(),
        last_account_id: last_acct,
        account_type: f.account_type,
        ai_enabled: state.recommender.is_enabled(),
    };

    let fin_mod = state.registry.get("finance");
    let page = page_layout(
        &state.registry,
        fin_mod,
        "transactions",
        transactions_page(&groups, &fs, &cats, &form_data),
        None,
    );
    Ok(Html(page.into_string()).into_response())
}

async fn post_transaction(
    State(state): State<AppState>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let date_str = pair_get(&pairs, "date").unwrap_or("").to_string();
    let label = pair_get(&pairs, "label").unwrap_or("").to_string();
    let amt_str = pair_get(&pairs, "amount").unwrap_or("0").to_string();
    let mode = pair_get(&pairs, "amount_mode")
        .unwrap_or("debit")
        .to_string();
    let account_id_str = pair_get(&pairs, "account_id").unwrap_or("").to_string();
    let category_id_str = pair_get(&pairs, "category_id").unwrap_or("0").to_string();

    let cents = match parse_amount_cents(&amt_str, &mode) {
        Ok(c) => c,
        Err(msg) => return Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    };

    let (f, date_preset) = mutation_filter(&uri, &headers, &pairs);
    let mf = filter_to_model(&f, &date_preset);

    let result = state
        .db
        .run(move |conn| {
            let (acct_id, acct_label) = match account_id_str.parse::<i64>() {
                Ok(id) => match AccountService::get_by_id(conn, id) {
                    Ok(a) => (Some(a.id), a.label),
                    Err(_) => (None, String::new()),
                },
                Err(_) => (None, String::new()),
            };

            let (cat_id, cat_label) = match category_id_str.parse::<i64>() {
                Ok(cid) if cid > 0 => match CategoryService::get_by_id(conn, cid) {
                    Ok(c) => (Some(cid), c.label),
                    Err(_) => (None, String::new()),
                },
                _ => (None, String::new()),
            };

            let ymd = date_str.replace('-', "_");
            match TransactionService::create(
                conn,
                &date_str,
                &ymd,
                cents,
                &label,
                acct_id,
                &acct_label,
                cat_id,
                &cat_label,
            ) {
                Ok(_) => {
                    let txns = TransactionService::list(conn, &mf)?;
                    Ok(Ok((txns, acct_id)))
                }
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            }
        })
        .await?;

    match result {
        Ok((txns, acct_id)) => {
            let groups = group_transactions(txns);
            let fs = build_filter_state(&f, &date_preset);
            let mut resp = Html(transaction_results(&groups, &fs).into_string()).into_response();
            let cookie_val = format!(
                "last_account_id={}; Path=/",
                acct_id.map(|id| id.to_string()).unwrap_or_default()
            );
            if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
                resp.headers_mut().insert(header::SET_COOKIE, hv);
            }
            Ok(resp)
        }
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn post_recommend_category(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Response, AppError> {
    if !state.recommender.is_enabled() {
        return Ok((StatusCode::OK, "").into_response());
    }

    let pairs = parse_form_pairs(&body);
    let date_str = pair_get(&pairs, "date").unwrap_or("").trim().to_string();
    let label = pair_get(&pairs, "label").unwrap_or("").trim().to_string();
    let mode = pair_get(&pairs, "amount_mode").unwrap_or("debit");
    let amt_str = pair_get(&pairs, "amount").unwrap_or("0");
    let cat_id_str = pair_get(&pairs, "category_id").unwrap_or("0");
    let acct_id_str = pair_get(&pairs, "account_id").unwrap_or("");

    let empty_panel = || {
        Html(transaction_category_recommendation_panel(true, None).into_string()).into_response()
    };

    let Ok(cents) = parse_amount_cents(amt_str, mode) else {
        return Ok(empty_panel());
    };
    if date_str.is_empty() || label.is_empty() || cents == 0 {
        return Ok(empty_panel());
    }
    let Ok(acct_id) = acct_id_str.parse::<i64>() else {
        return Ok(empty_panel());
    };

    let data = state
        .db
        .run(move |conn| {
            let acct = AccountService::get_by_id(conn, acct_id).ok();
            let cats = CategoryService::list(conn)?;
            Ok((acct, cats))
        })
        .await?;

    let (Some(account), categories) = data else {
        return Ok(empty_panel());
    };

    let rec =
        state
            .recommender
            .recommend_category(&date_str, cents, &label, &categories, Some(&account));
    if !rec.has_recommendation() {
        return Ok(empty_panel());
    }
    let selected_cat: i64 = cat_id_str.parse().unwrap_or(0);
    if rec.category_id == Some(selected_cat) {
        return Ok(empty_panel());
    }
    Ok(
        Html(transaction_category_recommendation_panel(true, Some(&rec)).into_string())
            .into_response(),
    )
}

async fn get_list_partial(State(state): State<AppState>, uri: Uri) -> Result<Response, AppError> {
    let q = parse_uri_query(&uri);
    let (f, date_preset) = parse_filter(&q, &[]);
    let mf = filter_to_model(&f, &date_preset);
    let txns = state
        .db
        .run(move |conn| TransactionService::list(conn, &mf))
        .await?;

    let groups = group_transactions(txns);
    let fs = build_filter_state(&f, &date_preset);
    let push_url = format!("/finance/transactions?{}", filter_qs(&f, &date_preset));

    let mut resp = Html(transaction_results(&groups, &fs).into_string()).into_response();
    if let Ok(hv) = HeaderValue::from_str(&push_url) {
        resp.headers_mut()
            .insert(HeaderName::from_static("hx-push-url"), hv);
    }
    Ok(resp)
}

async fn get_row_partial(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let txn = state
        .db
        .run(move |conn| TransactionService::get_by_id(conn, id))
        .await?;
    Ok(Html(transaction_row(&txn).into_string()).into_response())
}

async fn get_row_edit_partial(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let (txn, accts, cats) = state
        .db
        .run(move |conn| {
            let txn = TransactionService::get_by_id(conn, id)?;
            let accts = AccountService::list(conn)?;
            let cats = CategoryService::list(conn)?;
            Ok((txn, accts, cats))
        })
        .await?;
    Ok(Html(transaction_row_edit(&txn, &accts, &cats).into_string()).into_response())
}

async fn put_transaction(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, AppError> {
    let pairs = parse_form_pairs(&body);
    let date_opt = pair_get(&pairs, "date").map(str::to_string);
    let label_opt = pair_get(&pairs, "label").map(str::to_string);
    let amt_opt = pair_get(&pairs, "amount").map(str::to_string);
    let mode = pair_get(&pairs, "amount_mode")
        .unwrap_or("debit")
        .to_string();
    let acct_id_opt = pair_get(&pairs, "account_id").map(str::to_string);
    let cat_id_opt = pair_get(&pairs, "category_id").map(str::to_string);

    let (f, date_preset) = mutation_filter(&uri, &headers, &pairs);
    let mf = filter_to_model(&f, &date_preset);

    let result = state
        .db
        .run(move |conn| {
            let existing = match TransactionService::get_by_id(conn, id) {
                Ok(t) => t,
                Err(AppError::NotFound(msg)) => return Ok(Err(msg)),
                Err(e) => return Err(e),
            };

            let iso_date = date_opt.clone().unwrap_or(existing.iso8601);
            let storage_date = date_opt
                .map(|d| d.replace('-', "_"))
                .unwrap_or(existing.date);
            let new_label = label_opt.unwrap_or(existing.label);
            let cents = match amt_opt {
                Some(ref a) => match parse_amount_cents(a, &mode) {
                    Ok(c) => c,
                    Err(msg) => return Ok(Err(msg)),
                },
                None => existing.amount,
            };

            let (aid, acct_label) = match acct_id_opt {
                Some(ref s) => match s.parse::<i64>() {
                    Ok(parsed) => match AccountService::get_by_id(conn, parsed) {
                        Ok(a) => (Some(a.id), a.label),
                        Err(_) => return Ok(Err("transaction account is invalid".to_string())),
                    },
                    Err(_) => return Ok(Err("transaction account is invalid".to_string())),
                },
                None => (existing.account_id, existing.account_label),
            };

            let (cid, cat_label) = match cat_id_opt {
                Some(ref s) => match s.parse::<i64>() {
                    Ok(parsed) if parsed > 0 => match CategoryService::get_by_id(conn, parsed) {
                        Ok(c) => (Some(parsed), c.label),
                        Err(_) => return Ok(Err("transaction category is invalid".to_string())),
                    },
                    Ok(_) => (None, String::new()),
                    Err(_) => return Ok(Err("transaction category is invalid".to_string())),
                },
                None => (existing.category_id, existing.category_label),
            };

            match TransactionService::update(
                conn,
                id,
                &iso_date,
                &storage_date,
                cents,
                &new_label,
                aid,
                &acct_label,
                cid,
                &cat_label,
            ) {
                Ok(()) => Ok(Ok(TransactionService::list(conn, &mf)?)),
                Err(AppError::Validation(msg)) => Ok(Err(msg)),
                Err(e) => Err(e),
            }
        })
        .await?;

    match result {
        Ok(txns) => {
            let groups = group_transactions(txns);
            let fs = build_filter_state(&f, &date_preset);
            Ok(Html(transaction_results(&groups, &fs).into_string()).into_response())
        }
        Err(msg) => Ok((StatusCode::BAD_REQUEST, msg).into_response()),
    }
}

async fn delete_transaction(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    uri: Uri,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let (f, date_preset) = mutation_filter(&uri, &headers, &[]);
    let mf = filter_to_model(&f, &date_preset);

    let txns = state
        .db
        .run(move |conn| {
            TransactionService::delete(conn, id)?;
            TransactionService::list(conn, &mf)
        })
        .await?;

    let groups = group_transactions(txns);
    let fs = build_filter_state(&f, &date_preset);
    Ok(Html(transaction_results(&groups, &fs).into_string()).into_response())
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/finance/transactions",
            get(get_transactions).post(post_transaction),
        )
        .route(
            "/finance/partials/transactions/recommend-category",
            post(post_recommend_category),
        )
        .route("/finance/partials/transactions", get(get_list_partial))
        .route("/finance/partials/transactions/{id}", get(get_row_partial))
        .route(
            "/finance/partials/transactions/{id}/edit",
            get(get_row_edit_partial),
        )
        .route(
            "/finance/transactions/{id}",
            put(put_transaction).delete(delete_transaction),
        )
}
