//! Which of a seller's invoice rows one of their shops lists.

use crate::payments::model::PaymentRecord;

use super::read::{invoice_rows, AWAITING, LISTED};

/// Which rows belong to shop `?3` of account `?4`.
///
/// An invoice made on a shop's page since invoices kept their shop says so in
/// its own row, and that answer is final. A row without one — older than the
/// column, or minted by a reusable code — belongs to a shop when something the
/// seller filed there names it: the reusable code that minted it, or a saved
/// copy of its code. A saved code names one address, so every row sharing its
/// reference is the same invoice in another currency. A one-time invoice from
/// before the column that was never saved names no shop, and is listed in the
/// profile history only.
/// The same condition with the shop bound at `?{start}` and the account at
/// `?{start + 1}`, for a statement that numbers its own parameters differently.
pub(crate) fn in_shop(start: usize) -> String {
    let shop = start;
    let user = start + 1;
    format!(
        "AND (invoice_meta.shop_id = ?{shop} OR (invoice_meta.shop_id IS NULL AND ( \
         invoice_meta.reusable_id IN \
             (SELECT id FROM reusable_links WHERE shop_id = ?{shop} AND seller_user = ?{user}) \
         OR invoice_meta.id IN \
             (SELECT payment_id FROM saved_payments WHERE shop_id = ?{shop} AND user_id = ?{user}) \
         OR (invoice_meta.reference <> '' AND invoice_meta.reference IN \
             (SELECT m.reference FROM saved_payments s JOIN invoice_meta m ON m.id = s.payment_id \
              WHERE s.shop_id = ?{shop} AND s.user_id = ?{user})))))"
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
    invoice_rows(
        db,
        wallet,
        cluster,
        &format!("{LISTED} {}", in_shop(3)),
        shop_params(user_id, shop_id),
        limit,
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
    )
    .await
}

fn shop_params(user_id: &str, shop_id: &str) -> Vec<libsql::Value> {
    vec![shop_id.to_string().into(), user_id.to_string().into()]
}

#[cfg(test)]
mod tests;
