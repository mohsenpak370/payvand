//! The invoice details the chain does not keep, read back from our own rows.

use crate::payments::{self, PaymentStatus};

use super::model::MyTransaction;

/// Fills in the name, the description and the receipt lines each invoice was
/// made with, from the rows written when the code was created. The chain keeps
/// none of them, so this is the only place they can come from; a read that
/// fails leaves them empty rather than failing the whole history.
///
/// It also puts in the shop and the refunds: a payment from one of the seller's
/// shops carries its shop, and one the seller refunded carries how much and when
/// — with a full refund turning its status to `refunded`.
pub(super) async fn fill_invoice_meta(db: &libsql::Database, items: &mut [MyTransaction]) {
    if items.is_empty() {
        return;
    }

    let ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let placeholders = (1..=ids.len())
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ");

    let read = async {
        let connection = db.connect()?;
        connection
            .query(
                &format!(
                    "SELECT m.id, m.name, m.description, m.items, \
                         COALESCE(m.shop_id, ( \
                             SELECT r.shop_id FROM reusable_links r \
                             WHERE r.id = m.reusable_id AND m.reusable_id <> '' \
                               AND r.shop_id IS NOT NULL \
                         )) AS shop_id \
                     FROM invoice_meta m \
                     WHERE m.id IN ({placeholders})"
                ),
                libsql::params_from_iter(ids.iter().cloned()),
            )
            .await
    }
    .await;

    let Ok(mut rows) = read else {
        return;
    };

    let mut found: std::collections::HashMap<
        String,
        (String, String, Vec<payments::PaymentItem>, Option<String>),
    > = std::collections::HashMap::new();
    while let Ok(Some(row)) = rows.next().await {
        let Ok(id) = row.get::<String>(0) else {
            continue;
        };
        let Ok(name) = row.get::<String>(1) else {
            continue;
        };
        let Ok(description) = row.get::<String>(2) else {
            continue;
        };
        // A row written before receipts were kept has an empty string here,
        // and a malformed one is no reason to drop the name beside it.
        let items = row
            .get::<String>(3)
            .ok()
            .and_then(|json| serde_json::from_str::<Vec<payments::PaymentItem>>(&json).ok())
            .unwrap_or_default();
        // A shop's own invoice carries the shop; one its reusable code opened
        // leaves it out, because the code is what names the shop — so the link's
        // row is asked as well.
        let shop_id = row
            .get::<String>(4)
            .ok()
            .filter(|shop_id| !shop_id.is_empty());
        found.insert(id, (name, description, items, shop_id));
    }
    drop(rows);

    // A discount taken at checkout changes the price, and the price is part of
    // the address: such a payment has no row of its own to name it.
    let unnamed: Vec<String> = ids
        .iter()
        .filter(|id| {
            found
                .get(*id)
                .is_none_or(|(name, description, receipt, _)| {
                    name.is_empty() && description.is_empty() && receipt.is_empty()
                })
        })
        .cloned()
        .collect();
    for (id, (name, description, receipt)) in details_by_reference(db, &unnamed).await {
        let row = found.entry(id).or_default();
        (row.0, row.1, row.2) = (name, description, receipt);
    }

    let refunds = crate::refunds::refunds_by_invoice(db, &ids).await;
    let ratings = ratings_by_invoice(db, &ids).await;

    for item in items {
        if let Some((name, description, receipt, shop_id)) = found.get(&item.id) {
            if item.name.is_empty() {
                item.name = name.clone();
            }
            if item.description.is_empty() {
                item.description = description.clone();
            }
            if item.items.is_empty() {
                item.items = receipt.clone();
            }
            if let Some(shop_id) = shop_id {
                item.from_shop = true;
                item.shop_id = Some(shop_id.clone());
            }
        }
        // Only the buyer's own rating is shown, which is this wallet's: the
        // query above named the invoice, and a shop's seller sees it too, so
        // the row is only filled for a payment this wallet sent.
        if item.direction == "sent" {
            if let Some(rating) = ratings.get(&item.id) {
                item.rating = Some(*rating);
            }
        }
        if let Some(refund) = refunds.get(&item.id) {
            item.refunded_amount = refund.amount;
            item.refunded_at_unix =
                (refund.refunded_at_unix > 0).then_some(refund.refunded_at_unix);
            // A full refund is its own state; a partial one stays settled and
            // shows the refunded amount beside it.
            if refund.amount > 0 && item.amount > 0 && refund.amount >= item.amount {
                item.status = PaymentStatus::Refunded;
            }
        }
    }
}

/// The name, description and receipt lines of a settled payment whose own
/// address was never recorded, taken from the invoice it was made from: a
/// discounted payment keeps the seller and the reference and nothing else.
///
/// Only a row written by the account the seller's wallet is linked to counts.
/// The reference is public once paid, so without that check anyone signed in
/// could record an invoice under it and put their own words in this history.
async fn details_by_reference(
    db: &libsql::Database,
    invoices: &[String],
) -> std::collections::HashMap<String, (String, String, Vec<payments::PaymentItem>)> {
    let mut found = std::collections::HashMap::new();
    if invoices.is_empty() {
        return found;
    }
    let Ok(connection) = db.connect() else {
        return found;
    };
    let placeholders = (1..=invoices.len())
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let read = connection
        .query(
            &format!(
                "SELECT sp.invoice, m.name, m.description, m.items \
                 FROM settled_payments sp \
                 JOIN invoice_meta m ON m.seller = sp.seller AND m.reference = sp.reference \
                 JOIN users u ON u.id = m.seller_user AND u.wallet = sp.seller \
                 WHERE sp.invoice IN ({placeholders}) AND sp.reference <> '' \
                   AND m.id <> sp.invoice"
            ),
            libsql::params_from_iter(invoices.iter().cloned()),
        )
        .await;
    let Ok(mut rows) = read else {
        return found;
    };
    while let Ok(Some(row)) = rows.next().await {
        let Ok(invoice) = row.get::<String>(0) else {
            continue;
        };
        let receipt = row
            .get::<String>(3)
            .ok()
            .and_then(|json| serde_json::from_str::<Vec<payments::PaymentItem>>(&json).ok())
            .unwrap_or_default();
        // An invoice has one row per currency, all with the same words.
        found.entry(invoice).or_insert((
            row.get::<String>(1).unwrap_or_default(),
            row.get::<String>(2).unwrap_or_default(),
            receipt,
        ));
    }
    found
}

/// The ratings given on these invoices, keyed by invoice. A read that fails
/// leaves the rows unmarked rather than failing the whole history.
async fn ratings_by_invoice(
    db: &libsql::Database,
    invoices: &[String],
) -> std::collections::HashMap<String, u8> {
    let mut found = std::collections::HashMap::new();
    if invoices.is_empty() {
        return found;
    }
    let Ok(connection) = db.connect() else {
        return found;
    };
    let placeholders = (1..=invoices.len())
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let read = connection
        .query(
            &format!("SELECT invoice, rating FROM shop_ratings WHERE invoice IN ({placeholders})"),
            libsql::params_from_iter(invoices.iter().cloned()),
        )
        .await;
    let Ok(mut rows) = read else {
        return found;
    };
    while let Ok(Some(row)) = rows.next().await {
        let Ok(invoice) = row.get::<String>(0) else {
            continue;
        };
        let rating = row.get::<i64>(1).unwrap_or(0);
        if (1..=5).contains(&rating) {
            found.insert(invoice, rating as u8);
        }
    }
    found
}

#[cfg(test)]
mod tests;
