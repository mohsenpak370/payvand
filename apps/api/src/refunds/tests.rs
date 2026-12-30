use super::*;
use axum::extract::{Json as JsonExtractor, State as StateExtractor};
use axum::http::HeaderMap;

async fn temp_db() -> (libsql::Database, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("payvand-refund-test-{}.db", auth::random_id()));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    (db, path)
}

fn key(byte: u8) -> Pubkey {
    Pubkey::from([byte; 32])
}

fn signature(byte: u8) -> String {
    bs58::encode([byte; 64]).into_string()
}

fn header(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        axum::http::header::AUTHORIZATION,
        format!("Bearer {token}").parse().expect("header"),
    );
    headers
}

async fn signup(state: &crate::AppState, email: &str) -> String {
    crate::auth::signup(
        StateExtractor(state.clone()),
        JsonExtractor(crate::auth::SignupRequest {
            email: email.to_string(),
            password: "correct horse battery staple".into(),
        }),
    )
    .await
    .expect("signup")
    .0
    .token
}

async fn user_id(db: &libsql::Database, email: &str) -> String {
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query("SELECT id FROM users WHERE email = ?1", [email.to_string()])
        .await
        .expect("user");
    rows.next()
        .await
        .expect("row")
        .expect("user")
        .get(0)
        .expect("id")
}

/// A shop of `user`'s, with a paid invoice of `amount` SOL in `settled_payments`.
#[allow(clippy::too_many_arguments)]
async fn seed_paid_invoice(
    db: &libsql::Database,
    user: &str,
    shop: &str,
    seller: &Pubkey,
    buyer: &Pubkey,
    invoice: &Pubkey,
    amount: u64,
) {
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT OR IGNORE INTO users (id, email, password_hash, wallet, created_at) \
             VALUES (?1, ?2, 'x', NULL, 0)",
            (user.to_string(), format!("{user}@example.com")),
        )
        .await
        .expect("user");
    connection
        .execute(
            "UPDATE users SET wallet = ?1 WHERE id = ?2",
            (seller.to_string(), user.to_string()),
        )
        .await
        .expect("wallet");
    connection
        .execute(
            "INSERT INTO shops (id, user_id, name, description, currency, created_at) \
             VALUES (?1, ?2, 'Corner Shop', '', 'sol', 0)",
            (shop.to_string(), user.to_string()),
        )
        .await
        .expect("shop");
    connection
        .execute(
            "INSERT INTO invoice_meta \
                (id, seller, reference, cluster, endpoint, currency, mint, amount, memo, \
                 seller_user, reusable_id, paid_at, name, description, items, shop_id, created_at) \
             VALUES (?1, ?2, '', 'devnet', 'https://api.devnet.solana.com', 'sol', '', ?3, \
                 '', ?4, '', 1, 'Coffee', '', '[]', ?5, 0)",
            libsql::params![
                invoice.to_string(),
                seller.to_string(),
                amount as i64,
                user.to_string(),
                shop.to_string()
            ],
        )
        .await
        .expect("invoice");
    connection
        .execute(
            "INSERT INTO settled_payments \
                (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                 created_at, settled_at, fee, seller_proceeds) \
             VALUES (?1, 'https://api.devnet.solana.com', ?2, '', '', ?3, '', ?4, 1, 2, NULL, NULL)",
            libsql::params![
                invoice.to_string(),
                seller.to_string(),
                amount as i64,
                buyer.to_string()
            ],
        )
        .await
        .expect("settlement");
}

fn refund_input<'a>(
    invoice: &'a str,
    endpoint: &'a str,
    paid: &'a Paid,
    amount: u64,
    signature: &'a str,
) -> RefundInput<'a> {
    RefundInput {
        invoice,
        endpoint,
        shop_id: "shop-1",
        user_id: "user-1",
        paid,
        amount,
        signature,
        note: "",
    }
}

/// A SOL refund is only the seller's confirmed transfer to the buyer for the
/// exact amount: another destination, another amount or a failed transaction
/// does not count.
#[test]
fn a_sol_refund_must_be_a_confirmed_transfer_to_the_buyer() {
    let seller = key(1);
    let buyer = key(2);
    let other = key(3);
    let tx = |source: &str, destination: &str, lamports: u64, err: serde_json::Value| {
        serde_json::json!({
            "meta": { "err": err },
            "transaction": { "message": { "instructions": [{
                "programId": spl::SYSTEM_PROGRAM,
                "program": "system",
                "parsed": {
                    "type": "transfer",
                    "info": {
                        "source": source,
                        "destination": destination,
                        "lamports": lamports
                    }
                }
            }] } }
        })
    };

    let good = tx(
        &seller.to_string(),
        &buyer.to_string(),
        1_000,
        serde_json::Value::Null,
    );
    assert!(transfer_refund_matches(
        &good, &seller, &buyer, "sol", None, 1_000
    ));
    assert!(
        !transfer_refund_matches(&good, &seller, &buyer, "sol", None, 999),
        "a smaller transfer is not the refund"
    );
    assert!(
        !transfer_refund_matches(
            &tx(
                &seller.to_string(),
                &other.to_string(),
                1_000,
                serde_json::Value::Null
            ),
            &seller,
            &buyer,
            "sol",
            None,
            1_000
        ),
        "a transfer to someone else is not the refund"
    );
    assert!(
        !transfer_refund_matches(
            &tx(
                &seller.to_string(),
                &buyer.to_string(),
                1_000,
                serde_json::json!("InsufficientFunds")
            ),
            &seller,
            &buyer,
            "sol",
            None,
            1_000
        ),
        "a failed transaction is not a refund"
    );

    // Two small transfers that add up to the amount are not one refund.
    let split = serde_json::json!({
        "meta": { "err": serde_json::Value::Null },
        "transaction": { "message": { "instructions": [
            {
                "programId": spl::SYSTEM_PROGRAM,
                "program": "system",
                "parsed": {
                    "type": "transfer",
                    "info": {
                        "source": seller.to_string(),
                        "destination": buyer.to_string(),
                        "lamports": 500u64
                    }
                }
            },
            {
                "programId": spl::SYSTEM_PROGRAM,
                "program": "system",
                "parsed": {
                    "type": "transfer",
                    "info": {
                        "source": seller.to_string(),
                        "destination": buyer.to_string(),
                        "lamports": 500u64
                    }
                }
            }
        ] } }
    });
    assert!(
        !transfer_refund_matches(&split, &seller, &buyer, "sol", None, 1_000),
        "two transfers that add up to the amount are not one refund"
    );
}

/// A token refund must move the invoice's mint from the seller's associated
/// token account to the buyer's, for the exact base-unit amount.
#[test]
fn a_token_refund_must_be_a_confirmed_transfer_of_the_invoice_mint() {
    let seller = key(1);
    let buyer = key(2);
    let mint = key(4);
    let wrong_mint = key(5);
    let source = spl::ata_for(&seller, &mint);
    let destination = spl::ata_for(&buyer, &mint);
    let tx = |mint_text: &str, units: &str, err: serde_json::Value| {
        serde_json::json!({
            "meta": { "err": err },
            "transaction": { "message": { "instructions": [{
                "programId": spl::TOKEN_PROGRAM,
                "program": "spl-token",
                "parsed": {
                    "type": "transferChecked",
                    "info": {
                        "source": source.to_string(),
                        "destination": destination.to_string(),
                        "mint": mint_text,
                        "authority": seller.to_string(),
                        "tokenAmount": { "amount": units, "decimals": 6 }
                    }
                }
            }] } }
        })
    };

    let good = tx(&mint.to_string(), "5000000", serde_json::Value::Null);
    assert!(transfer_refund_matches(
        &good,
        &seller,
        &buyer,
        "usdc",
        Some(mint),
        5_000_000
    ));
    assert!(
        !transfer_refund_matches(&good, &seller, &buyer, "usdc", Some(mint), 4_999_999),
        "the amount has to match"
    );
    assert!(
        !transfer_refund_matches(
            &tx(&wrong_mint.to_string(), "5000000", serde_json::Value::Null),
            &seller,
            &buyer,
            "usdc",
            Some(mint),
            5_000_000
        ),
        "another mint is not the refund"
    );
}

/// The same invoice can be refunded in parts up to what the buyer paid; the
/// part after that is refused.
#[tokio::test]
async fn partial_refunds_add_up_and_never_pass_the_paid_amount() {
    let (db, path) = temp_db().await;
    let paid = Paid {
        seller: key(1).to_string(),
        buyer: key(2).to_string(),
        currency: "sol".to_string(),
        mint: String::new(),
        amount: 1_000,
    };
    let endpoint = "https://api.devnet.solana.com";
    let invoice = key(9).to_string();

    let first = record_refund(
        &db,
        refund_input(&invoice, endpoint, &paid, 400, &signature(1)),
    )
    .await
    .expect("first partial");
    assert_eq!(first.0.refunded, 400);
    assert_eq!(first.0.remaining, 600);

    let second = record_refund(
        &db,
        refund_input(&invoice, endpoint, &paid, 600, &signature(2)),
    )
    .await
    .expect("second partial");
    assert_eq!(second.0.refunded, 1_000);
    assert_eq!(second.0.remaining, 0);

    let over = record_refund(
        &db,
        refund_input(&invoice, endpoint, &paid, 1, &signature(3)),
    )
    .await;
    assert!(
        matches!(over, Err(ApiError::BadRequest(_))),
        "a refund past the paid amount is refused"
    );
    assert_eq!(
        sum_refunded(&db, &invoice, endpoint).await.expect("sum"),
        1_000
    );

    let _ = std::fs::remove_file(path);
}

/// One transaction signature can record only one refund.
#[tokio::test]
async fn a_signature_cannot_record_two_refunds() {
    let (db, path) = temp_db().await;
    let paid = Paid {
        seller: key(1).to_string(),
        buyer: key(2).to_string(),
        currency: "sol".to_string(),
        mint: String::new(),
        amount: 1_000,
    };
    let endpoint = "https://api.devnet.solana.com";
    let sig = signature(7);
    let _ = record_refund(
        &db,
        refund_input(&key(9).to_string(), endpoint, &paid, 1_000, &sig),
    )
    .await
    .expect("first refund");
    assert!(signature_used(&db, &sig).await.expect("used"));

    let again = record_refund(
        &db,
        refund_input(&key(10).to_string(), endpoint, &paid, 1_000, &sig),
    )
    .await;
    assert!(matches!(again, Err(ApiError::Conflict(_))));

    let _ = std::fs::remove_file(path);
}

/// Only a settled payment is refundable: an unpaid or an expired invoice is a
/// conflict, not a bad request.
#[test]
fn unpaid_and_expired_payments_are_not_refundable() {
    assert!(ensure_settled(PaymentStatus::Settled).is_ok());
    for status in [
        PaymentStatus::Pending,
        PaymentStatus::Expired,
        PaymentStatus::Missing,
        PaymentStatus::Refunded,
    ] {
        assert!(
            matches!(ensure_settled(status), Err(ApiError::Conflict(_))),
            "{status:?}"
        );
    }
    assert!(matches!(
        validate_amount(0, 100),
        Err(ApiError::BadRequest(_))
    ));
    assert!(matches!(
        validate_amount(101, 100),
        Err(ApiError::BadRequest(_))
    ));
    assert!(validate_amount(100, 100).is_ok());
}

/// Only the shop's owning account, with the wallet the invoice names, can
/// refund its payments.
#[tokio::test]
async fn only_the_shops_own_account_and_wallet_can_refund() {
    let (db, path) = temp_db().await;
    let seller = key(1);
    let buyer = key(2);
    let invoice = key(9);
    seed_paid_invoice(&db, "user-1", "shop-1", &seller, &buyer, &invoice, 1_000).await;

    let row = read_invoice(&db, &invoice.to_string(), "user-1", "shop-1")
        .await
        .expect("read")
        .expect("this account's shop payment");
    assert_eq!(row.seller, seller.to_string());
    assert_eq!(row.currency, "sol");
    assert!(
        read_invoice(&db, &invoice.to_string(), "user-2", "shop-1")
            .await
            .expect("read")
            .is_none(),
        "another account cannot read the invoice"
    );
    assert!(
        read_invoice(&db, &invoice.to_string(), "user-1", "shop-2")
            .await
            .expect("read")
            .is_none(),
        "the invoice belongs to its own shop"
    );
    assert!(matches!(
        ensure_wallet(&seller.to_string(), &buyer.to_string()),
        Err(ApiError::Forbidden(_))
    ));
    assert!(ensure_wallet(&seller.to_string(), &seller.to_string()).is_ok());

    let _ = std::fs::remove_file(path);
}

/// The route refuses an over-refund and a different wallet before it asks the
/// cluster about any transfer.
#[tokio::test]
async fn the_route_refuses_an_over_refund_before_the_chain() {
    let (db, path) = temp_db().await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };
    let token = signup(&state, "seller@example.com").await;
    let user = user_id(&state.db, "seller@example.com").await;
    let seller = key(1);
    let buyer = key(2);
    let invoice = key(9);
    seed_paid_invoice(&state.db, &user, "shop-1", &seller, &buyer, &invoice, 1_000).await;

    let over = refund(
        StateExtractor(state.clone()),
        header(&token),
        Path("shop-1".to_string()),
        JsonExtractor(RefundRequest {
            invoice: invoice.to_string(),
            amount: 2_000,
            signature: signature(5),
            note: String::new(),
        }),
    )
    .await;
    assert!(matches!(over, Err(ApiError::BadRequest(_))));

    // Another linked wallet cannot refund this invoice: the row names `seller`.
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "UPDATE users SET wallet = ?1 WHERE id = ?2",
            (key(3).to_string(), user.clone()),
        )
        .await
        .expect("wallet");
    drop(connection);
    let wrong_wallet = refund(
        StateExtractor(state.clone()),
        header(&token),
        Path("shop-1".to_string()),
        JsonExtractor(RefundRequest {
            invoice: invoice.to_string(),
            amount: 500,
            signature: signature(6),
            note: String::new(),
        }),
    )
    .await;
    assert!(matches!(wrong_wallet, Err(ApiError::Forbidden(_))));

    let _ = std::fs::remove_file(path);
}

/// The history's refund summary is the sum of an invoice's rows and the latest
/// time one was recorded.
#[tokio::test]
async fn refunds_are_summed_per_invoice_for_the_history() {
    let (db, path) = temp_db().await;
    let paid = Paid {
        seller: key(1).to_string(),
        buyer: key(2).to_string(),
        currency: "sol".to_string(),
        mint: String::new(),
        amount: 1_000,
    };
    let endpoint = "https://api.devnet.solana.com";
    let invoice = key(9).to_string();
    let _ = record_refund(
        &db,
        refund_input(&invoice, endpoint, &paid, 400, &signature(1)),
    )
    .await
    .expect("first");
    let _ = record_refund(
        &db,
        refund_input(&invoice, endpoint, &paid, 100, &signature(2)),
    )
    .await
    .expect("second");

    let summaries = refunds_by_invoice(&db, std::slice::from_ref(&invoice)).await;
    let summary = summaries.get(&invoice).expect("summary");
    assert_eq!(summary.amount, 500);
    assert!(summary.refunded_at_unix > 0);

    let _ = std::fs::remove_file(path);
}

/// A refund earns the `refund_given` badge, gives no XP and reverses none; a
/// partial and a full refund of one invoice are the same badge event.
#[tokio::test]
async fn a_refund_earns_the_badge_and_keeps_the_sellers_xp() {
    let (db, path) = temp_db().await;
    let seller = key(1);
    let buyer = key(2);
    let invoice = key(9);
    seed_paid_invoice(&db, "user-1", "shop-1", &seller, &buyer, &invoice, 1_000).await;
    let endpoint = "https://api.devnet.solana.com";
    let paid = Paid {
        seller: seller.to_string(),
        buyer: buyer.to_string(),
        currency: "sol".to_string(),
        mint: String::new(),
        amount: 1_000,
    };
    let invoice_text = invoice.to_string();
    crate::progress::award(
        &db,
        crate::progress::Award {
            user_id: "user-1",
            kind: crate::progress::EventKind::SellerSale,
            source_key: &invoice_text,
            created_at: 100,
        },
    )
    .await
    .expect("sale award");

    let _ = record_refund(
        &db,
        refund_input(&invoice_text, endpoint, &paid, 400, &signature(1)),
    )
    .await
    .expect("partial refund");
    let progress = crate::progress::read(&db, "user-1")
        .await
        .expect("progress");
    assert_eq!(progress.xp, 15, "a refund keeps the sale's XP");
    let badge = progress
        .badges
        .iter()
        .find(|badge| badge.key == "refund_given")
        .expect("badge");
    assert!(badge.earned);
    assert_eq!(badge.progress, 1);

    let _ = record_refund(
        &db,
        refund_input(&invoice_text, endpoint, &paid, 600, &signature(2)),
    )
    .await
    .expect("full refund");
    let progress = crate::progress::read(&db, "user-1")
        .await
        .expect("progress");
    assert_eq!(progress.xp, 15, "a full refund reverses no XP");
    let badge = progress
        .badges
        .iter()
        .find(|badge| badge.key == "refund_given")
        .expect("badge");
    assert!(badge.earned);
    assert_eq!(badge.progress, 1);
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM progress_events \
             WHERE user_id = 'user-1' AND kind = 'refund_issued'",
            (),
        )
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value");
    assert_eq!(count, 1, "two refunds on one invoice are one badge event");

    let _ = std::fs::remove_file(path);
}

/// A progress write that fails is logged and swallowed: the refund is still
/// recorded.
#[tokio::test]
async fn a_progress_failure_does_not_fail_a_refund() {
    let (db, path) = temp_db().await;
    let seller = key(1);
    let buyer = key(2);
    let invoice = key(9);
    seed_paid_invoice(&db, "user-1", "shop-1", &seller, &buyer, &invoice, 1_000).await;
    let endpoint = "https://api.devnet.solana.com";
    let paid = Paid {
        seller: seller.to_string(),
        buyer: buyer.to_string(),
        currency: "sol".to_string(),
        mint: String::new(),
        amount: 1_000,
    };
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "CREATE TRIGGER refuse_progress BEFORE INSERT ON progress_events \
             BEGIN SELECT RAISE(ABORT, 'blocked'); END",
            (),
        )
        .await
        .expect("trigger");
    drop(connection);
    let invoice_text = invoice.to_string();
    let response = record_refund(
        &db,
        refund_input(&invoice_text, endpoint, &paid, 1_000, &signature(3)),
    )
    .await;
    assert!(
        response.is_ok(),
        "a failed progress write must not fail the refund"
    );
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM refunds WHERE invoice = ?1",
            libsql::params![invoice_text],
        )
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value");
    assert_eq!(count, 1);

    let _ = std::fs::remove_file(path);
}
