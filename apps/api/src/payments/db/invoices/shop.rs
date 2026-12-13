//! Which of a seller's invoice rows one of their shops lists.

use crate::payments::model::PaymentRecord;

use super::read::{invoice_rows, AWAITING, LISTED};

/// Which rows belong to shop `?3` of account `?4`.
///
/// An invoice made on a shop's page since invoices kept their shop says so in
/// its own row, and that answer is final. A row without one — older than the
/// column, or minted by a reusable code — belongs to a shop when the reusable
/// code that minted it is filed there. A one-time invoice from before the
/// column names no shop, and is listed in the profile history only: saving a
/// copy of its code under a shop was tried and retired, because a paid one is
/// a dead link.
/// The same condition with the shop bound at `?{start}` and the account at
/// `?{start + 1}`, for a statement that numbers its own parameters differently.
pub(crate) fn in_shop(start: usize) -> String {
    let shop = start;
    let user = start + 1;
    format!(
        "AND (invoice_meta.shop_id = ?{shop} OR (invoice_meta.shop_id IS NULL AND \
         invoice_meta.reusable_id IN \
             (SELECT id FROM reusable_links WHERE shop_id = ?{shop} AND seller_user = ?{user})))"
    )
}

/// [`recorded_invoices`](super::recorded_invoices), narrowed to one of the seller's shops. The shop must
/// already be known to be `user_id`'s: this only reads rows.
pub async fn shop_invoices(
    db: &libsql::Database,
    wallet: &str,
    cluster: &str,
    user_id: &str,
    shop_id: &str,
    limit: usize,
) -> Vec<PaymentRecord> {
    shop_invoices_page(db, wallet, cluster, user_id, shop_id, limit, 0).await
}

/// [`shop_invoices`] as one page of a longer history: the newest `limit` rows
/// after skipping `offset` of them.
pub async fn shop_invoices_page(
    db: &libsql::Database,
    wallet: &str,
    cluster: &str,
    user_id: &str,
    shop_id: &str,
    limit: usize,
    offset: usize,
) -> Vec<PaymentRecord> {
    invoice_rows(
        db,
        wallet,
        cluster,
        &format!("{LISTED} {}", in_shop(3)),
        shop_params(user_id, shop_id),
        limit,
        offset,
    )
    .await
}

/// [`reusable_invoices_awaiting`](super::reusable_invoices_awaiting), narrowed to one of the seller's shops.
pub async fn shop_reusable_awaiting(
    db: &libsql::Database,
    wallet: &str,
    cluster: &str,
    user_id: &str,
    shop_id: &str,
    limit: usize,
) -> Vec<PaymentRecord> {
    invoice_rows(
        db,
        wallet,
        cluster,
        &format!("{AWAITING} {}", in_shop(3)),
        shop_params(user_id, shop_id),
        limit,
        0,
    )
    .await
}

fn shop_params(user_id: &str, shop_id: &str) -> Vec<libsql::Value> {
    vec![shop_id.to_string().into(), user_id.to_string().into()]
}

#[cfg(test)]
mod tests;
