//! Best-effort award triggers for the actions in plan 0034, Phase 2.
//!
//! Each trigger writes its event through `store::award`, which is idempotent.
//! A progress failure is logged and swallowed: it never fails the wallet link,
//! shop write, product write, reusable code, settlement or refund that earned
//! it. The idempotent backfill can repair a missed event.

use crate::auth;
use crate::payments::ApiResult;

use super::rules::{is_self_payment, EventKind};
use super::store::{award, Award};

/// Source keys shared with the backfill, so live and filled events match.
pub(super) const WALLET_KEY: &str = "wallet";
pub(super) const ACCOUNT_KEY: &str = "account";

/// Writes one event, or logs the failure and carries on.
async fn best_effort(db: &libsql::Database, entry: Award<'_>) {
    if let Err(error) = award(db, entry).await {
        tracing::error!(
            kind = entry.kind.as_str(),
            user_id = entry.user_id,
            %error,
            "progress award failed"
        );
    }
}

/// A wallet was attached to the account, through the normal or the ticket
/// flow. One event per account, even after unlink and relink.
pub async fn wallet_linked(db: &libsql::Database, user_id: &str) {
    best_effort(
        db,
        Award {
            user_id,
            kind: EventKind::WalletLinked,
            source_key: WALLET_KEY,
            created_at: auth::unix_now(),
        },
    )
    .await;
}

/// A shop was created. The shop id makes it count once per shop.
pub async fn shop_created(db: &libsql::Database, user_id: &str, shop_id: &str, created_at: i64) {
    best_effort(
        db,
        Award {
            user_id,
            kind: EventKind::ShopCreated,
            source_key: shop_id,
            created_at,
        },
    )
    .await;
}

/// A product was added to a shop. The points count once per shop, so their key
/// is the shop id; the product itself is a second event, without points, for
/// the badge that counts products.
pub async fn product_added(
    db: &libsql::Database,
    user_id: &str,
    shop_id: &str,
    product_id: &str,
    created_at: i64,
) {
    best_effort(
        db,
        Award {
            user_id,
            kind: EventKind::ProductAdded,
            source_key: shop_id,
            created_at,
        },
    )
    .await;
    best_effort(
        db,
        Award {
            user_id,
            kind: EventKind::ProductCreated,
            source_key: product_id,
            created_at,
        },
    )
    .await;
}

/// A shop's design was changed. One event per account.
pub async fn shop_designed(db: &libsql::Database, user_id: &str) {
    best_effort(
        db,
        Award {
            user_id,
            kind: EventKind::ShopDesigned,
            source_key: ACCOUNT_KEY,
            created_at: auth::unix_now(),
        },
    )
    .await;
}

/// The starter tokens were sent. One claim, so one event, per account.
pub async fn airdrop_received(db: &libsql::Database, user_id: &str) {
    best_effort(
        db,
        Award {
            user_id,
            kind: EventKind::AirdropReceived,
            source_key: ACCOUNT_KEY,
            created_at: auth::unix_now(),
        },
    )
    .await;
}

/// A reusable payment code was created. One event per account.
pub async fn reusable_created(db: &libsql::Database, user_id: &str, created_at: i64) {
    best_effort(
        db,
        Award {
            user_id,
            kind: EventKind::ReusableCreated,
            source_key: ACCOUNT_KEY,
            created_at,
        },
    )
    .await;
}

/// A settled sale was refunded, in full or in part. The badge records the fact
/// once per invoice; the event gives no points and reverses none.
pub async fn refund_issued(db: &libsql::Database, user_id: &str, invoice: &str, created_at: i64) {
    best_effort(
        db,
        Award {
            user_id,
            kind: EventKind::RefundIssued,
            source_key: invoice,
            created_at,
        },
    )
    .await;
}

/// A confirmed settlement was recorded. The seller account comes from the
/// shop or invoice owner and the buyer account from the payer's linked wallet.
/// A missing account earns nothing, and a self-payment earns nothing for
/// either side. Never fails the settlement.
pub async fn settlement_recorded(
    db: &libsql::Database,
    invoice: &str,
    seller_wallet: &str,
    buyer_wallet: &str,
    settled_at: i64,
) {
    let created_at = if settled_at > 0 {
        settled_at
    } else {
        auth::unix_now()
    };
    let (seller_account, buyer_account) = match settlement_accounts(db, invoice, buyer_wallet).await
    {
        Ok(accounts) => accounts,
        Err(error) => {
            tracing::error!(invoice, %error, "progress settlement accounts were not resolved");
            return;
        }
    };
    if is_self_payment(
        buyer_account.as_deref(),
        Some(buyer_wallet),
        seller_account.as_deref(),
        Some(seller_wallet),
    ) {
        return;
    }
    if let Some(buyer_account) = buyer_account.as_deref() {
        best_effort(
            db,
            Award {
                user_id: buyer_account,
                kind: EventKind::BuyerPayment,
                source_key: invoice,
                created_at,
            },
        )
        .await;
    }
    if let Some(seller_account) = seller_account.as_deref() {
        best_effort(
            db,
            Award {
                user_id: seller_account,
                kind: EventKind::SellerSale,
                source_key: invoice,
                created_at,
            },
        )
        .await;
    }
}

/// The seller account that owns the invoice's shop, or the invoice's seller
/// account when it is not a shop invoice; and the account whose linked wallet
/// paid.
pub(super) async fn settlement_accounts(
    db: &libsql::Database,
    invoice: &str,
    buyer_wallet: &str,
) -> ApiResult<(Option<String>, Option<String>)> {
    let connection = db.connect().map_err(auth::internal)?;
    let seller = {
        let mut rows = connection
            .query(
                "SELECT COALESCE(NULLIF(TRIM(s.user_id), ''), NULLIF(TRIM(m.seller_user), '')) \
                 FROM invoice_meta m \
                 LEFT JOIN shops s ON s.id = m.shop_id \
                 WHERE m.id = ?1 LIMIT 1",
                [invoice.to_string()],
            )
            .await
            .map_err(auth::internal)?;
        match rows.next().await.map_err(auth::internal)? {
            Some(row) => row.get::<Option<String>>(0).ok().flatten(),
            None => None,
        }
    };
    let buyer_wallet = buyer_wallet.trim();
    let buyer = if buyer_wallet.is_empty() {
        None
    } else {
        let mut rows = connection
            .query(
                "SELECT id FROM users WHERE wallet = ?1 LIMIT 1",
                [buyer_wallet.to_string()],
            )
            .await
            .map_err(auth::internal)?;
        match rows.next().await.map_err(auth::internal)? {
            Some(row) => row.get::<String>(0).ok(),
            None => None,
        }
    };
    Ok((seller, buyer))
}
