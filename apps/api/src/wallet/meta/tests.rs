use super::super::fixtures::test_state;
use super::*;
use crate::payments::PaymentStatus;

/// The history reads a payment by the address that was paid, so the name,
/// the description and the receipt lines written when the code was made
/// have to come back for a token payment too — the modal is the only place
/// a seller sees what an invoice was for.
#[tokio::test]
async fn history_rows_carry_the_name_and_receipt_lines() {
    let (state, path) = test_state().await;
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO invoice_meta (id, seller, name, description, items, created_at) \
             VALUES ('paid-in-usdc', 'seller', 'Two flat whites', 'Oat milk', \
             '[{\"name\":\"Flat white\",\"quantity\":2,\"amount_lamports\":5000000}]', 1)",
            (),
        )
        .await
        .expect("row");
    drop(connection);

    let mut items = vec![MyTransaction {
        id: "paid-in-usdc".into(),
        direction: "sent".into(),
        counterparty: "seller".into(),
        currency: "usdc".into(),
        amount: 1_500_000,
        decimals: 6,
        amount_lamports: 0,
        memo: String::new(),
        name: String::new(),
        description: String::new(),
        from_shop: false,
        shop_id: None,
        rating: None,
        items: Vec::new(),
        status: PaymentStatus::Pending,
        refunded_amount: 0,
        refunded_at_unix: None,
        created_at_unix: 1,
        settled_at_unix: 0,
        fee: None,
        seller_proceeds: None,
    }];

    fill_invoice_meta(&state.db, &mut items).await;

    assert_eq!(items[0].name, "Two flat whites");
    assert_eq!(items[0].description, "Oat milk");
    assert_eq!(items[0].items.len(), 1, "the receipt line came back");
    assert_eq!(items[0].items[0].name, "Flat white");
    assert_eq!(items[0].items[0].quantity, 2);
    assert_eq!(items[0].items[0].amount_lamports, 5_000_000);
    // A hand-priced code belongs to no shop.
    assert!(!items[0].from_shop);

    let _ = std::fs::remove_file(path);
}

/// The profile can hide what came from a shop, which it can only do if the row
/// says so. A shop's own invoice carries the shop; one its reusable code opened
/// carries the code, and the code's row is where its shop is written.
#[tokio::test]
async fn history_rows_say_which_payments_came_from_a_shop() {
    let (state, path) = test_state().await;
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO invoice_meta \
                 (id, seller, name, description, shop_id, reusable_id, created_at) \
             VALUES ('from-the-shop', 'seller', '', '', 'shop-1', '', 1)",
            (),
        )
        .await
        .expect("shop row");
    connection
        .execute(
            "INSERT INTO invoice_meta (id, seller, name, description, reusable_id, created_at) \
             VALUES ('from-the-code', 'seller', '', '', 'code-1', 1)",
            (),
        )
        .await
        .expect("code row");
    connection
        .execute(
            "INSERT INTO invoice_meta (id, seller, name, description, reusable_id, created_at) \
             VALUES ('from-a-person', 'seller', '', '', '', 1)",
            (),
        )
        .await
        .expect("personal row");
    connection
        .execute(
            "INSERT INTO reusable_links (id, seller, seller_user, shop_id, cluster, \
                 endpoint, currency, amount, created_at) \
             VALUES ('code-1', 'seller', 'user-1', 'shop-1', 'devnet', 'http://localhost', 'sol', 1, 1)",
            (),
        )
        .await
        .expect("code link");
    drop(connection);

    let mut items: Vec<MyTransaction> = ["from-the-shop", "from-the-code", "from-a-person"]
        .into_iter()
        .map(|id| MyTransaction {
            id: id.to_string(),
            direction: "received".into(),
            counterparty: "buyer".into(),
            currency: "sol".into(),
            amount: 1,
            decimals: 9,
            amount_lamports: 1,
            memo: String::new(),
            name: String::new(),
            description: String::new(),
            from_shop: false,
            shop_id: None,
            rating: None,
            items: Vec::new(),
            status: PaymentStatus::Settled,
            refunded_amount: 0,
            refunded_at_unix: None,
            created_at_unix: 1,
            settled_at_unix: 1,
            fee: None,
            seller_proceeds: None,
        })
        .collect();

    fill_invoice_meta(&state.db, &mut items).await;

    assert!(items[0].from_shop, "an invoice made in the shop");
    assert_eq!(items[0].shop_id.as_deref(), Some("shop-1"));
    assert!(items[1].from_shop, "a shop's reusable code");
    assert_eq!(items[1].shop_id.as_deref(), Some("shop-1"));
    assert!(!items[2].from_shop, "a payment made in no shop at all");
    assert_eq!(items[2].shop_id, None);

    let _ = std::fs::remove_file(path);
}

/// The buyer sees the stars they gave on their own payment; the seller, who
/// sees the same invoice on the other side of the feed, does not. A payment
/// nobody rated shows no rating.
#[tokio::test]
async fn history_rows_carry_the_buyers_own_rating() {
    let (state, path) = test_state().await;
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO shop_ratings (invoice, shop_id, rating, created_at, updated_at) \
             VALUES ('rated-payment', 'shop-1', 4, 10, 20)",
            (),
        )
        .await
        .expect("rating row");
    drop(connection);

    let row = |id: &str, direction: &str| MyTransaction {
        id: id.to_string(),
        direction: direction.into(),
        counterparty: "seller".into(),
        currency: "sol".into(),
        amount: 1_000,
        decimals: 9,
        amount_lamports: 1_000,
        memo: String::new(),
        name: String::new(),
        description: String::new(),
        from_shop: true,
        shop_id: Some("shop-1".into()),
        rating: None,
        items: Vec::new(),
        status: PaymentStatus::Settled,
        refunded_amount: 0,
        refunded_at_unix: None,
        created_at_unix: 1,
        settled_at_unix: 1,
        fee: None,
        seller_proceeds: None,
    };
    let mut items = vec![
        row("rated-payment", "sent"),
        row("rated-payment", "received"),
        row("unrated-payment", "sent"),
    ];

    fill_invoice_meta(&state.db, &mut items).await;

    assert_eq!(
        items[0].rating,
        Some(4),
        "the buyer's own rating comes back"
    );
    assert_eq!(
        items[1].rating, None,
        "the seller does not see the buyer's stars"
    );
    assert_eq!(items[2].rating, None, "an unrated payment has no stars");

    let _ = std::fs::remove_file(path);
}

/// A refund shows on the row as its amount and time; a full refund turns the
/// status to `refunded` while a partial one leaves the payment settled.
#[tokio::test]
async fn history_rows_carry_refunds_and_the_refunded_status() {
    let (state, path) = test_state().await;
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO refunds \
                 (id, invoice, endpoint, seller, buyer, currency, mint, amount, \
                  signature, note, user_id, shop_id, created_at) \
             VALUES ('r-full', 'full', 'ep', 'seller', 'buyer', 'sol', '', 1000, \
                  'sig-full', '', 'user-1', 'shop-1', 10), \
                 ('r-part', 'partial', 'ep', 'seller', 'buyer', 'sol', '', 400, \
                  'sig-part', '', 'user-1', 'shop-1', 20)",
            (),
        )
        .await
        .expect("refund rows");
    drop(connection);

    let mut items: Vec<MyTransaction> = ["full", "partial"]
        .into_iter()
        .map(|id| MyTransaction {
            id: id.to_string(),
            direction: "received".into(),
            counterparty: "buyer".into(),
            currency: "sol".into(),
            amount: 1_000,
            decimals: 9,
            amount_lamports: 1_000,
            memo: String::new(),
            name: String::new(),
            description: String::new(),
            from_shop: false,
            shop_id: None,
            rating: None,
            items: Vec::new(),
            status: PaymentStatus::Settled,
            refunded_amount: 0,
            refunded_at_unix: None,
            created_at_unix: 1,
            settled_at_unix: 1,
            fee: None,
            seller_proceeds: None,
        })
        .collect();

    fill_invoice_meta(&state.db, &mut items).await;

    assert_eq!(items[0].status, PaymentStatus::Refunded);
    assert_eq!(items[0].refunded_amount, 1_000);
    assert_eq!(items[0].refunded_at_unix, Some(10));
    assert_eq!(items[1].status, PaymentStatus::Settled);
    assert_eq!(items[1].refunded_amount, 400);
    assert_eq!(items[1].refunded_at_unix, Some(20));

    let _ = std::fs::remove_file(path);
}

/// A discount taken at checkout settles at another address than the invoice's
/// own, so its details come from the invoice with the same reference — but only
/// from one the seller's own account made.
#[tokio::test]
async fn a_discounted_payment_takes_its_name_from_the_original_invoice() {
    let (state, path) = test_state().await;
    let connection = state.db.connect().expect("connect");
    connection
        .execute_batch(
            "INSERT INTO users (id, email, password_hash, created_at, wallet) \
             VALUES ('owner', 'owner@example.com', '', 1, 'seller'), \
                    ('stranger', 'stranger@example.com', '', 1, 'other');
             INSERT INTO invoice_meta \
                 (id, seller, reference, seller_user, name, description, created_at) \
             VALUES ('full-price', 'seller', 'ref-1', 'owner', 'Album', 'Five tracks', 1), \
                    ('forged', 'seller', 'ref-2', 'stranger', 'Forged', 'Forged', 1);
             INSERT INTO settled_payments \
                 (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                  created_at, settled_at) \
             VALUES ('discounted', 'ep', 'seller', 'ref-1', '', 900, '', 'buyer', 1, 2), \
                    ('spoofed', 'ep', 'seller', 'ref-2', '', 900, '', 'buyer', 1, 2);",
        )
        .await
        .expect("rows");
    drop(connection);

    let mut items: Vec<MyTransaction> = ["discounted", "spoofed"]
        .into_iter()
        .map(|id| MyTransaction {
            id: id.to_string(),
            direction: "received".into(),
            counterparty: "buyer".into(),
            currency: "sol".into(),
            amount: 900,
            decimals: 9,
            amount_lamports: 900,
            memo: String::new(),
            name: String::new(),
            description: String::new(),
            from_shop: false,
            shop_id: None,
            rating: None,
            items: Vec::new(),
            status: PaymentStatus::Settled,
            refunded_amount: 0,
            refunded_at_unix: None,
            created_at_unix: 1,
            settled_at_unix: 2,
            fee: None,
            seller_proceeds: None,
        })
        .collect();

    fill_invoice_meta(&state.db, &mut items).await;

    assert_eq!(items[0].name, "Album");
    assert_eq!(items[0].description, "Five tracks");
    assert_eq!(
        items[1].name, "",
        "another account cannot name this payment"
    );
    assert_eq!(items[1].description, "");

    let _ = std::fs::remove_file(path);
}
