//! `POST /api/shops/{id}/receipt` end to end, with a stand-in cluster: the
//! endpoint confirms settlement the same way a status read does.
//!
//! Every test pays its own invoice address: the rate limiter counts by caller
//! and invoice, so one address per test is what keeps them from spending each
//! other's asks.

use super::*;
use axum::extract::{Json as JsonExtractor, Path as PathExtractor, State as StateExtractor};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use solana_pubkey::Pubkey;

const ITEMS: &str = "[{\"name\":\"Flat white\",\"quantity\":2,\"amount_lamports\":3000000},\
                      {\"name\":\"Croissant\",\"quantity\":1,\"amount_lamports\":1500000}]";

fn invoice_address(seed: u8) -> String {
    Pubkey::new_from_array([seed; 32]).to_string()
}

async fn temp_db() -> (libsql::Database, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("payvand-receipt-{}.db", auth::random_id()));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("schema");
    (db, path)
}

/// A cluster that knows this invoice only if `settled` says so.
async fn stub_cluster(settled: bool, invoice: &str) -> String {
    let pubkey = payments::parse_pubkey(invoice, "invoice").expect("address");
    let marker = STANDARD.encode(crate::payments::test_support::receipt_data(
        pubkey,
        1_767_225_600,
    ));
    let (endpoint, _hits) = crate::payments::test_support::stub_rpc(move |call| {
        let id = call.get("id").cloned().unwrap_or_default();
        let value = if settled {
            serde_json::json!([null, {
                "data": [marker, "base64"],
                "owner": "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J",
                "lamports": 1,
                "executable": false,
                "rentEpoch": 0
            }])
        } else {
            serde_json::json!([null, null])
        };
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {"context": {"slot": 1}, "value": value},
        })
    })
    .await;
    endpoint
}

/// The shop, the invoice's own row, and — when the cluster says so — the
/// settlement a receipt is built from.
async fn seed(db: &libsql::Database, endpoint: &str, shop_id: &str, invoice: &str, settled: bool) {
    let connection = db.connect().expect("connection");
    // A shop belongs to an account, and the account needs the wallet the
    // invoice was made to.
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES ('owner', 'owner@example.com', 'x', 'seller-wallet', 0)",
            (),
        )
        .await
        .expect("owner");
    connection
        .execute(
            "INSERT INTO shops (id, user_id, name, description, currency, created_at) \
             VALUES (?1, 'owner', 'Corner Shop', 'Flat whites', 'usdc', 0)",
            [shop_id.to_string()],
        )
        .await
        .expect("shop");
    connection
        .execute(
            "INSERT INTO invoice_meta (id, seller, reference, cluster, endpoint, currency, mint, \
                amount, memo, seller_user, reusable_id, paid_at, name, description, items, \
                shop_id, created_at) \
             VALUES (?1, 'seller-wallet', '', 'devnet', ?2, 'usdc', '', 7500000, 'Corner Shop', \
                'owner', '', 0, 'Corner Shop', 'Flat whites', ?3, ?4, 0)",
            (invoice, endpoint, ITEMS, shop_id),
        )
        .await
        .expect("invoice row");
    if settled {
        connection
            .execute(
                "INSERT INTO settled_payments (invoice, endpoint, seller, reference, mint, amount, \
                    memo, payer, created_at, settled_at, fee, seller_proceeds) \
                 VALUES (?1, ?2, 'seller-wallet', '', '', 7500000, 'Corner Shop', 'buyer-wallet', \
                    1767225600, 1767225600, 62782, 7437218)",
                (invoice, endpoint),
            )
            .await
            .expect("settlement row");
    }
}

async fn ask(
    state: &crate::AppState,
    shop_id: &str,
    invoice: &str,
    email: &str,
) -> ApiResult<Json<serde_json::Value>> {
    receipt(
        StateExtractor(state.clone()),
        HeaderMap::new(),
        PathExtractor(shop_id.to_string()),
        JsonExtractor(ReceiptRequest {
            invoice: invoice.to_string(),
            email: email.to_string(),
        }),
    )
    .await
}

async fn claims(db: &libsql::Database) -> i64 {
    let connection = db.connect().expect("connection");
    let mut rows = connection
        .query("SELECT COUNT(*) FROM receipt_emails", ())
        .await
        .expect("count");
    rows.next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("count")
}

/// Settlement is the chain's answer, not the request's: a markerless invoice is
/// refused, and nothing is claimed or sent.
#[tokio::test]
async fn an_unpaid_invoice_is_refused_before_anything_is_sent() {
    let (db, path) = temp_db().await;
    let invoice = invoice_address(1);
    let endpoint = stub_cluster(false, &invoice).await;
    seed(&db, &endpoint, "shop-1", &invoice, false).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    let refused = ask(&state, "shop-1", &invoice, "buyer@example.com").await;
    assert!(matches!(refused, Err(ApiError::Conflict(_))));
    assert_eq!(claims(&state.db).await, 0, "no claim for an unpaid invoice");

    let _ = std::fs::remove_file(path);
}

/// A settled invoice of another shop, or one that was never recorded, answers
/// the same: the endpoint must not say which invoices exist.
#[tokio::test]
async fn another_shops_invoice_is_not_found() {
    let (db, path) = temp_db().await;
    let invoice = invoice_address(2);
    let endpoint = stub_cluster(true, &invoice).await;
    seed(&db, &endpoint, "shop-1", &invoice, true).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    let missing = ask(&state, "shop-2", &invoice, "buyer@example.com").await;
    assert!(matches!(missing, Err(ApiError::NotFound(_))));
    let unknown = ask(&state, "shop-1", &invoice_address(9), "buyer@example.com").await;
    assert!(matches!(unknown, Err(ApiError::NotFound(_))));
    assert_eq!(claims(&state.db).await, 0);

    let _ = std::fs::remove_file(path);
}

/// One settled invoice, one address: the first ask sends, the second is a
/// no-op that still answers success. Another address is its own receipt.
#[tokio::test]
async fn a_settled_invoice_is_emailed_once_per_address() {
    let (db, path) = temp_db().await;
    let invoice = invoice_address(3);
    let endpoint = stub_cluster(true, &invoice).await;
    seed(&db, &endpoint, "shop-1", &invoice, true).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    for _ in 0..2 {
        let _ = ask(&state, "shop-1", &invoice, "Buyer@Example.com ")
            .await
            .expect("sent");
    }
    assert_eq!(claims(&state.db).await, 1, "the address is normalised");
    let _ = ask(&state, "shop-1", &invoice, "other@example.com")
        .await
        .expect("second address");
    assert_eq!(claims(&state.db).await, 2);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn a_bad_address_is_refused_without_a_claim() {
    let (db, path) = temp_db().await;
    let invoice = invoice_address(4);
    let endpoint = stub_cluster(true, &invoice).await;
    seed(&db, &endpoint, "shop-1", &invoice, true).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    for bad in ["", "   ", "not-an-address", "two@@at.example.com"] {
        let refused = ask(&state, "shop-1", &invoice, bad).await;
        assert!(matches!(refused, Err(ApiError::BadRequest(_))), "{bad}");
    }
    assert_eq!(claims(&state.db).await, 0);

    let _ = std::fs::remove_file(path);
}

/// The endpoint is public, so one caller gets three asks an hour per invoice.
#[tokio::test]
async fn the_fourth_ask_in_an_hour_is_refused() {
    let (db, path) = temp_db().await;
    let invoice = invoice_address(5);
    let endpoint = stub_cluster(true, &invoice).await;
    seed(&db, &endpoint, "shop-1", &invoice, true).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    for attempt in 0..3 {
        let _ = ask(
            &state,
            "shop-1",
            &invoice,
            &format!("buyer{attempt}@example.com"),
        )
        .await
        .expect("allowed");
    }
    let refused = ask(&state, "shop-1", &invoice, "buyer4@example.com").await;
    assert!(matches!(refused, Err(ApiError::TooManyRequests { .. })));

    let _ = std::fs::remove_file(path);
}
