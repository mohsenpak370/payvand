use super::*;

use std::sync::Arc;

async fn test_db() -> (Arc<libsql::Database>, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "payvand-reusable-test-{}.db",
        crate::auth::random_id()
    ));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    crate::config::seed_test_config();
    (Arc::new(db), path)
}

fn test_state(db: &Arc<libsql::Database>) -> crate::AppState {
    crate::AppState { db: db.clone() }
}

fn seller_account(wallet: &str) -> crate::auth::User {
    crate::auth::User {
        id: "user-1".to_string(),
        email: "seller@example.com".to_string(),
        username: None,
        wallet: Some(wallet.to_string()),
        created_at: 0,
    }
}

fn offer(seller: &str) -> CreateReusableRequest {
    CreateReusableRequest {
        seller: seller.to_string(),
        currency: "usdc".to_string(),
        amount: 5_000_000,
        memo: "Album".to_string(),
        name: Some("Digital album".to_string()),
        description: Some("Five tracks".to_string()),
        shop_id: None,
        cluster: "devnet".to_string(),
        endpoint: None,
    }
}

/// The row is the thing that repeats: one stored offer, one invoice per
/// visit, and only the ones that are paid reach the seller's history.
#[tokio::test]
async fn an_offer_is_stored_and_mints_a_fresh_invoice_per_visit() {
    let (db, path) = test_db().await;
    let state = test_state(&db);
    let seller = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    let link = create_link(&state, &seller_account(seller), offer(seller))
        .await
        .expect("stored offer");
    assert_eq!(link.path, format!("{LINK_PATH_PREFIX}{}", link.id));
    assert_eq!(link.amount, 5_000_000);

    let (first, _) = mint_invoice(&db, &link.id).await.expect("first invoice");
    let (second, _) = mint_invoice(&db, &link.id).await.expect("second invoice");

    assert_ne!(first.id, second.id);
    assert_eq!(first.options[0].amount, 5_000_000);
    assert_eq!(second.options[0].amount, 5_000_000);
    assert_eq!(first.seller, seller);
    assert_eq!(first.seller_user.as_deref(), Some("user-1"));

    // Every mint names the code it came from, which is what the history
    // filter reads.
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT reusable_id FROM invoice_meta WHERE id = ?1",
            libsql::params![first.options[0].payment_pda.clone()],
        )
        .await
        .expect("read");
    let row = rows.next().await.expect("row").expect("invoice");
    assert_eq!(row.get::<String>(0).expect("tag"), link.id);
    // An open cursor holds the file's read lock, and the writes below come
    // from other connections.
    drop(row);
    drop(rows);

    // Two visits, nothing sold: a lookup is not the seller's history.
    let recorded = crate::payments::recorded_invoices(&db, seller, "devnet", 10).await;
    assert!(
        recorded.is_empty(),
        "an unpaid visit must not be listed as a payment"
    );
    // It is watched instead, so the payment below is found without anyone
    // polling that invoice.
    let awaiting = crate::payments::reusable_invoices_awaiting(&db, seller, "devnet", 10).await;
    assert_eq!(awaiting.len(), 2, "both lookups are still watched");

    // Marking one settled puts exactly that one in the seller's history.
    connection
        .execute(
            "INSERT INTO settled_payments \
                (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                 created_at, settled_at) \
             VALUES (?1, 'https://api.devnet.solana.com', ?2, 'ref', '', 5000000, \
                     'Album', ?3, 0, 0)",
            libsql::params![
                first.options[0].payment_pda.clone(),
                seller.to_string(),
                "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin"
            ],
        )
        .await
        .expect("settlement");

    let recorded = crate::payments::recorded_invoices(&db, seller, "devnet", 10).await;
    assert_eq!(recorded.len(), 1, "the paid visit is the seller's sale");
    assert_eq!(recorded[0].id, first.options[0].payment_pda);
    assert_eq!(
        crate::payments::reusable_invoices_awaiting(&db, seller, "devnet", 10)
            .await
            .len(),
        1,
        "only the unpaid one is still watched"
    );

    // A visit a feed saw settled but could not read the settlement of is
    // marked paid instead: history from then on, and no longer watched, so
    // newer visits cannot push it out of the seller's page.
    let second_id = second.options[0].payment_pda.clone();
    crate::payments::mark_reusable_paid(&db, std::slice::from_ref(&second_id)).await;
    let recorded = crate::payments::recorded_invoices(&db, seller, "devnet", 10).await;
    assert_eq!(
        recorded.len(),
        2,
        "a marked visit is a sale without its row"
    );
    assert!(recorded.iter().any(|record| record.id == second_id));
    assert!(
        crate::payments::reusable_invoices_awaiting(&db, seller, "devnet", 10)
            .await
            .is_empty(),
        "nothing paid is still watched"
    );

    std::fs::remove_file(path).ok();
}

/// A permanent code is printed once and stands on a counter, so having it again
/// means listing the stored one — not making a second code that charges the same
/// price at a different address.
#[tokio::test]
async fn lists_the_accounts_own_codes_and_one_shop_at_a_time() {
    let (db, path) = test_db().await;
    let state = test_state(&db);
    let seller = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    let account = seller_account(seller);

    // A shop belongs to an account, so the account the codes name has to exist
    // before the shop that lists one.
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES ('user-1', 'seller@example.com', 'x', ?1, 0)",
            libsql::params![seller],
        )
        .await
        .expect("user");
    connection
        .execute(
            "INSERT INTO shops (id, user_id, name, description, created_at) \
             VALUES ('shop-1', 'user-1', 'Corner Shop', '', 1)",
            (),
        )
        .await
        .expect("shop");
    drop(connection);
    crate::subscription::activate_for_tests(&db, "user-1").await;

    let counter = create_link(
        &state,
        &account,
        CreateReusableRequest {
            shop_id: Some("shop-1".to_string()),
            ..offer(seller)
        },
    )
    .await
    .expect("shop code");
    let elsewhere = create_link(&state, &account, offer(seller))
        .await
        .expect("plain code");

    let in_shop = list_links(&db, &account, Some("shop-1".to_string()))
        .await
        .expect("list the shop");
    assert_eq!(in_shop.len(), 1, "only the code stored in this shop");
    assert_eq!(in_shop[0].id, counter.id);
    assert_eq!(in_shop[0].path, format!("{LINK_PATH_PREFIX}{}", counter.id));
    assert_eq!(in_shop[0].amount, 5_000_000);

    let all = list_links(&db, &account, None)
        .await
        .expect("list everything");
    assert_eq!(all.len(), 2, "every code of the account");
    assert!(all.iter().any(|link| link.id == elsewhere.id));

    // A shop id from another account is refused rather than listed.
    let stranger = crate::auth::User {
        id: "user-2".to_string(),
        ..seller_account(seller)
    };
    assert!(matches!(
        list_links(&db, &stranger, Some("shop-1".to_string())).await,
        Err(ApiError::BadRequest(_))
    ));

    std::fs::remove_file(path).ok();
}

/// Deleting a code is limited to its owner, and the link stops minting once it
/// is gone.
#[tokio::test]
async fn delete_removes_only_the_accounts_own_code() {
    let (db, path) = test_db().await;
    let state = test_state(&db);
    let seller = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    let account = seller_account(seller);
    let link = create_link(&state, &account, offer(seller))
        .await
        .expect("stored offer");

    let stranger = crate::auth::User {
        id: "user-2".to_string(),
        ..seller_account(seller)
    };
    assert!(matches!(
        delete_link(&db, &stranger, &link.id).await,
        Err(ApiError::NotFound(_))
    ));
    assert!(
        mint_invoice(&db, &link.id).await.is_ok(),
        "a stranger's delete leaves the code alone"
    );

    delete_link(&db, &account, &link.id)
        .await
        .expect("owner delete");
    assert!(list_links(&db, &account, None)
        .await
        .expect("list")
        .is_empty());
    assert!(
        mint_invoice(&db, &link.id).await.is_err(),
        "a deleted code cannot mint"
    );

    std::fs::remove_file(path).ok();
}

#[tokio::test]
async fn an_offer_pays_the_accounts_own_wallet_only() {
    let (db, path) = test_db().await;
    let state = test_state(&db);
    let stranger = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    let error = create_link(&state, &seller_account("someone-else"), offer(stranger)).await;
    assert!(matches!(error, Err(ApiError::Forbidden(_))));

    // And a code nobody made is not invoiced.
    assert!(mint_invoice(&db, "missing").await.is_err());

    std::fs::remove_file(path).ok();
}

/// Creating a reusable code awards `reusable_created` (+10) once per account.
#[tokio::test]
async fn creating_a_reusable_code_earns_progress_once() {
    let (db, path) = test_db().await;
    let state = test_state(&db);
    let seller = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES ('user-1', 'seller@example.com', 'x', ?1, 0)",
            libsql::params![seller],
        )
        .await
        .expect("user");
    drop(connection);

    let account = seller_account(seller);
    create_link(&state, &account, offer(seller))
        .await
        .expect("first code");
    create_link(&state, &account, offer(seller))
        .await
        .expect("second code");

    let progress = crate::progress::read(&db, "user-1")
        .await
        .expect("progress");
    assert_eq!(progress.xp, 10);
    assert!(progress
        .badges
        .iter()
        .any(|badge| badge.key == "code_maker" && badge.earned));
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM progress_events \
             WHERE user_id = 'user-1' AND kind = 'reusable_created'",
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
    assert_eq!(count, 1, "a second code adds no second event");

    std::fs::remove_file(path).ok();
}

/// A progress write that fails is logged and swallowed: the code is still
/// stored.
#[tokio::test]
async fn a_progress_failure_does_not_fail_a_reusable_code() {
    let (db, path) = test_db().await;
    let state = test_state(&db);
    let seller = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES ('user-1', 'seller@example.com', 'x', ?1, 0)",
            libsql::params![seller],
        )
        .await
        .expect("user");
    connection
        .execute(
            "CREATE TRIGGER refuse_progress BEFORE INSERT ON progress_events \
             BEGIN SELECT RAISE(ABORT, 'blocked'); END",
            (),
        )
        .await
        .expect("trigger");
    drop(connection);

    let link = create_link(&state, &seller_account(seller), offer(seller)).await;
    assert!(
        link.is_ok(),
        "a failed progress write must not fail the reusable code"
    );
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM reusable_links WHERE id = ?1",
            libsql::params![link.expect("code").id],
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

    std::fs::remove_file(path).ok();
}

/// A shop's new reusable links follow the subscription's grace window, while
/// links already shared keep minting invoices for buyers.
#[tokio::test]
async fn expired_shop_subscription_blocks_new_shop_codes_but_existing_ones_still_mint() {
    let (db, path) = test_db().await;
    let state = test_state(&db);
    let seller = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    let account = seller_account(seller);
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES ('user-1', 'seller@example.com', 'x', ?1, 0)",
            libsql::params![seller],
        )
        .await
        .expect("user");
    connection
        .execute(
            "INSERT INTO shops (id, user_id, name, description, created_at) \
             VALUES ('shop-1', 'user-1', 'Corner Shop', '', 1)",
            (),
        )
        .await
        .expect("shop");
    drop(connection);
    crate::subscription::activate_for_tests(&db, "user-1").await;

    let shop_offer = || CreateReusableRequest {
        shop_id: Some("shop-1".to_string()),
        ..offer(seller)
    };

    let counter = create_link(&state, &account, shop_offer())
        .await
        .expect("shop code");

    // Inside the grace window a new shop code is still allowed.
    crate::subscription::set_expiry_for_tests(&db, "user-1", crate::auth::unix_now() - 1).await;
    let grace = create_link(&state, &account, shop_offer())
        .await
        .expect("grace allows a new shop code");

    // Once grace closes, new shop codes are refused.
    crate::subscription::set_expiry_for_tests(
        &db,
        "user-1",
        crate::auth::unix_now() - crate::subscription::GRACE_SECS - 1,
    )
    .await;
    let refused = create_link(&state, &account, shop_offer()).await;
    assert!(matches!(refused, Err(ApiError::Forbidden(_))));

    // Existing shared links still mint fresh invoices for buyers.
    assert!(mint_invoice(&db, &counter.id).await.is_ok());
    assert!(mint_invoice(&db, &grace.id).await.is_ok());

    // A shop hidden by an admin takes no new buyer payments through its codes.
    {
        let connection = db.connect().expect("connect");
        connection
            .execute("UPDATE shops SET hidden = 1 WHERE id = 'shop-1'", ())
            .await
            .expect("hide shop");
    }
    let hidden = mint_invoice(&db, &counter.id).await;
    assert!(
        matches!(hidden, Err(ApiError::NotFound(_))),
        "a hidden shop's reusable code cannot mint an invoice"
    );

    std::fs::remove_file(path).ok();
}

/// A reusable price below the fee floor is refused when the code is made, and
/// a code stored before the floor check existed cannot mint an invoice either.
#[tokio::test]
async fn a_reusable_price_below_the_fee_floor_is_refused() {
    let (db, path) = test_db().await;
    let state = test_state(&db);
    let seller = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    let account = seller_account(seller);

    let mut below = offer(seller);
    below.amount = 63_484;
    let refused = create_link(&state, &account, below).await;
    assert!(
        matches!(refused, Err(ApiError::PriceTooSmall { ref currency, .. }) if currency == "usdc"),
        "{refused:?}"
    );

    let mut at_floor = offer(seller);
    at_floor.amount = 63_485;
    let link = create_link(&state, &account, at_floor)
        .await
        .expect("the minimum USDC price is accepted");
    assert!(mint_invoice(&db, &link.id).await.is_ok());

    {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO reusable_links \
                    (id, seller, seller_user, shop_id, cluster, endpoint, currency, amount, \
                     memo, name, description, created_at) \
                 VALUES ('tiny-old', ?1, 'user-1', NULL, 'devnet', '', 'usdc', 10, '', 'Tiny', '', 0)",
                [seller],
            )
            .await
            .expect("old tiny link");
    }
    let refused = mint_invoice(&db, "tiny-old").await;
    assert!(
        matches!(refused, Err(ApiError::PriceTooSmall { ref currency, .. }) if currency == "usdc"),
        "{refused:?}"
    );

    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM invoice_meta WHERE reusable_id = 'tiny-old'",
            (),
        )
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count row")
        .get(0)
        .expect("count");
    assert_eq!(count, 0, "a refused mint records no invoice");

    std::fs::remove_file(path).ok();
}
