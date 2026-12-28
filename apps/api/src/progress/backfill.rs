//! Idempotent backfill for old rows, plan 0034 Task 2.3.
//!
//! It reads the rows that already existed before the live triggers, builds the
//! same events the live triggers would have written — same source keys, same
//! original timestamps — and passes them through the idempotent ledger in
//! chronological order. A second run adds nothing and keeps earned dates.

use std::collections::HashSet;

use serde::Serialize;

use crate::auth;
use crate::payments::ApiResult;

use super::rules::{is_self_payment, EventKind};
use super::store::{award, ensure_joined_badges_in, Award, AwardOutcome};
use super::triggers::{self, ACCOUNT_KEY, WALLET_KEY};

/// What one backfill run did, with the new events split by kind.
/// `over_daily_limit` is the part of `added` that gave no points.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BackfillReport {
    pub added: i64,
    pub duplicates: i64,
    pub over_daily_limit: i64,
    pub wallet_linked: i64,
    pub shop_created: i64,
    pub product_added: i64,
    pub reusable_created: i64,
    pub buyer_payment: i64,
    pub seller_sale: i64,
    pub refund_issued: i64,
    pub product_created: i64,
    pub allowance_set: i64,
    pub airdrop_received: i64,
    pub shop_designed: i64,
}

impl BackfillReport {
    fn record(&mut self, kind: EventKind, outcome: AwardOutcome) {
        match outcome {
            AwardOutcome::Awarded(_) | AwardOutcome::OverDailyLimit => {
                if outcome == AwardOutcome::OverDailyLimit {
                    self.over_daily_limit += 1;
                }
                self.added += 1;
                let count = match kind {
                    EventKind::WalletLinked => &mut self.wallet_linked,
                    EventKind::ShopCreated => &mut self.shop_created,
                    EventKind::ProductAdded => &mut self.product_added,
                    EventKind::ReusableCreated => &mut self.reusable_created,
                    EventKind::BuyerPayment => &mut self.buyer_payment,
                    EventKind::SellerSale => &mut self.seller_sale,
                    EventKind::RefundIssued => &mut self.refund_issued,
                    EventKind::ProductCreated => &mut self.product_created,
                    EventKind::AllowanceSet => &mut self.allowance_set,
                    EventKind::AirdropReceived => &mut self.airdrop_received,
                    EventKind::ShopDesigned => &mut self.shop_designed,
                    // Nothing recorded a page visit before its event did.
                    EventKind::LearnGuideRead | EventKind::LegalPageRead => return,
                };
                *count += 1;
            }
            AwardOutcome::Duplicate => self.duplicates += 1,
        }
    }
}

struct Candidate {
    user_id: String,
    kind: EventKind,
    source_key: String,
    created_at: i64,
}

impl Candidate {
    fn push(
        candidates: &mut Vec<Candidate>,
        user_id: String,
        kind: EventKind,
        source_key: String,
        created_at: i64,
    ) {
        if user_id.trim().is_empty() || source_key.trim().is_empty() {
            return;
        }
        candidates.push(Candidate {
            user_id,
            kind,
            source_key,
            created_at,
        });
    }
}

/// Scans existing wallet links, shops, products, reusable codes, starter-token
/// claims, known allowances, settled payments and refunds, and writes every
/// missing event. Existing events are left untouched, including their timestamps
/// and earned badge dates.
pub async fn backfill(db: &libsql::Database) -> ApiResult<BackfillReport> {
    let mut candidates = Vec::new();
    let connection = db.connect().map_err(auth::internal)?;

    // Wallet links. The users row has no link timestamp, so account creation is
    // the original timestamp.
    {
        let mut rows = connection
            .query(
                "SELECT id, created_at FROM users \
                 WHERE TRIM(COALESCE(wallet, '')) != ''",
                (),
            )
            .await
            .map_err(auth::internal)?;
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            let user_id: String = row.get(0).map_err(auth::internal)?;
            let created_at: i64 = row.get(1).map_err(auth::internal)?;
            Candidate::push(
                &mut candidates,
                user_id,
                EventKind::WalletLinked,
                WALLET_KEY.to_string(),
                created_at,
            );
        }
    }

    // Shops: one event per shop, keyed by the shop id.
    {
        let mut rows = connection
            .query("SELECT id, user_id, created_at FROM shops", ())
            .await
            .map_err(auth::internal)?;
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            let shop_id: String = row.get(0).map_err(auth::internal)?;
            let user_id: String = row.get(1).map_err(auth::internal)?;
            let created_at: i64 = row.get(2).map_err(auth::internal)?;
            Candidate::push(
                &mut candidates,
                user_id,
                EventKind::ShopCreated,
                shop_id,
                created_at,
            );
        }
    }

    // First product per shop: the earliest product timestamp, keyed by shop id.
    {
        let mut rows = connection
            .query(
                "SELECT shop_id, user_id, MIN(created_at) FROM products \
                 WHERE TRIM(shop_id) != '' GROUP BY shop_id, user_id",
                (),
            )
            .await
            .map_err(auth::internal)?;
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            let shop_id: String = row.get(0).map_err(auth::internal)?;
            let user_id: String = row.get(1).map_err(auth::internal)?;
            let created_at: i64 = row.get(2).map_err(auth::internal)?;
            Candidate::push(
                &mut candidates,
                user_id,
                EventKind::ProductAdded,
                shop_id,
                created_at,
            );
        }
    }

    // One event per account and source, straight from a row that names both:
    // every product, the starter tokens once they were sent, an allowance this
    // API has seen on chain for the wallet the account has linked, and a shop
    // that no longer has the look every shop starts with. When that look was
    // changed is not recorded, so the shop's own date stands in for it.
    for (kind, query) in [
        (
            EventKind::ProductCreated,
            "SELECT user_id, id, created_at FROM products",
        ),
        (
            EventKind::AirdropReceived,
            "SELECT user_id, 'account', claimed_at FROM faucet_claims \
             WHERE TRIM(signature) != ''",
        ),
        (
            EventKind::AllowanceSet,
            "SELECT u.id, 'account', MIN(k.first_seen) FROM session_keys k \
             JOIN users u ON u.wallet = k.wallet GROUP BY u.id",
        ),
        (
            EventKind::ShopDesigned,
            "SELECT user_id, 'account', MIN(created_at) FROM shops \
             WHERE theme != 'classic' OR accent != '#3f65e8' OR font != 'sans' \
                OR layout != 'list' OR pattern != 'none' OR color_mode != 'auto' \
             GROUP BY user_id",
        ),
    ] {
        let mut rows = connection.query(query, ()).await.map_err(auth::internal)?;
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            Candidate::push(
                &mut candidates,
                row.get(0).map_err(auth::internal)?,
                kind,
                row.get(1).map_err(auth::internal)?,
                row.get(2).map_err(auth::internal)?,
            );
        }
    }

    // A reusable code: one event per account, at the first code's timestamp.
    {
        let mut rows = connection
            .query(
                "SELECT seller_user, MIN(created_at) FROM reusable_links \
                 WHERE TRIM(seller_user) != '' GROUP BY seller_user",
                (),
            )
            .await
            .map_err(auth::internal)?;
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            let user_id: String = row.get(0).map_err(auth::internal)?;
            let created_at: i64 = row.get(1).map_err(auth::internal)?;
            Candidate::push(
                &mut candidates,
                user_id,
                EventKind::ReusableCreated,
                ACCOUNT_KEY.to_string(),
                created_at,
            );
        }
    }

    // Refunds: one badge event per account and invoice, at the earliest refund.
    // Partial and full refunds are both included.
    {
        let mut rows = connection
            .query(
                "SELECT user_id, invoice, MIN(created_at) FROM refunds \
                 WHERE TRIM(user_id) != '' AND TRIM(invoice) != '' \
                 GROUP BY user_id, invoice",
                (),
            )
            .await
            .map_err(auth::internal)?;
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            let user_id: String = row.get(0).map_err(auth::internal)?;
            let invoice: String = row.get(1).map_err(auth::internal)?;
            let created_at: i64 = row.get(2).map_err(auth::internal)?;
            Candidate::push(
                &mut candidates,
                user_id,
                EventKind::RefundIssued,
                invoice.trim().to_string(),
                created_at,
            );
        }
    }

    // Settlements: chronological, one invoice across every endpoint.
    let settlements = {
        let mut rows = connection
            .query(
                "SELECT invoice, seller, payer, settled_at, created_at FROM settled_payments \
                 ORDER BY CASE WHEN settled_at > 0 THEN settled_at ELSE created_at END ASC, \
                          invoice ASC, endpoint ASC",
                (),
            )
            .await
            .map_err(auth::internal)?;
        let mut settlements = Vec::new();
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            let invoice: String = row.get(0).map_err(auth::internal)?;
            let seller: String = row.get(1).map_err(auth::internal)?;
            let payer: String = row.get(2).map_err(auth::internal)?;
            let settled_at: i64 = row.get(3).map_err(auth::internal)?;
            let created_at: i64 = row.get(4).map_err(auth::internal)?;
            settlements.push((invoice, seller, payer, settled_at, created_at));
        }
        settlements
    };
    drop(connection);

    let mut seen_invoices = HashSet::new();
    for (invoice, seller_wallet, buyer_wallet, settled_at, created_at) in settlements {
        let invoice = invoice.trim();
        if invoice.is_empty() || !seen_invoices.insert(invoice.to_string()) {
            continue;
        }
        let (seller_account, buyer_account) =
            triggers::settlement_accounts(db, invoice, &buyer_wallet).await?;
        if is_self_payment(
            buyer_account.as_deref(),
            Some(&buyer_wallet),
            seller_account.as_deref(),
            Some(&seller_wallet),
        ) {
            continue;
        }
        let timestamp = if settled_at > 0 {
            settled_at
        } else {
            created_at
        };
        if let Some(buyer) = buyer_account {
            Candidate::push(
                &mut candidates,
                buyer,
                EventKind::BuyerPayment,
                invoice.to_string(),
                timestamp,
            );
        }
        if let Some(seller) = seller_account {
            Candidate::push(
                &mut candidates,
                seller,
                EventKind::SellerSale,
                invoice.to_string(),
                timestamp,
            );
        }
    }

    // Chronological order applies daily limits and badge dates the same way
    // live recording does.
    candidates.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.kind.as_str().cmp(b.kind.as_str()))
            .then_with(|| a.user_id.cmp(&b.user_id))
            .then_with(|| a.source_key.cmp(&b.source_key))
    });

    let mut report = BackfillReport::default();
    for candidate in candidates {
        let outcome = award(
            db,
            Award {
                user_id: &candidate.user_id,
                kind: candidate.kind,
                source_key: &candidate.source_key,
                created_at: candidate.created_at,
            },
        )
        .await?;
        report.record(candidate.kind, outcome);
    }

    // Badges earned by account age need no event. Give accounts with no
    // progress event their rows too.
    let connection = db.connect().map_err(auth::internal)?;
    let users = {
        let mut rows = connection
            .query("SELECT id, created_at FROM users", ())
            .await
            .map_err(auth::internal)?;
        let mut users = Vec::new();
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            let user_id: String = row.get(0).map_err(auth::internal)?;
            let created_at: i64 = row.get(1).map_err(auth::internal)?;
            users.push((user_id, created_at));
        }
        users
    };
    for (user_id, created_at) in users {
        ensure_joined_badges_in(&connection, &user_id, created_at).await?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::read;

    /// 2026-01-01 00:00:00 UTC.
    const DAY: i64 = 1_767_225_600;

    async fn temp_db() -> (libsql::Database, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "payvand-progress-backfill-test-{}.db",
            auth::random_id()
        ));
        let db = libsql::Builder::new_local(&path)
            .build()
            .await
            .expect("temp db");
        crate::db::migrate(&db).await.expect("migrate");
        (db, path)
    }

    async fn add_user(db: &libsql::Database, id: &str, email: &str, wallet: Option<&str>, at: i64) {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO users (id, email, password_hash, wallet, created_at) \
                 VALUES (?1, ?2, 'x', ?3, ?4)",
                libsql::params![
                    id.to_string(),
                    email.to_string(),
                    wallet.map(str::to_string),
                    at
                ],
            )
            .await
            .expect("user");
    }

    async fn add_shop(db: &libsql::Database, id: &str, user_id: &str, at: i64) {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO shops (id, user_id, name, created_at) VALUES (?1, ?2, 'Shop', ?3)",
                libsql::params![id.to_string(), user_id.to_string(), at],
            )
            .await
            .expect("shop");
    }

    async fn add_product(db: &libsql::Database, id: &str, user_id: &str, shop_id: &str, at: i64) {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO products (id, user_id, shop_id, name, price_lamports, created_at) \
                 VALUES (?1, ?2, ?3, 'Item', 1, ?4)",
                libsql::params![id.to_string(), user_id.to_string(), shop_id.to_string(), at],
            )
            .await
            .expect("product");
    }

    async fn add_reusable(
        db: &libsql::Database,
        id: &str,
        seller_user: &str,
        shop_id: &str,
        at: i64,
    ) {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO reusable_links \
                    (id, seller, seller_user, shop_id, cluster, currency, amount, created_at) \
                 VALUES (?1, 'seller-wallet', ?2, ?3, 'devnet', 'sol', 1, ?4)",
                libsql::params![
                    id.to_string(),
                    seller_user.to_string(),
                    shop_id.to_string(),
                    at
                ],
            )
            .await
            .expect("reusable");
    }

    async fn add_invoice_meta(
        db: &libsql::Database,
        id: &str,
        seller_user: &str,
        shop_id: Option<&str>,
        at: i64,
    ) {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO invoice_meta \
                    (id, seller, seller_user, shop_id, name, description, created_at) \
                 VALUES (?1, 'seller-wallet', ?2, ?3, 'Invoice', '', ?4)",
                libsql::params![
                    id.to_string(),
                    seller_user.to_string(),
                    shop_id.map(str::to_string),
                    at
                ],
            )
            .await
            .expect("invoice meta");
    }

    #[allow(clippy::too_many_arguments)]
    async fn add_settlement(
        db: &libsql::Database,
        invoice: &str,
        endpoint: &str,
        seller: &str,
        payer: &str,
        created_at: i64,
        settled_at: i64,
    ) {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO settled_payments \
                    (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                     created_at, settled_at) \
                 VALUES (?1, ?2, ?3, 'ref', 'mint', 1, '', ?4, ?5, ?6)",
                libsql::params![
                    invoice.to_string(),
                    endpoint.to_string(),
                    seller.to_string(),
                    payer.to_string(),
                    created_at,
                    settled_at
                ],
            )
            .await
            .expect("settlement");
    }

    async fn add_refund(
        db: &libsql::Database,
        id: &str,
        invoice: &str,
        user_id: &str,
        signature: &str,
        at: i64,
    ) {
        let connection = db.connect().expect("connect");
        connection
            .execute(
                "INSERT INTO refunds \
                    (id, invoice, endpoint, seller, buyer, currency, amount, signature, \
                     user_id, shop_id, created_at) \
                 VALUES (?1, ?2, 'devnet', 'seller-wallet', 'buyer-wallet', 'sol', 1, ?3, \
                         ?4, 'shop-1', ?5)",
                libsql::params![
                    id.to_string(),
                    invoice.to_string(),
                    signature.to_string(),
                    user_id.to_string(),
                    at
                ],
            )
            .await
            .expect("refund");
    }

    async fn event_rows(db: &libsql::Database, user_id: &str) -> Vec<(String, String, i64)> {
        let connection = db.connect().expect("connect");
        let mut rows = connection
            .query(
                "SELECT kind, source_key, created_at FROM progress_events \
                 WHERE user_id = ?1 ORDER BY created_at ASC, kind ASC",
                libsql::params![user_id.to_string()],
            )
            .await
            .expect("events");
        let mut events = Vec::new();
        while let Some(row) = rows.next().await.expect("row") {
            events.push((
                row.get(0).expect("kind"),
                row.get(1).expect("source"),
                row.get(2).expect("time"),
            ));
        }
        events
    }

    #[tokio::test]
    async fn old_rows_get_expected_progress_and_a_second_run_adds_nothing() {
        let (db, path) = temp_db().await;
        add_user(
            &db,
            "seller-1",
            "seller@example.com",
            Some("seller-wallet"),
            100,
        )
        .await;
        add_user(
            &db,
            "buyer-1",
            "buyer@example.com",
            Some("buyer-wallet"),
            200,
        )
        .await;
        add_shop(&db, "shop-1", "seller-1", 300).await;
        add_product(&db, "product-1", "seller-1", "shop-1", 400).await;
        add_product(&db, "product-2", "seller-1", "shop-1", 450).await;
        add_reusable(&db, "reusable-1", "seller-1", "shop-1", 500).await;
        add_reusable(&db, "reusable-2", "seller-1", "shop-1", 550).await;
        add_invoice_meta(&db, "inv-1", "seller-1", Some("shop-1"), 590).await;
        add_settlement(
            &db,
            "inv-1",
            "endpoint-a",
            "seller-wallet",
            "buyer-wallet",
            700,
            600,
        )
        .await;
        add_settlement(
            &db,
            "inv-1",
            "endpoint-b",
            "seller-wallet",
            "buyer-wallet",
            700,
            600,
        )
        .await;
        add_refund(&db, "refund-1", "inv-1", "seller-1", "sig-1", 800).await;
        add_refund(&db, "refund-2", "inv-1", "seller-1", "sig-2", 850).await;

        let first = backfill(&db).await.expect("first run");
        assert_eq!(first.added, 10);
        assert_eq!(first.product_created, 2);
        assert_eq!(first.duplicates, 0);
        assert_eq!(first.over_daily_limit, 0);
        assert_eq!(first.wallet_linked, 2);
        assert_eq!(first.shop_created, 1);
        assert_eq!(first.product_added, 1);
        assert_eq!(first.reusable_created, 1);
        assert_eq!(first.buyer_payment, 1);
        assert_eq!(first.seller_sale, 1);
        assert_eq!(first.refund_issued, 1);

        assert_eq!(
            event_rows(&db, "seller-1").await,
            vec![
                ("wallet_linked".into(), "wallet".into(), 100),
                ("shop_created".into(), "shop-1".into(), 300),
                ("product_added".into(), "shop-1".into(), 400),
                ("product_created".into(), "product-1".into(), 400),
                ("product_created".into(), "product-2".into(), 450),
                ("reusable_created".into(), "account".into(), 500),
                ("seller_sale".into(), "inv-1".into(), 600),
                ("refund_issued".into(), "inv-1".into(), 800),
            ]
        );
        assert_eq!(
            event_rows(&db, "buyer-1").await,
            vec![
                ("wallet_linked".into(), "wallet".into(), 200),
                ("buyer_payment".into(), "inv-1".into(), 600),
            ]
        );

        let seller = read(&db, "seller-1").await.expect("seller progress");
        assert_eq!(seller.xp, 75);
        let badge_time = |key: &str| {
            seller
                .badges
                .iter()
                .find(|badge| badge.key == key)
                .and_then(|badge| badge.awarded_at)
        };
        assert_eq!(badge_time("wallet_ready"), Some(100));
        assert_eq!(badge_time("open_for_business"), Some(300));
        assert_eq!(badge_time("menu_ready"), Some(400));
        assert_eq!(badge_time("code_maker"), Some(500));
        assert_eq!(badge_time("first_sale"), Some(600));
        assert_eq!(badge_time("refund_given"), Some(800));

        let buyer = read(&db, "buyer-1").await.expect("buyer progress");
        assert_eq!(buyer.xp, 30);
        assert_eq!(
            buyer
                .badges
                .iter()
                .find(|badge| badge.key == "first_payment")
                .and_then(|badge| badge.awarded_at),
            Some(600)
        );

        let second = backfill(&db).await.expect("second run");
        assert_eq!(second.added, 0);
        assert_eq!(second.duplicates, 10);
        assert_eq!(second.over_daily_limit, 0);
        assert_eq!(event_rows(&db, "seller-1").await.len(), 8);
        assert_eq!(event_rows(&db, "buyer-1").await.len(), 2);
        let seller_again = read(&db, "seller-1").await.expect("seller progress again");
        assert_eq!(seller_again, seller);

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn only_a_shop_with_its_own_look_counts_as_designed() {
        let (db, path) = temp_db().await;
        for (user, shop) in [("user-1", "shop-1"), ("user-2", "shop-2")] {
            add_user(&db, user, &format!("{user}@example.com"), None, 100).await;
            add_shop(&db, shop, user, 200).await;
        }
        db.connect()
            .expect("connect")
            .execute("UPDATE shops SET font = 'serif' WHERE id = 'shop-1'", ())
            .await
            .expect("design");

        let report = backfill(&db).await.expect("backfill");
        assert_eq!(report.shop_designed, 1);
        assert!(event_rows(&db, "user-1").await.contains(&(
            "shop_designed".into(),
            "account".into(),
            200
        )));

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn anonymous_buyers_and_self_payments_are_skipped() {
        let (db, path) = temp_db().await;
        add_user(
            &db,
            "seller-1",
            "seller@example.com",
            Some("seller-wallet"),
            100,
        )
        .await;
        add_shop(&db, "shop-1", "seller-1", 200).await;
        add_invoice_meta(&db, "inv-anon", "seller-1", Some("shop-1"), 250).await;
        add_invoice_meta(&db, "inv-self", "seller-1", Some("shop-1"), 260).await;
        add_settlement(
            &db,
            "inv-anon",
            "endpoint-a",
            "seller-wallet",
            "unknown-wallet",
            300,
            300,
        )
        .await;
        add_settlement(
            &db,
            "inv-self",
            "endpoint-a",
            "seller-wallet",
            "seller-wallet",
            400,
            400,
        )
        .await;

        let report = backfill(&db).await.expect("backfill");
        assert_eq!(report.seller_sale, 1);
        assert_eq!(report.buyer_payment, 0);
        assert_eq!(report.added, 3);
        assert_eq!(
            event_rows(&db, "seller-1").await,
            vec![
                ("wallet_linked".into(), "wallet".into(), 100),
                ("shop_created".into(), "shop-1".into(), 200),
                ("seller_sale".into(), "inv-anon".into(), 300),
            ]
        );

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn daily_limits_apply_in_chronological_order_despite_insertion_order() {
        let (db, path) = temp_db().await;
        add_user(
            &db,
            "seller-1",
            "seller@example.com",
            Some("seller-wallet"),
            100,
        )
        .await;
        add_user(
            &db,
            "buyer-1",
            "buyer@example.com",
            Some("buyer-wallet"),
            100,
        )
        .await;
        add_shop(&db, "shop-1", "seller-1", 150).await;
        for (invoice, at) in [
            ("inv-a", DAY + 300),
            ("inv-b", DAY + 100),
            ("inv-c", DAY + 400),
            ("inv-d", DAY + 200),
        ] {
            add_invoice_meta(&db, invoice, "seller-1", Some("shop-1"), at).await;
            add_settlement(
                &db,
                invoice,
                "endpoint-a",
                "seller-wallet",
                "buyer-wallet",
                at,
                at,
            )
            .await;
        }

        let report = backfill(&db).await.expect("backfill");
        assert_eq!(report.buyer_payment, 4);
        assert_eq!(report.over_daily_limit, 1);
        assert_eq!(report.seller_sale, 4);
        let buyer_events: Vec<_> = event_rows(&db, "buyer-1")
            .await
            .into_iter()
            .filter(|(kind, _, _)| kind == "buyer_payment")
            .map(|(_, source, at)| (source, at))
            .collect();
        // The fourth payment of the day is kept for the badges, without points.
        assert_eq!(read(&db, "buyer-1").await.expect("read").xp, 20 + 3 * 10);
        assert_eq!(
            buyer_events,
            vec![
                ("inv-b".to_string(), DAY + 100),
                ("inv-d".to_string(), DAY + 200),
                ("inv-a".to_string(), DAY + 300),
                ("inv-c".to_string(), DAY + 400),
            ]
        );

        let second = backfill(&db).await.expect("second backfill");
        assert_eq!(second.added, 0);
        assert_eq!(second.over_daily_limit, 0);

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn claims_and_known_allowances_are_filled_for_their_account() {
        let (db, path) = temp_db().await;
        add_user(&db, "user-1", "one@example.com", Some("wallet-1"), 100).await;
        add_user(&db, "user-2", "two@example.com", Some("wallet-2"), 100).await;
        let connection = db.connect().expect("connect");
        for (user, signature) in [("user-1", "sig"), ("user-2", "")] {
            connection
                .execute(
                    "INSERT INTO faucet_claims \
                     (user_id, wallet, cluster, sol_lamports, token_base_units, signature, claimed_at) \
                     VALUES (?1, 'w', 'devnet', 1, 1, ?2, 300)",
                    libsql::params![user, signature],
                )
                .await
                .expect("claim");
        }
        for (key, wallet) in [("key-1", "wallet-1"), ("key-2", "nobody")] {
            connection
                .execute(
                    "INSERT INTO session_keys (session_key, wallet, endpoint, cluster, first_seen) \
                     VALUES (?1, ?2, 'e', 'devnet', 400)",
                    libsql::params![key, wallet],
                )
                .await
                .expect("session key");
        }

        let report = backfill(&db).await.expect("backfill");
        // A claim that was reserved and never sent is not an airdrop.
        assert_eq!(report.airdrop_received, 1);
        assert_eq!(report.allowance_set, 1);
        assert_eq!(
            event_rows(&db, "user-1").await,
            vec![
                ("wallet_linked".into(), "wallet".into(), 100),
                ("airdrop_received".into(), "account".into(), 300),
                ("allowance_set".into(), "account".into(), 400),
            ]
        );
        assert_eq!(event_rows(&db, "user-2").await.len(), 1);

        let _ = std::fs::remove_file(path);
    }
}
