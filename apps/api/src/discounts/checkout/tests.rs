use super::*;

async fn seeded_db() -> libsql::Database {
    let path = std::env::temp_dir().join(format!("payvand-discount-test-{}.db", auth::random_id()));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    db
}

async fn add_account(db: &libsql::Database, id: &str, email: &str, wallet: &str) {
    db.connect()
        .expect("connection")
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES (?1, ?2, 'unused-in-tests', ?3, 0)",
            (id, email, wallet),
        )
        .await
        .expect("account");
}

async fn add_code(db: &libsql::Database, user_id: &str, code: &str, percent_off: i64) {
    db.connect()
        .expect("connection")
        .execute(
            "INSERT INTO discount_codes (id, user_id, code, percent_off, created_at) \
             VALUES (?1, ?2, ?3, ?4, 0)",
            (format!("{user_id}-{code}"), user_id, code, percent_off),
        )
        .await
        .expect("code");
}

/// The attack the seller-address lookup closes: a buyer posts their own
/// account id next to a 99% code of theirs and asks for a price on someone
/// else's invoice.
#[tokio::test]
async fn prices_only_with_the_invoices_sellers_codes() {
    let db = seeded_db().await;
    add_account(&db, "seller-a", "a@example.com", "SellerWalletA").await;
    add_code(&db, "seller-a", "SAVE10", 10).await;
    add_account(&db, "buyer-b", "b@example.com", "BuyerWalletB").await;
    add_code(&db, "buyer-b", "MINE99", 99).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    let own = validate(
        State(state.clone()),
        Json(ValidateDiscountRequest {
            code: "save10".into(),
            seller: Some("SellerWalletA".into()),
            price_lamports: 1_000_000,
            buyer: None,
            currency: None,
            cluster: None,
        }),
    )
    .await
    .expect("the seller's own code prices the invoice")
    .0;
    assert_eq!(own.percent_off, 10);
    assert_eq!(own.discounted_lamports, 900_000);

    let attack = validate(
        State(state),
        Json(ValidateDiscountRequest {
            code: "MINE99".into(),
            seller: Some("SellerWalletA".into()),
            price_lamports: 1_000_000,
            buyer: None,
            currency: None,
            cluster: None,
        }),
    )
    .await;
    assert!(
        attack.is_err(),
        "a stranger's 99% code must not price this invoice"
    );
}

#[tokio::test]
async fn refuses_a_seller_without_an_account() {
    let db = seeded_db().await;
    add_account(&db, "buyer-b", "b@example.com", "BuyerWalletB").await;
    add_code(&db, "buyer-b", "MINE99", 99).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    let refused = validate(
        State(state),
        Json(ValidateDiscountRequest {
            code: "MINE99".into(),
            seller: Some("NobodyWallet".into()),
            price_lamports: 1_000_000,
            buyer: None,
            currency: None,
            cluster: None,
        }),
    )
    .await;
    assert!(refused.is_err());
}

async fn add_shop(db: &libsql::Database, id: &str, owner: &str) {
    db.connect()
        .expect("connection")
        .execute(
            "INSERT INTO shops (id, user_id, name, created_at) VALUES (?1, ?2, 'Cafe', 0)",
            (id, owner),
        )
        .await
        .expect("shop");
}

#[allow(clippy::too_many_arguments)]
async fn add_shop_code(
    db: &libsql::Database,
    id: &str,
    owner: &str,
    shop_id: &str,
    code: &str,
    kind: &str,
    percent_off: i64,
    amount_off: i64,
    max_discount: Option<i64>,
) {
    db.connect()
        .expect("connection")
        .execute(
            "INSERT INTO discount_codes \
                (id, user_id, shop_id, code, kind, percent_off, amount_off, \
                 max_discount, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0)",
            (
                id,
                owner,
                shop_id,
                code,
                kind,
                percent_off,
                amount_off,
                max_discount,
            ),
        )
        .await
        .expect("shop code");
}

/// A shop's fixed and capped codes live in the shared discount table now, but
/// they are scoped to the shop. The checkout validate endpoint prices only the
/// seller's account-wide codes, so a shop code must not apply to a seller's
/// invoice even when that seller owns the shop.
#[tokio::test]
async fn refuses_a_sellers_fixed_and_capped_shop_codes() {
    let db = seeded_db().await;
    add_account(&db, "seller-a", "a@example.com", "SellerWalletA").await;
    add_shop(&db, "shop-1", "seller-a").await;
    add_shop_code(
        &db,
        "fixed-code",
        "seller-a",
        "shop-1",
        "FIVE",
        "fixed",
        0,
        5_000_000,
        None,
    )
    .await;
    add_shop_code(
        &db,
        "capped-code",
        "seller-a",
        "shop-1",
        "CAP10",
        "percent",
        10,
        0,
        Some(5_000_000),
    )
    .await;
    add_code(&db, "seller-a", "SAVE10", 10).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    for code in ["FIVE", "CAP10"] {
        let refused = validate(
            State(state.clone()),
            Json(ValidateDiscountRequest {
                code: code.into(),
                seller: Some("SellerWalletA".into()),
                price_lamports: 20_000_000,
                buyer: None,
                currency: None,
                cluster: None,
            }),
        )
        .await;
        assert!(
            matches!(&refused, Err(ApiError::BadRequest(message)) if message.contains("not valid")),
            "a shop code must not price a seller invoice"
        );
    }

    // The seller's own account-wide code still works beside the shop codes.
    let own = validate(
        State(state),
        Json(ValidateDiscountRequest {
            code: "SAVE10".into(),
            seller: Some("SellerWalletA".into()),
            price_lamports: 20_000_000,
            buyer: None,
            currency: None,
            cluster: None,
        }),
    )
    .await
    .expect("account-wide code")
    .0;
    assert_eq!(own.percent_off, 10);
    assert_eq!(own.discounted_lamports, 18_000_000);
}

/// A shop owned by another seller cannot be priced through the first seller's
/// wallet, and its fixed or capped codes stay refused from either side.
#[tokio::test]
async fn refuses_a_shop_code_when_the_shop_belongs_to_another_seller() {
    let db = seeded_db().await;
    add_account(&db, "seller-a", "a@example.com", "SellerWalletA").await;
    add_account(&db, "seller-b", "b@example.com", "SellerWalletB").await;
    add_shop(&db, "shop-b", "seller-b").await;
    add_shop_code(
        &db,
        "fixed-code",
        "seller-b",
        "shop-b",
        "FIVE",
        "fixed",
        0,
        5_000_000,
        None,
    )
    .await;
    add_shop_code(
        &db,
        "capped-code",
        "seller-b",
        "shop-b",
        "CAP10",
        "percent",
        10,
        0,
        Some(5_000_000),
    )
    .await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    for seller in ["SellerWalletA", "SellerWalletB"] {
        for code in ["FIVE", "CAP10"] {
            let refused = validate(
                State(state.clone()),
                Json(ValidateDiscountRequest {
                    code: code.into(),
                    seller: Some(seller.into()),
                    price_lamports: 20_000_000,
                    buyer: None,
                    currency: None,
                    cluster: None,
                }),
            )
            .await;
            assert!(
                matches!(&refused, Err(ApiError::BadRequest(message)) if message.contains("not valid")),
                "{seller} must not price another seller's shop code {code}"
            );
        }
    }
}

async fn token_for(db: &libsql::Database, user_id: &str) -> String {
    let connection = db.connect().expect("connection");
    auth::issue_session(&connection, user_id)
        .await
        .expect("session")
}

fn bearer(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        axum::http::header::AUTHORIZATION,
        format!("Bearer {token}").parse().expect("header value"),
    );
    headers
}

async fn add_settlement(db: &libsql::Database, invoice: &str, seller: &str, payer: &str) {
    db.connect()
        .expect("connection")
        .execute(
            "INSERT INTO settled_payments \
                (invoice, endpoint, seller, reference, mint, amount, memo, payer, created_at, settled_at) \
             VALUES (?1, 'https://api.devnet.solana.com', ?2, 'ref', '', 1000000, '', ?3, 0, 0)",
            (invoice, seller, payer),
        )
        .await
        .expect("settlement");
}

/// The code is once per buyer wallet: recorded from a settled invoice's
/// payer, refused at validation for that wallet, and still free for another.
#[tokio::test]
async fn records_a_code_once_per_buyer_wallet() {
    let db = seeded_db().await;
    add_account(&db, "seller-a", "a@example.com", "SellerWalletA").await;
    add_code(&db, "seller-a", "SAVE10", 10).await;
    add_settlement(&db, "InvoiceOne", "SellerWalletA", "BuyerWallet").await;
    add_settlement(&db, "InvoiceTwo", "SellerWalletA", "BuyerWallet").await;
    let seller_token = token_for(&db, "seller-a").await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    let preview = |buyer: &'static str| ValidateDiscountRequest {
        code: "SAVE10".into(),
        seller: Some("SellerWalletA".into()),
        price_lamports: 1_000_000,
        buyer: Some(buyer.into()),
        currency: None,
        cluster: None,
    };
    let use_request = |invoice: &'static str| UseDiscountRequest {
        code: "SAVE10".into(),
        seller: "SellerWalletA".into(),
        invoice: invoice.into(),
    };

    // Before the payment, the wallet is free to price the invoice.
    assert!(validate(State(state.clone()), Json(preview("BuyerWallet")))
        .await
        .is_ok());

    // Once the invoice has settled, its seller's session records the use
    // against the invoice's payer.
    let _ = use_code(
        State(state.clone()),
        bearer(&seller_token),
        Json(use_request("InvoiceOne")),
    )
    .await
    .expect("recorded");

    let refused = validate(State(state.clone()), Json(preview("BuyerWallet"))).await;
    assert!(
        matches!(&refused, Err(ApiError::BadRequest(message)) if message.contains("already been used")),
        "the same wallet must not price with the code twice"
    );
    // Another wallet still can.
    assert!(validate(State(state.clone()), Json(preview("OtherWallet")))
        .await
        .is_ok());

    // Reporting the same invoice again is the same use...
    assert!(use_code(
        State(state.clone()),
        bearer(&seller_token),
        Json(use_request("InvoiceOne"))
    )
    .await
    .is_ok());
    // ...while a second invoice from the same wallet is a second use.
    assert!(use_code(
        State(state.clone()),
        bearer(&seller_token),
        Json(use_request("InvoiceTwo"))
    )
    .await
    .is_err());

    // An invoice nobody has paid proves nothing, so no use is recorded.
    assert!(use_code(
        State(state),
        bearer(&seller_token),
        Json(use_request("Unsettled"))
    )
    .await
    .is_err());
}

/// The abuse the session requirement closes: with a settled invoice and a
/// code name, a stranger could otherwise spend that buyer's copy of the
/// code. Only the seller who owns the invoice may record the use.
#[tokio::test]
async fn a_stranger_cannot_burn_a_buyers_code() {
    let db = seeded_db().await;
    add_account(&db, "seller-a", "a@example.com", "SellerWalletA").await;
    add_code(&db, "seller-a", "SAVE10", 10).await;
    // A second seller with a code of the same name, so the check under test
    // is the invoice's seller, not merely whether the code resolves.
    add_account(&db, "seller-b", "b@example.com", "SellerWalletB").await;
    add_code(&db, "seller-b", "SAVE10", 10).await;
    add_settlement(&db, "InvoiceOne", "SellerWalletA", "BuyerWallet").await;
    let stranger_token = token_for(&db, "seller-b").await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };

    let request = UseDiscountRequest {
        code: "SAVE10".into(),
        seller: "SellerWalletA".into(),
        invoice: "InvoiceOne".into(),
    };

    // No session: nothing is recorded.
    assert!(matches!(
        use_code(
            State(state.clone()),
            HeaderMap::new(),
            Json(request.clone())
        )
        .await,
        Err(ApiError::Unauthorized)
    ));

    // Another seller cannot record a use against this seller's code.
    assert!(matches!(
        use_code(
            State(state.clone()),
            bearer(&stranger_token),
            Json(request.clone())
        )
        .await,
        Err(ApiError::Forbidden(_))
    ));

    // Nor against their own code on someone else's settled invoice.
    let theirs = UseDiscountRequest {
        code: "SAVE10".into(),
        seller: "SellerWalletB".into(),
        invoice: "InvoiceOne".into(),
    };
    assert!(
        use_code(State(state.clone()), bearer(&stranger_token), Json(theirs))
            .await
            .is_err()
    );

    // The buyer's code is untouched: the preview still prices it.
    assert!(validate(
        State(state),
        Json(ValidateDiscountRequest {
            code: "SAVE10".into(),
            seller: Some("SellerWalletA".into()),
            price_lamports: 1_000_000,
            buyer: Some("BuyerWallet".into()),
            currency: None,
            cluster: None,
        })
    )
    .await
    .is_ok());
}

/// A code that would leave less than the smallest payment is refused before
/// the buyer pays, in the currency the invoice charges.
#[tokio::test]
async fn refuses_a_code_that_takes_the_price_below_the_minimum() {
    let db = seeded_db().await;
    crate::config::seed_test_config();
    add_account(&db, "seller-a", "a@example.com", "SellerWalletA").await;
    add_code(&db, "seller-a", "HALF", 50).await;
    let state = crate::AppState {
        db: std::sync::Arc::new(db),
    };
    let price_on = |cluster: &'static str, price_lamports: u64| {
        validate(
            State(state.clone()),
            Json(ValidateDiscountRequest {
                code: "HALF".into(),
                seller: Some("SellerWalletA".into()),
                price_lamports,
                buyer: None,
                currency: Some("usdc".into()),
                cluster: Some(cluster.into()),
            }),
        )
    };
    let price = |price_lamports| price_on("devnet", price_lamports);
    // A minimum that cannot be read does not take a valid code away.
    assert!(price_on("no-such-cluster", 126_969).await.is_ok());
    assert!(matches!(
        price(126_969).await,
        Err(ApiError::PriceTooSmall {
            discounted: true,
            minimum: 63_485,
            ..
        })
    ));
    assert_eq!(
        price(126_970)
            .await
            .expect("exactly the minimum")
            .0
            .discounted_lamports,
        63_485
    );
}
