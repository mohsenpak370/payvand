use super::*;
use crate::payments::{PaymentItem, PaymentStatus};
use crate::wallet::fixtures::{bearer, signup, test_state, wallet_fixture};
use axum::extract::{Path, Query as QueryExtractor, State as StateExtractor};

fn transaction(id: &str, settled_at: i64) -> MyTransaction {
    MyTransaction {
        id: id.to_string(),
        direction: "received".to_string(),
        counterparty: "buyer-wallet".to_string(),
        currency: "usdc".to_string(),
        amount: 7_500_000,
        decimals: 6,
        amount_lamports: 0,
        memo: "Corner Shop".to_string(),
        name: "Corner Shop".to_string(),
        description: String::new(),
        from_shop: true,
        shop_id: Some("shop-1".to_string()),
        rating: None,
        items: vec![PaymentItem {
            name: "Flat white".to_string(),
            quantity: 2,
            amount_lamports: 3_000_000,
        }],
        status: PaymentStatus::Settled,
        refunded_amount: 0,
        refunded_at_unix: None,
        created_at_unix: settled_at,
        settled_at_unix: settled_at,
        fee: Some(62_782),
        seller_proceeds: Some(7_437_218),
    }
}

#[test]
fn the_header_names_every_column_once() {
    let csv = table(&[], "devnet");
    assert_eq!(csv, format!("{COLUMNS}\n"));
    assert_eq!(COLUMNS.split(',').count(), 16);
}

#[test]
fn a_row_carries_base_units_and_the_decimal_amount() {
    let row = transaction(
        "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J",
        1_767_225_600,
    );
    let csv = table(&[&row], "devnet");
    let line = csv.lines().nth(1).expect("a row");
    let fields: Vec<&str> = line.split(',').collect();
    assert_eq!(fields[0], "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J");
    assert_eq!(fields[1], "2026-01-01T00:00:00Z");
    assert_eq!(fields[2], "settled");
    assert_eq!(fields[3], "usdc");
    assert_eq!(fields[7], "7500000", "base units");
    assert_eq!(fields[8], "6", "decimals");
    assert_eq!(fields[9], "7.50", "the same amount, readable");
    assert_eq!(fields[10], "62782");
    assert_eq!(fields[11], "7437218");
    assert_eq!(fields[12], "2 × Flat white");
    assert_eq!(fields[13], "devnet");
    assert_eq!(fields[14], "0", "nothing refunded yet");
    assert_eq!(fields[15], "");
    assert!(csv.ends_with('\n'), "every row ends with a newline");
}

/// A fully refunded payment says so in its status, with the amount returned and
/// when.
#[test]
fn a_refunded_row_carries_its_status_amount_and_time() {
    let mut row = transaction(
        "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J",
        1_767_225_600,
    );
    row.status = PaymentStatus::Refunded;
    row.refunded_amount = 7_500_000;
    row.refunded_at_unix = Some(1_767_312_000);
    let csv = table(&[&row], "devnet");
    let fields: Vec<&str> = csv.lines().nth(1).expect("a row").split(',').collect();
    assert_eq!(fields[2], "refunded");
    assert_eq!(fields[14], "7500000");
    assert_eq!(fields[15], "2026-01-02T00:00:00Z");
}

/// A comma, a quote and a newline are all data: quoted, and the inner quotes
/// doubled, so a spreadsheet reads one product name rather than two columns.
#[test]
fn awkward_fields_are_quoted_as_rfc_4180_says() {
    assert_eq!(cell("plain"), "plain");
    assert_eq!(cell("a,b"), "\"a,b\"");
    assert_eq!(cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    assert_eq!(cell("two\nlines"), "\"two\nlines\"");
    assert_eq!(cell(" padded "), "\" padded \"");
    assert_eq!(cell(""), "");
}

/// A product name starting with `=` is text, not a formula.
#[test]
fn a_formula_lookalike_is_made_text() {
    assert_eq!(cell("=SUM(A1:A9)"), "'=SUM(A1:A9)");
    assert_eq!(cell("+1"), "'+1");
    assert_eq!(cell("-1"), "'-1");
    assert_eq!(cell("@user"), "'@user");
    // A quoted formula is still guarded, inside its quotes.
    assert_eq!(cell("=a,b"), "\"'=a,b\"");
}

#[test]
fn an_empty_range_is_unbounded() {
    let (from, to) = range(&ExportQuery::default()).expect("no range");
    assert_eq!((from, to), (None, None));
    let (from, to) = range(&ExportQuery {
        from: Some("  ".into()),
        to: Some(String::new()),
    })
    .expect("blank is no range");
    assert_eq!((from, to), (None, None));
}

#[test]
fn the_end_of_the_range_is_the_whole_day() {
    let (from, to) = range(&ExportQuery {
        from: Some("2026-01-01".into()),
        to: Some("2026-01-31".into()),
    })
    .expect("a month");
    assert_eq!(from, Some(1_767_225_600));
    // 2026-01-31 23:59:59 is still in it; 2026-02-01 is not.
    assert_eq!(to, Some(1_769_904_000));
    assert!(in_range(1_767_225_600, from, to));
    assert!(in_range(1_769_903_999, from, to));
    assert!(!in_range(1_769_904_000, from, to));
    assert!(!in_range(1_767_225_599, from, to));
}

#[test]
fn a_range_that_makes_no_sense_is_refused_with_its_reason() {
    let refused = |from: &str, to: &str| {
        range(&ExportQuery {
            from: Some(from.into()),
            to: Some(to.into()),
        })
        .expect_err("refused")
        .to_string()
    };
    assert!(refused("2026-02-30", "2026-03-01").contains("YYYY-MM-DD"));
    assert!(refused("2026-03-01", "2026-02-01").contains("on or before"));
    // More than a year: a typo in a year must not become a longer read.
    assert!(refused("2024-01-01", "2026-01-01").contains("at most 366 days"));
}

/// A settlement outside the range is not in the file, and one inside is.
#[tokio::test]
async fn the_file_holds_the_shop_payments_in_the_range() {
    let (state, path) = test_state().await;
    let token = signup(&state, "export@example.com").await;
    let (wallet, _key) = wallet_fixture(11);

    // The account's own shop, its wallet, and two recorded settlements.
    let connection = state.db.connect().expect("connection");
    let user_id: String = {
        let mut rows = connection
            .query(
                "SELECT id FROM users WHERE email = ?1",
                ["export@example.com"],
            )
            .await
            .expect("user");
        rows.next()
            .await
            .expect("row")
            .expect("user")
            .get(0)
            .expect("id")
    };
    connection
        .execute(
            "UPDATE users SET wallet = ?1 WHERE id = ?2",
            (wallet.clone(), user_id.clone()),
        )
        .await
        .expect("wallet linked");
    connection
        .execute(
            "INSERT INTO shops (id, user_id, name, description, currency, created_at) \
             VALUES ('shop-1', ?1, 'Corner Shop', 'Flat whites', 'usdc', 0)",
            [user_id.clone()],
        )
        .await
        .expect("shop");

    let cluster = crate::payments::default_cluster();
    let endpoint = crate::payments::resolve_endpoint(None, &cluster).expect("endpoint");
    let inside = "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J";
    let outside = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    for (invoice, settled_at) in [(inside, 1_767_225_600), (outside, 1_769_990_400)] {
        connection
            .execute(
                "INSERT INTO invoice_meta (id, seller, reference, cluster, endpoint, currency, mint, \
                    amount, memo, seller_user, reusable_id, paid_at, name, description, items, \
                    shop_id, created_at) \
                 VALUES (?1, ?2, '', ?3, ?4, 'usdc', '', 7500000, 'Corner Shop', ?5, '', ?6, \
                    'Corner Shop', 'Flat whites', '[]', 'shop-1', 0)",
                (
                    invoice,
                    wallet.clone(),
                    cluster.clone(),
                    endpoint.clone(),
                    user_id.clone(),
                    settled_at,
                ),
            )
            .await
            .expect("invoice row");
        connection
            .execute(
                "INSERT INTO settled_payments (invoice, endpoint, seller, reference, mint, amount, \
                    memo, payer, created_at, settled_at, fee, seller_proceeds) \
                 VALUES (?1, ?2, ?3, '', '', 7500000, 'Corner Shop', 'buyer-wallet', ?4, ?4, 62782, 7437218)",
                (invoice, endpoint.clone(), wallet.clone(), settled_at),
            )
            .await
            .expect("settlement row");
    }

    let response = shop_transactions_csv(
        StateExtractor(state.clone()),
        bearer(&token),
        Path("shop-1".to_string()),
        QueryExtractor(ExportQuery {
            from: Some("2026-01-01".into()),
            to: Some("2026-01-31".into()),
        }),
    )
    .await
    .expect("export");

    assert_eq!(response.status(), axum::http::StatusCode::OK);
    assert_eq!(
        response.headers().get(header::CONTENT_TYPE).expect("type"),
        "text/csv; charset=utf-8"
    );
    assert_eq!(
        response
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .expect("disposition"),
        "attachment; filename=\"shop-shop-1-payments.csv\""
    );
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let csv = String::from_utf8(body.to_vec()).expect("utf8");
    assert!(csv.starts_with(COLUMNS), "{csv}");
    assert!(
        csv.contains(inside),
        "the January payment is in the file: {csv}"
    );
    assert!(
        !csv.contains(outside),
        "February is outside the range: {csv}"
    );
    // One header and one row.
    assert_eq!(csv.lines().count(), 2);
    // The seller's own numbers are the file's business, unlike the receipt.
    assert!(csv.contains("62782"), "{csv}");

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn the_export_gates_like_the_shop_page() {
    let (state, path) = test_state().await;
    let token = signup(&state, "gated@example.com").await;
    let query = || QueryExtractor(ExportQuery::default());

    let anonymous = shop_transactions_csv(
        StateExtractor(state.clone()),
        HeaderMap::new(),
        Path("shop-1".to_string()),
        query(),
    )
    .await;
    assert!(matches!(anonymous, Err(ApiError::Unauthorized)));

    // No shop of this account answers the same as no shop at all.
    let missing = shop_transactions_csv(
        StateExtractor(state.clone()),
        bearer(&token),
        Path("shop-1".to_string()),
        query(),
    )
    .await;
    assert!(matches!(missing, Err(ApiError::BadRequest(_))));

    // With the shop, the linked wallet is what is missing next.
    let connection = state.db.connect().expect("connection");
    let user_id: String = {
        let mut rows = connection
            .query(
                "SELECT id FROM users WHERE email = ?1",
                ["gated@example.com"],
            )
            .await
            .expect("user");
        rows.next()
            .await
            .expect("row")
            .expect("user")
            .get(0)
            .expect("id")
    };
    connection
        .execute(
            "INSERT INTO shops (id, user_id, name, description, currency, created_at) \
             VALUES ('shop-1', ?1, 'Corner Shop', '', 'sol', 0)",
            [user_id],
        )
        .await
        .expect("shop");
    let unlinked = shop_transactions_csv(
        StateExtractor(state.clone()),
        bearer(&token),
        Path("shop-1".to_string()),
        query(),
    )
    .await;
    assert!(matches!(unlinked, Err(ApiError::BadRequest(_))));

    let _ = std::fs::remove_file(path);
}
