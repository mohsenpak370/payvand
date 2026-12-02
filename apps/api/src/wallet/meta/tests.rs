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
        items: Vec::new(),
        status: PaymentStatus::Pending,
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
            items: Vec::new(),
            status: PaymentStatus::Settled,
            created_at_unix: 1,
            settled_at_unix: 1,
            fee: None,
            seller_proceeds: None,
        })
        .collect();

    fill_invoice_meta(&state.db, &mut items).await;

    assert!(items[0].from_shop, "an invoice made in the shop");
    assert!(items[1].from_shop, "a shop's reusable code");
    assert!(!items[2].from_shop, "a payment made in no shop at all");

    let _ = std::fs::remove_file(path);
}
