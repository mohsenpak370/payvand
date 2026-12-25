use super::*;
use crate::payments::onchain::accounts::settled_event_in_log;
use crate::payments::test_support::{settled_log_line, temp_db};
use crate::payments::PaymentStatus;

/// A settled invoice this wallet paid is listed from the stored settlement:
/// the payer is only knowable from the settle transaction, and it is already
/// in the row history wrote.
#[tokio::test]
async fn settlements_this_wallet_paid_are_listed_from_the_db() {
    let (db, path) = temp_db().await;
    let buyer = Pubkey::from([0x61u8; 32]);
    let receipt = OnchainReceipt {
        invoice: Pubkey::from([0x62u8; 32]),
        seller: Pubkey::from([0x63u8; 32]),
        reference: Pubkey::from([0x64u8; 32]),
        mint: Pubkey::default(),
        amount: 2_000_000,
        memo: "coffee".into(),
        payer: buyer,
        created_at: 10,
        settled_at: 20,
        fee: None,
        seller_proceeds: None,
        to_treasury: None,
        sponsor: None,
        signatures: None,
    };
    let endpoint = "https://feed-test.invalid";
    store_settlement(&db, endpoint, &receipt).await;

    let paid = settlements_paid_by(&db, endpoint, "devnet", &buyer.to_string(), 10).await;
    assert_eq!(paid.len(), 1);
    assert_eq!(paid[0].id, receipt.invoice.to_string());
    assert_eq!(paid[0].status, PaymentStatus::Settled);
    assert_eq!(paid[0].amount_lamports, 2_000_000);
    assert_eq!(
        paid[0].settled_by.as_deref(),
        Some(buyer.to_string().as_str())
    );

    let stranger = Pubkey::from([0x65u8; 32]);
    assert!(
        settlements_paid_by(&db, endpoint, "devnet", &stranger.to_string(), 10)
            .await
            .is_empty(),
        "another wallet's payments are not in this feed"
    );
    assert!(
        settlements_paid_by(
            &db,
            "https://other.invalid",
            "devnet",
            &buyer.to_string(),
            10
        )
        .await
        .is_empty(),
        "a settlement belongs to the cluster it settled on"
    );

    let _ = std::fs::remove_file(path);
}

/// The scan writes every settlement it resolved in one statement and reads
/// them back in one, which is what keeps a cold history off a round trip per
/// marker.
#[tokio::test]
async fn settlements_are_stored_and_read_in_one_batch() {
    let (db, path) = temp_db().await;
    let endpoint = "https://settled-batch.invalid";
    let first = settled_event_in_log(&settled_log_line(
        Pubkey::from([0xA1u8; 32]),
        Pubkey::default(),
        42,
        "tip",
    ))
    .expect("decodes");
    let second = settled_event_in_log(&settled_log_line(
        Pubkey::from([0xA2u8; 32]),
        Pubkey::default(),
        77,
        "flat white",
    ))
    .expect("decodes");

    store_settlements(&db, endpoint, &[first.clone(), second.clone()]).await;

    let markers = [
        ReceiptMarker {
            invoice: first.invoice,
            settled_at: 1,
        },
        ReceiptMarker {
            invoice: second.invoice,
            settled_at: 2,
        },
    ];
    let stored = stored_settlements(&db, endpoint, &markers).await;
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[&first.invoice].amount, 42);
    assert_eq!(stored[&second.invoice].memo, "flat white");

    // A cluster the rows were not written for has nothing to answer with.
    assert!(stored_settlements(&db, "https://other.invalid", &markers)
        .await
        .is_empty());
    let _ = std::fs::remove_file(path);
}

/// Storing the same invoice twice updates the row instead of failing: a
/// settlement is read once, but an operator re-reading one must not run into
/// a primary-key error.
#[tokio::test]
async fn storing_a_settlement_twice_updates_it() {
    let (db, path) = temp_db().await;
    let endpoint = "https://settled-db-upsert.invalid";
    let invoice = Pubkey::from([0xC2u8; 32]);
    let line = settled_log_line(invoice, Pubkey::default(), 42, "tip");
    let settled = settled_event_in_log(&line).expect("decodes");
    store_settlement(&db, endpoint, &settled).await;
    store_settlement(
        &db,
        endpoint,
        &OnchainReceipt {
            memo: "flat white".into(),
            ..settled.clone()
        },
    )
    .await;

    let stored = stored_settlement(&db, endpoint, &invoice)
        .await
        .expect("stored");
    assert_eq!(stored.memo, "flat white");
    assert_eq!(stored.amount, 42);

    // Another cluster is another settlement, not the same row.
    assert!(stored_settlement(&db, "https://other.invalid", &invoice)
        .await
        .is_none());
    let _ = std::fs::remove_file(path);
}

/// A payment signed by a session key is the wallet's once the key is known:
/// the settle row is keyed by the payer, so the read asks for every key that
/// stands for the buyer.
#[tokio::test]
async fn settlements_a_session_key_paid_are_listed_for_its_wallet() {
    let (db, path) = temp_db().await;
    let endpoint = "https://allowance-b.invalid";
    let wallet = Pubkey::from([0x62u8; 32]);
    let session_key = Pubkey::from([0x63u8; 32]);
    let receipt = |invoice: [u8; 32], payer: Pubkey, settled_at: i64, memo: &str| OnchainReceipt {
        invoice: Pubkey::from(invoice),
        seller: Pubkey::from([0x69u8; 32]),
        reference: Pubkey::from([0x6Au8; 32]),
        mint: Pubkey::default(),
        amount: 4_500_000,
        memo: memo.to_string(),
        payer,
        created_at: settled_at - 60,
        settled_at,
        fee: None,
        seller_proceeds: None,
        to_treasury: None,
        sponsor: None,
        signatures: None,
    };
    let direct = receipt([0x64u8; 32], wallet, 100, "direct");
    let silent = receipt([0x65u8; 32], session_key, 200, "silent");
    store_settlements(&db, endpoint, &[direct, silent]).await;

    let direct_only = settlements_paid_by(&db, endpoint, "devnet", &wallet.to_string(), 10).await;
    assert_eq!(direct_only.len(), 1, "the wallet's own payment");
    assert_eq!(direct_only[0].memo, "direct");

    let both = settlements_paid_by_any(
        &db,
        endpoint,
        "devnet",
        &[wallet.to_string(), session_key.to_string()],
        10,
    )
    .await;
    assert_eq!(both.len(), 2, "the allowance payment is the buyer's too");
    assert!(
        both.iter().any(|record| record.memo == "silent"),
        "the silent payment is in the page"
    );
    let _ = std::fs::remove_file(path);
}

/// The fee is the one figure a re-quote cannot recover: a relayer-paid settle
/// and a self-paid one charge the seller a signature's network fee apart. It is
/// stored exactly as `PaymentSettled` logged it, a row without one stays
/// unknown rather than becoming zero, and a later write that does not know it
/// leaves a known fee in place. The seller's proceeds are kept the same way:
/// they carry the receipt rent as well as the fee, so the app cannot derive
/// them either.
#[tokio::test]
async fn the_logged_fee_is_kept_and_never_forgotten() {
    let (db, path) = temp_db().await;
    let buyer = Pubkey::from([0x71u8; 32]);
    let endpoint = "https://fee-test.invalid";
    let receipt = |invoice: u8, fee: Option<u64>| OnchainReceipt {
        invoice: Pubkey::from([invoice; 32]),
        seller: Pubkey::from([0x72u8; 32]),
        reference: Pubkey::from([0x73u8; 32]),
        mint: Pubkey::default(),
        amount: 50_000_000,
        memo: String::new(),
        payer: buyer,
        created_at: 10,
        settled_at: 20,
        fee,
        seller_proceeds: fee.map(|fee| 50_000_000 - fee),
        to_treasury: None,
        sponsor: None,
        signatures: None,
    };
    store_settlements(
        &db,
        endpoint,
        &[receipt(0x74, Some(10_000)), receipt(0x75, None)],
    )
    .await;
    let fee_of = |records: &[PaymentRecord], invoice: u8| {
        records
            .iter()
            .find(|record| record.id == Pubkey::from([invoice; 32]).to_string())
            .expect("listed")
            .fee
    };
    let proceeds_of = |records: &[PaymentRecord], invoice: u8| {
        records
            .iter()
            .find(|record| record.id == Pubkey::from([invoice; 32]).to_string())
            .expect("listed")
            .seller_proceeds
    };
    let paid = settlements_paid_by(&db, endpoint, "devnet", &buyer.to_string(), 10).await;
    assert_eq!(fee_of(&paid, 0x74), Some(10_000));
    assert_eq!(fee_of(&paid, 0x75), None, "unknown is not zero");
    assert_eq!(proceeds_of(&paid, 0x74), Some(49_990_000));
    assert_eq!(proceeds_of(&paid, 0x75), None, "unknown is not zero");

    store_settlement(&db, endpoint, &receipt(0x74, None)).await;
    let paid = settlements_paid_by(&db, endpoint, "devnet", &buyer.to_string(), 10).await;
    assert_eq!(
        fee_of(&paid, 0x74),
        Some(10_000),
        "a known fee is not overwritten"
    );
    assert_eq!(
        proceeds_of(&paid, 0x74),
        Some(49_990_000),
        "known proceeds are not overwritten either"
    );

    let _ = std::fs::remove_file(path);
}

fn progress_receipt(
    invoice: [u8; 32],
    seller: Pubkey,
    payer: Pubkey,
    settled_at: i64,
) -> OnchainReceipt {
    OnchainReceipt {
        invoice: Pubkey::from(invoice),
        seller,
        reference: Pubkey::default(),
        mint: Pubkey::default(),
        amount: 1_000_000,
        memo: String::new(),
        payer,
        created_at: settled_at - 60,
        settled_at,
        fee: None,
        seller_proceeds: None,
        to_treasury: None,
        sponsor: None,
        signatures: None,
    }
}

async fn seed_progress_account(db: &libsql::Database, id: &str, email: &str, wallet: &str) {
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES (?1, ?2, 'x', ?3, 0)",
            libsql::params![id.to_string(), email.to_string(), wallet.to_string()],
        )
        .await
        .expect("user");
}

async fn seed_progress_shop(db: &libsql::Database, shop_id: &str, owner: &str) {
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO shops (id, user_id, name, created_at) VALUES (?1, ?2, 'Corner Shop', 0)",
            libsql::params![shop_id.to_string(), owner.to_string()],
        )
        .await
        .expect("shop");
}

async fn seed_progress_invoice(
    db: &libsql::Database,
    shop_id: &str,
    seller_wallet: &str,
    invoice: &Pubkey,
) {
    let connection = db.connect().expect("connect");
    connection
        .execute(
            "INSERT INTO invoice_meta (id, seller, shop_id, name, description, created_at) \
             VALUES (?1, ?2, ?3, '', '', 0)",
            libsql::params![
                invoice.to_string(),
                seller_wallet.to_string(),
                shop_id.to_string()
            ],
        )
        .await
        .expect("invoice meta");
}

/// One settlement seen on two endpoints earns one buyer award and one seller
/// award: the invoice id is the source key.
#[tokio::test]
async fn a_settlement_awards_buyer_and_seller_once_across_endpoints() {
    let (db, path) = temp_db().await;
    let seller_wallet = Pubkey::from([0x81u8; 32]);
    let buyer_wallet = Pubkey::from([0x82u8; 32]);
    seed_progress_account(
        &db,
        "seller-acc",
        "seller-progress@example.com",
        &seller_wallet.to_string(),
    )
    .await;
    seed_progress_account(
        &db,
        "buyer-acc",
        "buyer-progress@example.com",
        &buyer_wallet.to_string(),
    )
    .await;
    seed_progress_shop(&db, "shop-progress", "seller-acc").await;
    let invoice = Pubkey::from([0x83u8; 32]);
    seed_progress_invoice(&db, "shop-progress", &seller_wallet.to_string(), &invoice).await;
    let receipt = progress_receipt([0x83u8; 32], seller_wallet, buyer_wallet, 100);
    store_settlement(&db, "https://progress-a.invalid", &receipt).await;
    store_settlement(&db, "https://progress-b.invalid", &receipt).await;

    let seller = crate::progress::read(&db, "seller-acc")
        .await
        .expect("seller progress");
    assert_eq!(seller.xp, 15);
    assert!(seller
        .badges
        .iter()
        .any(|badge| badge.key == "first_sale" && badge.earned));
    let buyer = crate::progress::read(&db, "buyer-acc")
        .await
        .expect("buyer progress");
    assert_eq!(buyer.xp, 10);
    assert!(buyer
        .badges
        .iter()
        .any(|badge| badge.key == "first_payment" && badge.earned));
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM progress_events \
             WHERE user_id IN ('seller-acc', 'buyer-acc')",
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
    assert_eq!(count, 2, "two endpoints are one buyer and one seller event");

    let _ = std::fs::remove_file(path);
}

/// An anonymous buyer and a self-payment earn nothing; a normal sale still
/// earns for both sides.
#[tokio::test]
async fn anonymous_buyers_and_self_payments_earn_nothing() {
    let (db, path) = temp_db().await;
    let seller_wallet = Pubkey::from([0x84u8; 32]);
    let buyer_wallet = Pubkey::from([0x85u8; 32]);
    let stranger_wallet = Pubkey::from([0x86u8; 32]);
    seed_progress_account(
        &db,
        "seller-acc",
        "seller-self@example.com",
        &seller_wallet.to_string(),
    )
    .await;
    seed_progress_account(
        &db,
        "buyer-acc",
        "buyer-self@example.com",
        &buyer_wallet.to_string(),
    )
    .await;
    seed_progress_shop(&db, "shop-self", "seller-acc").await;
    let endpoint = "https://progress-self.invalid";
    for invoice in [0x87u8, 0x88, 0x89] {
        let key = Pubkey::from([invoice; 32]);
        seed_progress_invoice(&db, "shop-self", &seller_wallet.to_string(), &key).await;
    }
    store_settlement(
        &db,
        endpoint,
        &progress_receipt([0x87u8; 32], seller_wallet, buyer_wallet, 100),
    )
    .await;
    store_settlement(
        &db,
        endpoint,
        &progress_receipt([0x88u8; 32], seller_wallet, stranger_wallet, 100),
    )
    .await;
    store_settlement(
        &db,
        endpoint,
        &progress_receipt([0x89u8; 32], seller_wallet, seller_wallet, 100),
    )
    .await;

    let seller = crate::progress::read(&db, "seller-acc")
        .await
        .expect("seller progress");
    assert_eq!(
        seller.xp, 30,
        "two non-self sales earn; the self-payment does not"
    );
    let buyer = crate::progress::read(&db, "buyer-acc")
        .await
        .expect("buyer progress");
    assert_eq!(buyer.xp, 10, "only the linked buyer's own payment earns");
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT kind, COUNT(*) FROM progress_events \
             WHERE user_id IN ('seller-acc', 'buyer-acc') GROUP BY kind ORDER BY kind",
            (),
        )
        .await
        .expect("counts");
    let mut counts = Vec::new();
    while let Some(row) = rows.next().await.expect("row") {
        counts.push((
            row.get::<String>(0).expect("kind"),
            row.get::<i64>(1).expect("count"),
        ));
    }
    assert_eq!(
        counts,
        vec![
            ("buyer_payment".to_string(), 1),
            ("seller_sale".to_string(), 2),
        ]
    );

    let _ = std::fs::remove_file(path);
}

/// Daily limits stop extra awards but every settlement is still recorded.
#[tokio::test]
async fn daily_limits_stop_extra_awards_but_settlements_stay_recorded() {
    let (db, path) = temp_db().await;
    const DAY: i64 = 1_767_225_600;
    let seller_wallet = Pubkey::from([0x8Au8; 32]);
    let buyer_wallet = Pubkey::from([0x8Bu8; 32]);
    seed_progress_account(
        &db,
        "seller-acc",
        "seller-daily@example.com",
        &seller_wallet.to_string(),
    )
    .await;
    seed_progress_account(
        &db,
        "buyer-acc",
        "buyer-daily@example.com",
        &buyer_wallet.to_string(),
    )
    .await;
    seed_progress_shop(&db, "shop-daily", "seller-acc").await;
    let endpoint = "https://progress-daily.invalid";
    for index in 1..=6u8 {
        let bytes = [0x90 + index; 32];
        let invoice = Pubkey::from(bytes);
        seed_progress_invoice(&db, "shop-daily", &seller_wallet.to_string(), &invoice).await;
        store_settlement(
            &db,
            endpoint,
            &progress_receipt(bytes, seller_wallet, buyer_wallet, DAY + i64::from(index)),
        )
        .await;
    }

    let buyer = crate::progress::read(&db, "buyer-acc")
        .await
        .expect("buyer progress");
    assert_eq!(buyer.xp, 30, "three buyer payments a UTC day at most");
    let seller = crate::progress::read(&db, "seller-acc")
        .await
        .expect("seller progress");
    assert_eq!(seller.xp, 75, "five seller sales a UTC day at most");
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM settled_payments WHERE endpoint = ?1",
            libsql::params![endpoint.to_string()],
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
    assert_eq!(count, 6, "every settlement still settles");

    let _ = std::fs::remove_file(path);
}

/// A progress write that fails is logged and swallowed: the settlement is
/// still stored.
#[tokio::test]
async fn a_progress_failure_does_not_fail_a_settlement_store() {
    let (db, path) = temp_db().await;
    let seller_wallet = Pubkey::from([0x97u8; 32]);
    let buyer_wallet = Pubkey::from([0x98u8; 32]);
    seed_progress_account(
        &db,
        "seller-fail",
        "seller-fail@example.com",
        &seller_wallet.to_string(),
    )
    .await;
    seed_progress_account(
        &db,
        "buyer-fail",
        "buyer-fail@example.com",
        &buyer_wallet.to_string(),
    )
    .await;
    seed_progress_shop(&db, "shop-fail", "seller-fail").await;
    let invoice = Pubkey::from([0x99u8; 32]);
    seed_progress_invoice(&db, "shop-fail", &seller_wallet.to_string(), &invoice).await;
    {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "CREATE TRIGGER refuse_progress BEFORE INSERT ON progress_events \
                 BEGIN SELECT RAISE(ABORT, 'blocked'); END",
                (),
            )
            .await
            .expect("trigger");
    }

    let endpoint = "https://progress-fail.invalid";
    store_settlement(
        &db,
        endpoint,
        &progress_receipt([0x99u8; 32], seller_wallet, buyer_wallet, 100),
    )
    .await;

    assert!(
        stored_settlement(&db, endpoint, &invoice).await.is_some(),
        "a failed progress write must not stop the settlement row"
    );
    let connection = db.connect().expect("connect");
    let mut rows = connection
        .query("SELECT COUNT(*) FROM progress_events", ())
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value");
    assert_eq!(count, 0);

    let _ = std::fs::remove_file(path);
}
