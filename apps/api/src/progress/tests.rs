use std::sync::Arc;

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, HeaderMap, Request, StatusCode};
use tower::ServiceExt;

use super::rules::{
    is_self_payment, level_for_xp, next_level, utc_day_bounds, EventKind, BADGES, LEVELS,
};
use super::store::{Award, AwardOutcome};
use super::{award, progress, read};

/// 2026-01-01 00:00:00 UTC, the start of a UTC day.
const DAY: i64 = 1_767_225_600;

async fn temp_db() -> (libsql::Database, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "payvand-progress-test-{}.db",
        crate::auth::random_id()
    ));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    (db, path)
}

async fn add_user(db: &libsql::Database, id: &str, email: &str, wallet: Option<&str>) {
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES (?1, ?2, 'x', ?3, 1)",
            libsql::params![
                id.to_string(),
                email.to_string(),
                wallet.map(str::to_string)
            ],
        )
        .await
        .expect("user");
}

async fn event_count(db: &libsql::Database, user_id: &str) -> i64 {
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM progress_events WHERE user_id = ?1",
            libsql::params![user_id.to_string()],
        )
        .await
        .expect("count");
    rows.next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value")
}

fn bearer(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        format!("Bearer {token}").parse().expect("header value"),
    );
    headers
}

async fn body_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("body");
    serde_json::from_slice(&bytes).expect("json")
}

#[test]
fn levels_start_at_exact_thresholds_and_stop_at_legend() {
    assert_eq!(level_for_xp(0).key, "newcomer");
    assert_eq!(level_for_xp(49).key, "newcomer");
    assert_eq!(level_for_xp(50).key, "starter");
    assert_eq!(level_for_xp(149).key, "starter");
    assert_eq!(level_for_xp(150).key, "regular");
    assert_eq!(level_for_xp(349).key, "regular");
    assert_eq!(level_for_xp(350).key, "pro");
    assert_eq!(level_for_xp(499).key, "pro");
    assert_eq!(level_for_xp(500).key, "veteran");
    assert_eq!(level_for_xp(699).key, "veteran");
    assert_eq!(level_for_xp(700).key, "champion");
    assert_eq!(level_for_xp(1199).key, "champion");
    assert_eq!(level_for_xp(1200).key, "legend");
    assert_eq!(level_for_xp(99_999).key, "legend");
    // A total below zero never reads as a level above newcomer.
    assert_eq!(level_for_xp(-10).key, "newcomer");

    assert_eq!(LEVELS.len(), 7);
    let top = level_for_xp(1200);
    assert!(next_level(top).is_none());
    assert_eq!(next_level(level_for_xp(0)).expect("starter").number, 2);
}

#[test]
fn utc_day_bounds_use_whole_utc_days() {
    assert_eq!(utc_day_bounds(0), (0, 86_400));
    assert_eq!(utc_day_bounds(DAY), (DAY, DAY + 86_400));
    assert_eq!(utc_day_bounds(DAY + 86_399), (DAY, DAY + 86_400));
    assert_eq!(utc_day_bounds(DAY + 86_400), (DAY + 86_400, DAY + 172_800));
    // Before the epoch still lands on the day that contains it.
    assert_eq!(utc_day_bounds(-1), (-86_400, 0));
}

#[test]
fn daily_limits_belong_to_the_two_payment_kinds_only() {
    assert_eq!(EventKind::BuyerPayment.daily_limit(), Some(3));
    assert_eq!(EventKind::SellerSale.daily_limit(), Some(5));
    assert_eq!(EventKind::WalletLinked.daily_limit(), None);
    assert_eq!(EventKind::ShopCreated.daily_limit(), None);
    assert_eq!(EventKind::ProductAdded.daily_limit(), None);
    assert_eq!(EventKind::ReusableCreated.daily_limit(), None);
    assert_eq!(EventKind::RefundIssued.daily_limit(), None);
    assert_eq!(EventKind::RefundIssued.points(), 0);
}

#[test]
fn self_payment_compares_accounts_and_wallets() {
    assert!(is_self_payment(
        Some("user-1"),
        Some("wallet-a"),
        Some("user-1"),
        Some("wallet-b")
    ));
    assert!(is_self_payment(
        Some("user-1"),
        Some("wallet-a"),
        Some("user-2"),
        Some("wallet-a")
    ));
    assert!(!is_self_payment(
        Some("user-1"),
        Some("wallet-a"),
        Some("user-2"),
        Some("wallet-b")
    ));
    assert!(!is_self_payment(
        None,
        None,
        Some("user-1"),
        Some("wallet-a")
    ));
    assert!(!is_self_payment(Some(""), Some(""), Some(""), Some("")));
}

#[tokio::test]
async fn repeating_an_award_adds_no_points_and_no_event() {
    let (db, path) = temp_db().await;
    add_user(&db, "user-1", "one@example.com", None).await;

    let first = award(
        &db,
        Award {
            user_id: "user-1",
            kind: EventKind::WalletLinked,
            source_key: "wallet",
            created_at: 100,
        },
    )
    .await
    .expect("award");
    assert_eq!(first, AwardOutcome::Awarded(20));

    let again = award(
        &db,
        Award {
            user_id: "user-1",
            kind: EventKind::WalletLinked,
            source_key: "wallet",
            created_at: 200,
        },
    )
    .await
    .expect("award again");
    assert_eq!(again, AwardOutcome::Duplicate);
    assert_eq!(event_count(&db, "user-1").await, 1);

    let progress = read(&db, "user-1").await.expect("read");
    assert_eq!(progress.xp, 20);
    let wallet = progress
        .badges
        .iter()
        .find(|badge| badge.key == "wallet_ready")
        .expect("badge");
    assert!(wallet.earned);
    assert_eq!(wallet.awarded_at, Some(100));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn daily_limits_count_only_the_same_utc_day() {
    let (db, path) = temp_db().await;
    add_user(&db, "user-1", "one@example.com", None).await;

    for index in 1..=3 {
        let outcome = award(
            &db,
            Award {
                user_id: "user-1",
                kind: EventKind::BuyerPayment,
                source_key: &format!("invoice-{index}"),
                created_at: DAY + index,
            },
        )
        .await
        .expect("award");
        assert_eq!(outcome, AwardOutcome::Awarded(10));
    }
    let fourth = award(
        &db,
        Award {
            user_id: "user-1",
            kind: EventKind::BuyerPayment,
            source_key: "invoice-4",
            created_at: DAY + 10,
        },
    )
    .await
    .expect("award");
    // Kept for the badges, without points.
    assert_eq!(fourth, AwardOutcome::OverDailyLimit);
    assert_eq!(event_count(&db, "user-1").await, 4);

    let next_day = award(
        &db,
        Award {
            user_id: "user-1",
            kind: EventKind::BuyerPayment,
            source_key: "invoice-5",
            created_at: DAY + 86_400 + 1,
        },
    )
    .await
    .expect("award");
    assert_eq!(next_day, AwardOutcome::Awarded(10));
    assert_eq!(event_count(&db, "user-1").await, 5);

    for index in 1..=5 {
        let outcome = award(
            &db,
            Award {
                user_id: "user-1",
                kind: EventKind::SellerSale,
                source_key: &format!("sale-{index}"),
                created_at: DAY + index,
            },
        )
        .await
        .expect("award");
        assert_eq!(outcome, AwardOutcome::Awarded(15));
    }
    let sixth = award(
        &db,
        Award {
            user_id: "user-1",
            kind: EventKind::SellerSale,
            source_key: "sale-6",
            created_at: DAY + 10,
        },
    )
    .await
    .expect("award");
    assert_eq!(sixth, AwardOutcome::OverDailyLimit);
    assert_eq!(event_count(&db, "user-1").await, 11);

    let progress = read(&db, "user-1").await.expect("read");
    assert_eq!(progress.xp, 4 * 10 + 5 * 15);
    assert_eq!(progress.level.key, "starter");

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn badges_track_progress_and_keep_their_first_date() {
    let (db, path) = temp_db().await;
    add_user(&db, "user-1", "one@example.com", None).await;

    // Ten buyer payments spread over days so the daily limit allows them.
    for index in 1..=10 {
        let day = DAY + (index - 1) / 3 * 86_400;
        let outcome = award(
            &db,
            Award {
                user_id: "user-1",
                kind: EventKind::BuyerPayment,
                source_key: &format!("invoice-{index}"),
                created_at: day + index,
            },
        )
        .await
        .expect("award");
        assert_eq!(outcome, AwardOutcome::Awarded(10));
    }

    let progress = read(&db, "user-1").await.expect("read");
    assert_eq!(progress.xp, 100);
    assert_eq!(progress.level.key, "starter");
    let regular = progress
        .badges
        .iter()
        .find(|badge| badge.key == "regular_payer")
        .expect("badge");
    assert!(regular.earned);
    assert_eq!(regular.progress, 10);
    assert_eq!(regular.awarded_at, Some(DAY + 3 * 86_400 + 10));

    // A later event leaves the earned date alone.
    award(
        &db,
        Award {
            user_id: "user-1",
            kind: EventKind::ShopCreated,
            source_key: "shop-1",
            created_at: DAY + 10 * 86_400,
        },
    )
    .await
    .expect("award");
    let progress = read(&db, "user-1").await.expect("read");
    let regular = progress
        .badges
        .iter()
        .find(|badge| badge.key == "regular_payer")
        .expect("badge");
    assert_eq!(regular.awarded_at, Some(DAY + 3 * 86_400 + 10));

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn accounts_created_before_the_cutoff_earn_the_early_adopter_badge() {
    let (db, path) = temp_db().await;
    add_user(&db, "user-1", "early@example.com", None).await;

    let progress = read(&db, "user-1").await.expect("read");
    let early = progress
        .badges
        .iter()
        .find(|badge| badge.key == "early_adopter")
        .expect("badge");
    assert!(early.earned);
    assert_eq!(early.awarded_at, Some(1));
    assert_eq!(early.progress, 1);
    assert_eq!(early.target, 1);

    // Reading stores the row for an account with no progress events.
    let connection = db.connect().expect("connect");
    let awarded_at: i64 = {
        let mut rows = connection
            .query(
                "SELECT awarded_at FROM user_badges \
                 WHERE user_id = 'user-1' AND badge_key = 'early_adopter'",
                (),
            )
            .await
            .expect("badges");
        rows.next()
            .await
            .expect("row")
            .expect("early_adopter row")
            .get(0)
            .expect("awarded_at")
    };
    assert_eq!(awarded_at, 1);

    // A later account does not earn it.
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES ('user-2', 'late@example.com', 'x', NULL, ?1)",
            libsql::params![super::rules::EARLY_ADOPTER_UNTIL],
        )
        .await
        .expect("late user");
    let late = read(&db, "user-2").await.expect("read");
    let early = late
        .badges
        .iter()
        .find(|badge| badge.key == "early_adopter")
        .expect("badge");
    assert!(!early.earned);
    assert_eq!(early.awarded_at, None);
    assert_eq!(early.progress, 0);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_badge_that_no_longer_qualifies_is_removed_without_negative_progress() {
    let (db, path) = temp_db().await;
    add_user(&db, "user-1", "one@example.com", None).await;

    for index in 1..=10 {
        let day = DAY + (index - 1) / 3 * 86_400;
        award(
            &db,
            Award {
                user_id: "user-1",
                kind: EventKind::BuyerPayment,
                source_key: &format!("invoice-{index}"),
                created_at: day + index,
            },
        )
        .await
        .expect("award");
    }

    // Remove one event from the ledger, as a reversal or a repair would, then
    // award something else so the badges are recomputed.
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "DELETE FROM progress_events WHERE user_id = 'user-1' AND source_key = 'invoice-10'",
            (),
        )
        .await
        .expect("delete event");
    award(
        &db,
        Award {
            user_id: "user-1",
            kind: EventKind::ReusableCreated,
            source_key: "user-1",
            created_at: DAY + 10 * 86_400,
        },
    )
    .await
    .expect("award");

    let progress = read(&db, "user-1").await.expect("read");
    let regular = progress
        .badges
        .iter()
        .find(|badge| badge.key == "regular_payer")
        .expect("badge");
    assert!(!regular.earned);
    assert_eq!(regular.awarded_at, None);
    assert_eq!(regular.progress, 9);
    assert!(regular.progress >= 0);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_refund_gives_a_badge_and_no_points() {
    let (db, path) = temp_db().await;
    add_user(&db, "user-1", "one@example.com", None).await;

    let outcome = award(
        &db,
        Award {
            user_id: "user-1",
            kind: EventKind::RefundIssued,
            source_key: "invoice-1",
            created_at: DAY,
        },
    )
    .await
    .expect("award");
    assert_eq!(outcome, AwardOutcome::Awarded(0));

    let progress = read(&db, "user-1").await.expect("read");
    assert_eq!(progress.xp, 0);
    let refund = progress
        .badges
        .iter()
        .find(|badge| badge.key == "refund_given")
        .expect("badge");
    assert!(refund.earned);
    assert_eq!(refund.awarded_at, Some(DAY));
    assert_eq!(refund.progress, 1);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn signed_out_requests_get_401() {
    let (db, path) = temp_db().await;
    let state = crate::AppState { db: Arc::new(db) };

    let response = progress(State(state.clone()), HeaderMap::new())
        .await
        .expect_err("no session");
    assert!(matches!(response, crate::payments::ApiError::Unauthorized));

    // The router carries the same rule.
    let response = crate::build_router(state)
        .oneshot(
            Request::builder()
                .uri("/api/me/progress")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_new_account_starts_at_zero_with_every_badge_unearned() {
    let (db, path) = temp_db().await;
    let state = crate::AppState { db: Arc::new(db) };
    add_user(&state.db, "user-1", "new@example.com", None).await;
    let connection = state.db.connect().expect("connect");
    // A new account after the early adopter period earns no badge yet.
    connection
        .execute(
            "UPDATE users SET created_at = ?1 WHERE id = 'user-1'",
            libsql::params![super::rules::EARLY_ADOPTER_UNTIL],
        )
        .await
        .expect("late account");
    let token = crate::auth::issue_session(&connection, "user-1")
        .await
        .expect("session");

    let response = progress(State(state), bearer(&token))
        .await
        .expect("response");
    let cache = response
        .headers()
        .get(header::CACHE_CONTROL)
        .and_then(|value| value.to_str().ok())
        .expect("cache header");
    assert!(cache.contains("private"), "{cache}");
    assert!(!cache.contains("public"), "{cache}");
    let body = body_json(response).await;

    assert_eq!(body["xp"], 0);
    assert_eq!(body["level"]["number"], 1);
    assert_eq!(body["level"]["key"], "newcomer");
    assert_eq!(body["level"]["min_xp"], 0);
    assert_eq!(body["level"]["next"]["number"], 2);
    assert_eq!(body["level"]["next"]["key"], "starter");
    assert_eq!(body["level"]["next"]["min_xp"], 50);
    let badges = body["badges"].as_array().expect("badges");
    assert_eq!(badges.len(), BADGES.len());
    for (badge, def) in badges.iter().zip(BADGES.iter()) {
        assert_eq!(badge["key"], def.key);
        assert_eq!(badge["target"], def.target());
        assert_eq!(badge["earned"], false);
        assert!(badge["awarded_at"].is_null());
        assert_eq!(badge["progress"], 0);
    }

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn an_earned_badge_and_xp_are_returned_without_private_data() {
    let (db, path) = temp_db().await;
    let state = crate::AppState { db: Arc::new(db) };
    add_user(
        &state.db,
        "user-1",
        "hidden@example.com",
        Some("secret-wallet-address"),
    )
    .await;
    award(
        &state.db,
        Award {
            user_id: "user-1",
            kind: EventKind::WalletLinked,
            source_key: "wallet",
            created_at: DAY,
        },
    )
    .await
    .expect("award");
    award(
        &state.db,
        Award {
            user_id: "user-1",
            kind: EventKind::BuyerPayment,
            source_key: "invoice-1",
            created_at: DAY,
        },
    )
    .await
    .expect("award");

    let connection = state.db.connect().expect("connect");
    let token = crate::auth::issue_session(&connection, "user-1")
        .await
        .expect("session");
    let response = progress(State(state), bearer(&token))
        .await
        .expect("response");
    let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("body");
    let text = String::from_utf8(bytes.to_vec()).expect("utf8");
    assert!(!text.contains("hidden@example.com"), "{text}");
    assert!(!text.contains("secret-wallet-address"), "{text}");
    assert!(!text.contains("amount"), "{text}");

    let body: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(body["xp"], 30);
    let wallet = body["badges"]
        .as_array()
        .expect("badges")
        .iter()
        .find(|badge| badge["key"] == "wallet_ready")
        .expect("badge");
    assert_eq!(wallet["earned"], true);
    assert_eq!(wallet["awarded_at"], DAY);
    let first_payment = body["badges"]
        .as_array()
        .expect("badges")
        .iter()
        .find(|badge| badge["key"] == "first_payment")
        .expect("badge");
    assert_eq!(first_payment["earned"], true);
    let regular = body["badges"]
        .as_array()
        .expect("badges")
        .iter()
        .find(|badge| badge["key"] == "regular_payer")
        .expect("badge");
    assert_eq!(regular["earned"], false);
    assert_eq!(regular["progress"], 1);
    assert_eq!(regular["target"], 10);

    let _ = std::fs::remove_file(path);
}

/// "Receive 100 sales" means sales, not the five a day that give points.
#[tokio::test]
async fn a_hundred_sales_in_one_day_earn_the_badge_and_five_sales_of_xp() {
    let (db, path) = temp_db().await;
    add_user(&db, "user-1", "one@example.com", None).await;
    for index in 1..=100 {
        award(
            &db,
            Award {
                user_id: "user-1",
                kind: EventKind::SellerSale,
                source_key: &format!("sale-{index}"),
                created_at: DAY + index,
            },
        )
        .await
        .expect("award");
    }

    let progress = read(&db, "user-1").await.expect("read");
    assert_eq!(progress.xp, 5 * 15);
    let badge = |key: &str| {
        progress
            .badges
            .iter()
            .find(|badge| badge.key == key)
            .expect("badge")
    };
    assert_eq!(badge("hundred_sales").awarded_at, Some(DAY + 100));
    assert!(!badge("thousand_sales").earned);
    assert_eq!(badge("thousand_sales").progress, 100);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn ten_products_in_one_shop_fill_the_shelf_and_give_points_once() {
    let (db, path) = temp_db().await;
    add_user(&db, "user-1", "one@example.com", None).await;
    for index in 1..=10 {
        super::product_added(&db, "user-1", "shop-1", &format!("product-{index}"), DAY).await;
    }

    let progress = read(&db, "user-1").await.expect("read");
    assert_eq!(progress.xp, 10);
    let shelf = progress
        .badges
        .iter()
        .find(|badge| badge.key == "full_shelf")
        .expect("badge");
    assert!(shelf.earned);

    let _ = std::fs::remove_file(path);
}

/// A guide added to the site must be added here, or it cannot be counted.
#[test]
fn the_guide_list_matches_the_learn_section() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/content/en/learn");
    let mut published: Vec<String> = std::fs::read_dir(folder)
        .expect("the web app's guides")
        .filter_map(|entry| {
            let name = entry.expect("entry").file_name().into_string().ok()?;
            name.strip_suffix(".md").map(str::to_string)
        })
        .collect();
    published.sort();
    let mut known = super::rules::LEARN_GUIDES.to_vec();
    known.sort_unstable();
    assert_eq!(known, published);
}

async fn report(
    state: &crate::AppState,
    token: Option<&str>,
    path: &str,
    body: &str,
) -> (StatusCode, serde_json::Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = crate::build_router(state.clone())
        .oneshot(request.body(Body::from(body.to_string())).expect("request"))
        .await
        .expect("response");
    (response.status(), body_json(response).await)
}

#[tokio::test]
async fn page_visits_count_once_give_no_xp_and_take_known_pages_only() {
    let (db, path) = temp_db().await;
    let state = crate::AppState { db: Arc::new(db) };
    add_user(&state.db, "user-1", "one@example.com", None).await;
    let connection = state.db.connect().expect("connect");
    let token = crate::auth::issue_session(&connection, "user-1")
        .await
        .expect("session");
    let pages = "/api/me/progress/pages";

    let (status, _) = report(&state, None, pages, r#"{"page":"terms"}"#).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    for unknown in ["about", "learn/", "learn/not-a-guide", "learn/terms", ""] {
        let body = serde_json::json!({ "page": unknown }).to_string();
        let (status, _) = report(&state, Some(&token), pages, &body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{unknown}");
    }
    assert_eq!(event_count(&state.db, "user-1").await, 0);

    let guides = super::rules::LEARN_GUIDES.map(|slug| format!("learn/{slug}"));
    let twice = [guides[0].clone(), "terms".into(), "privacy".into()];
    for page in guides.iter().chain(twice.iter()) {
        let body = serde_json::json!({ "page": page }).to_string();
        let (status, answer) = report(&state, Some(&token), pages, &body).await;
        assert_eq!(status, StatusCode::OK, "{page}");
        assert_eq!(answer["recorded"], true);
    }
    assert_eq!(event_count(&state.db, "user-1").await, 25);

    let progress = read(&state.db, "user-1").await.expect("read");
    assert_eq!(progress.xp, 0);
    for key in [
        "first_lesson",
        "keen_reader",
        "learn_graduate",
        "fine_print",
    ] {
        let badge = progress.badges.iter().find(|badge| badge.key == key);
        assert!(badge.expect("badge").earned, "{key}");
    }

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn an_allowance_report_needs_a_linked_wallet_and_never_takes_the_clients_word() {
    let (db, path) = temp_db().await;
    let state = crate::AppState { db: Arc::new(db) };
    add_user(&state.db, "user-1", "one@example.com", None).await;
    let connection = state.db.connect().expect("connect");
    let token = crate::auth::issue_session(&connection, "user-1")
        .await
        .expect("session");
    let allowance = "/api/me/progress/allowance";

    let (status, _) = report(&state, None, allowance, "").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, answer) = report(&state, Some(&token), allowance, "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["recorded"], false);
    assert_eq!(event_count(&state.db, "user-1").await, 0);

    // Known already: answered from the ledger, without a cluster read.
    award(
        &state.db,
        Award {
            user_id: "user-1",
            kind: EventKind::AllowanceSet,
            source_key: "account",
            created_at: DAY,
        },
    )
    .await
    .expect("award");
    let (_, answer) = report(&state, Some(&token), allowance, "").await;
    assert_eq!(answer["recorded"], true);

    let _ = std::fs::remove_file(path);
}
