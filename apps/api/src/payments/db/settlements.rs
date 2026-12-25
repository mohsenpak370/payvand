//! Settlement rows: durable history and best-effort writes.

use solana_pubkey::Pubkey;
use std::collections::HashMap;
use std::str::FromStr;

use super::super::{
    model::{PaymentRecord, HISTORY_READ_MAX},
    onchain::{
        accounts::{OnchainReceipt, ReceiptMarker},
        records::receipt_record,
    },
};

/// The settlements this wallet paid, newest first.
///
/// These are rows history already resolved: the payer is only known from the
/// settle transaction, so an invoice this wallet bought is here rather than in
/// the invoice rows it did not make. No cluster read is needed to answer.
pub async fn settlements_paid_by(
    db: &libsql::Database,
    endpoint: &str,
    cluster: &str,
    wallet: &str,
    limit: usize,
) -> Vec<PaymentRecord> {
    settlements_paid_by_any(db, endpoint, cluster, &[wallet.to_string()], limit).await
}

/// The same rows for every key that can stand for one buyer: the wallet itself,
/// and the session keys its allowances pay with.
///
/// A silent payment is signed by the session key, so its row is keyed by that
/// address. The mapping behind the extra keys is in `session_keys` — learned
/// from a budget account once, never scanned for on the usual request.
pub async fn settlements_paid_by_any(
    db: &libsql::Database,
    endpoint: &str,
    cluster: &str,
    payers: &[String],
    limit: usize,
) -> Vec<PaymentRecord> {
    if payers.is_empty() {
        return Vec::new();
    }
    // One placeholder per payer: the wallet first, then its session keys.
    let placeholders = (0..payers.len())
        .map(|index| format!("?{}", index + 2))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT invoice, seller, reference, mint, amount, memo, payer, created_at, settled_at, fee, seller_proceeds \
         FROM settled_payments WHERE endpoint = ?1 AND payer IN ({placeholders}) \
         ORDER BY settled_at DESC, created_at DESC, invoice ASC LIMIT {}",
        limit.min(HISTORY_READ_MAX)
    );
    let read = async {
        let connection = db.connect()?;
        let mut values: Vec<libsql::Value> = Vec::with_capacity(payers.len() + 1);
        values.push(libsql::Value::Text(endpoint.to_string()));
        values.extend(
            payers
                .iter()
                .map(|payer| libsql::Value::Text(payer.clone())),
        );
        connection.query(&sql, values).await
    }
    .await;

    let mut rows = match read {
        Ok(rows) => rows,
        Err(error) => {
            tracing::info!(%error, "stored settlements were not readable");
            return Vec::new();
        }
    };
    records_from(&mut rows, cluster, endpoint).await
}

/// The settlements one of a seller's shops took, newest first, from the rows
/// alone.
///
/// This is the export's read, and it is narrower than a feed's on purpose: a
/// row here is a settlement some read already resolved, so a file of everything
/// a shop was paid needs no cluster call and no page's worth of history. A
/// payment nobody's client observed is in this table from the first status read
/// that resolves it, and not before.
pub async fn shop_settlements(
    db: &libsql::Database,
    endpoint: &str,
    cluster: &str,
    user_id: &str,
    shop_id: &str,
    limit: usize,
) -> Vec<PaymentRecord> {
    let read = async {
        let connection = db.connect()?;
        connection
            .query(
                &format!(
                    "SELECT sp.invoice, sp.seller, sp.reference, sp.mint, sp.amount, sp.memo, \
                            sp.payer, sp.created_at, sp.settled_at, sp.fee, sp.seller_proceeds \
                     FROM settled_payments sp \
                     JOIN invoice_meta ON invoice_meta.id = sp.invoice \
                     WHERE sp.endpoint = ?1 {} \
                     ORDER BY sp.settled_at DESC LIMIT {}",
                    super::invoices::in_shop(2),
                    limit
                ),
                (
                    endpoint.to_string(),
                    shop_id.to_string(),
                    user_id.to_string(),
                ),
            )
            .await
    }
    .await;

    let mut rows = match read {
        Ok(rows) => rows,
        Err(error) => {
            tracing::info!(%error, "stored settlements were not readable");
            return Vec::new();
        }
    };
    records_from(&mut rows, cluster, endpoint).await
}

/// The receipt behind each `settled_payments` row in one result set: the same
/// columns, read the same way, for every query that lists them.
async fn records_from(
    rows: &mut libsql::Rows,
    cluster: &str,
    endpoint: &str,
) -> Vec<PaymentRecord> {
    let mut records = Vec::new();
    while let Ok(Some(row)) = rows.next().await {
        let Ok(invoice) = row.get::<String>(0) else {
            continue;
        };
        let Ok(invoice) = Pubkey::from_str(&invoice) else {
            continue;
        };
        let seller = row.get::<String>(1).unwrap_or_default();
        let reference = row.get::<String>(2).unwrap_or_default();
        let mint = row.get::<String>(3).unwrap_or_default();
        let amount = row.get::<i64>(4).unwrap_or(0);
        let memo = row.get::<String>(5).unwrap_or_default();
        let payer = row.get::<String>(6).unwrap_or_default();
        let created_at = row.get::<i64>(7).unwrap_or(0);
        let settled_at = row.get::<i64>(8).unwrap_or(0);
        let fee = stored_fee(&row);
        let seller_proceeds = stored_seller_proceeds(&row);
        records.push(receipt_record(
            OnchainReceipt {
                invoice,
                seller: Pubkey::from_str(&seller).unwrap_or_default(),
                reference: Pubkey::from_str(&reference).unwrap_or_default(),
                mint: Pubkey::from_str(&mint).unwrap_or_default(),
                amount: amount.max(0) as u64,
                memo,
                payer: Pubkey::from_str(&payer).unwrap_or_default(),
                created_at,
                settled_at,
                fee,
                seller_proceeds,
                // A row keeps no trailing event fields, so they are unknown.
                to_treasury: None,
                sponsor: None,
                signatures: None,
            },
            cluster.to_string(),
            endpoint.to_string(),
        ));
    }
    records
}

/// The settlement as the database remembers it, for an instance that has never
/// seen this invoice.
///
/// `None` covers both "not stored yet" and "the database did not answer": this
/// is a cache in front of the chain, so a miss or a hiccup falls through to
/// history rather than failing a status read.
pub(crate) async fn stored_settlement(
    db: &libsql::Database,
    endpoint: &str,
    invoice: &Pubkey,
) -> Option<OnchainReceipt> {
    let marker = ReceiptMarker {
        invoice: *invoice,
        settled_at: 0,
    };
    stored_settlements(db, endpoint, std::slice::from_ref(&marker))
        .await
        .remove(invoice)
}

/// The settlements the database already knows, for every marker in one read.
///
/// A scan used to ask the database once per settlement, which on a remote
/// database is a round trip each: with the chain reads behind them, that is
/// what made a cold history slow.
///
/// An empty map covers both "none stored yet" and "the database did not
/// answer": this is a cache in front of the chain, so a miss falls through to
/// history rather than failing the scan.
pub(crate) async fn stored_settlements(
    db: &libsql::Database,
    endpoint: &str,
    markers: &[ReceiptMarker],
) -> HashMap<Pubkey, OnchainReceipt> {
    let mut found = HashMap::new();
    if markers.is_empty() {
        return found;
    }
    let Ok(connection) = db.connect() else {
        return found;
    };

    let placeholders = (2..=markers.len() + 1)
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut params: Vec<libsql::Value> = Vec::with_capacity(markers.len() + 1);
    params.push(libsql::Value::Text(endpoint.to_owned()));
    params.extend(
        markers
            .iter()
            .map(|marker| libsql::Value::Text(marker.invoice.to_string())),
    );

    let read = connection
        .query(
            &format!(
                "SELECT invoice, seller, reference, mint, amount, memo, payer, created_at, settled_at, fee, seller_proceeds \
                 FROM settled_payments WHERE endpoint = ?1 AND invoice IN ({placeholders})"
            ),
            params,
        )
        .await;

    let Ok(mut rows) = read else {
        return found;
    };
    while let Ok(Some(row)) = rows.next().await {
        let Ok(invoice) = row.get::<String>(0) else {
            continue;
        };
        let Ok(invoice) = Pubkey::from_str(&invoice) else {
            continue;
        };
        if let Some(receipt) = receipt_from_row(&row, invoice) {
            found.insert(invoice, receipt);
        }
    }
    found
}

/// One `settled_payments` row as the receipt it was written from.
fn receipt_from_row(row: &libsql::Row, invoice: Pubkey) -> Option<OnchainReceipt> {
    Some(OnchainReceipt {
        invoice,
        seller: Pubkey::from_str(&row.get::<String>(1).ok()?).ok()?,
        reference: Pubkey::from_str(&row.get::<String>(2).ok()?).ok()?,
        mint: Pubkey::from_str(&row.get::<String>(3).ok()?).ok()?,
        amount: u64::try_from(row.get::<i64>(4).ok()?).ok()?,
        memo: row.get::<String>(5).ok()?,
        payer: Pubkey::from_str(&row.get::<String>(6).ok()?).ok()?,
        created_at: row.get::<i64>(7).ok()?,
        settled_at: row.get::<i64>(8).ok()?,
        fee: stored_fee(row),
        seller_proceeds: stored_seller_proceeds(row),
        to_treasury: None,
        sponsor: None,
        signatures: None,
    })
}

/// The `fee` column: NULL on a row stored before the fee was kept.
fn stored_fee(row: &libsql::Row) -> Option<u64> {
    row.get::<Option<i64>>(9)
        .ok()
        .flatten()
        .and_then(|fee| u64::try_from(fee).ok())
}

/// The `seller_proceeds` column: NULL on a row stored before it was kept.
fn stored_seller_proceeds(row: &libsql::Row) -> Option<u64> {
    row.get::<Option<i64>>(10)
        .ok()
        .flatten()
        .and_then(|proceeds| u64::try_from(proceeds).ok())
}

/// Remembers one settlement in the database, so the history read that produced
/// it happens once per invoice per cluster instead of once per cold instance.
///
/// Best effort on purpose: the settlement is already known and the caller has
/// its record. Failing the request because a cache write failed would be worse
/// than reading history one more time on a later poll.
pub(crate) async fn store_settlement(
    db: &libsql::Database,
    endpoint: &str,
    settled: &OnchainReceipt,
) {
    store_settlements(db, endpoint, std::slice::from_ref(settled)).await;
}

/// Remembers a batch of settlements in one statement, for the scan that reads
/// many at once. Same best-effort rule as one row at a time.
pub(crate) async fn store_settlements(
    db: &libsql::Database,
    endpoint: &str,
    settled: &[OnchainReceipt],
) {
    if settled.is_empty() {
        return;
    }
    let Ok(connection) = db.connect() else {
        return;
    };

    let mut rows = Vec::with_capacity(settled.len());
    const COLUMNS: usize = 12;
    let mut params: Vec<libsql::Value> = Vec::with_capacity(settled.len() * COLUMNS);
    for (index, receipt) in settled.iter().enumerate() {
        let at = index * COLUMNS;
        let placeholders = (1..=COLUMNS)
            .map(|column| format!("?{}", at + column))
            .collect::<Vec<_>>()
            .join(", ");
        rows.push(format!("({placeholders})"));
        params.extend([
            libsql::Value::Text(receipt.invoice.to_string()),
            libsql::Value::Text(endpoint.to_owned()),
            libsql::Value::Text(receipt.seller.to_string()),
            libsql::Value::Text(receipt.reference.to_string()),
            libsql::Value::Text(receipt.mint.to_string()),
            libsql::Value::Integer(receipt.amount as i64),
            libsql::Value::Text(receipt.memo.clone()),
            libsql::Value::Text(receipt.payer.to_string()),
            libsql::Value::Integer(receipt.created_at),
            libsql::Value::Integer(receipt.settled_at),
            match receipt.fee {
                Some(fee) => libsql::Value::Integer(fee as i64),
                None => libsql::Value::Null,
            },
            match receipt.seller_proceeds {
                Some(proceeds) => libsql::Value::Integer(proceeds as i64),
                None => libsql::Value::Null,
            },
        ]);
    }

    let written = connection
        .execute(
            &format!(
                "INSERT INTO settled_payments \
                    (invoice, endpoint, seller, reference, mint, amount, memo, payer, created_at, settled_at, fee, seller_proceeds) \
                 VALUES {} \
                 ON CONFLICT(invoice, endpoint) DO UPDATE SET \
                    seller = excluded.seller, reference = excluded.reference, \
                    mint = excluded.mint, amount = excluded.amount, \
                    memo = excluded.memo, payer = excluded.payer, \
                    created_at = excluded.created_at, settled_at = excluded.settled_at, \
                    fee = COALESCE(excluded.fee, settled_payments.fee), \
                    seller_proceeds = COALESCE(excluded.seller_proceeds, settled_payments.seller_proceeds)",
                rows.join(", ")
            ),
            params,
        )
        .await;
    drop(connection);
    match written {
        Ok(_) => {
            // Best effort after the row is stored: a progress failure is
            // logged by the trigger and never fails the settlement.
            for receipt in settled {
                crate::progress::settlement_recorded(
                    db,
                    &receipt.invoice.to_string(),
                    &receipt.seller.to_string(),
                    &receipt.payer.to_string(),
                    receipt.settled_at,
                )
                .await;
            }
        }
        Err(error) => tracing::info!(%error, "settlements were not cached"),
    }
}

#[cfg(test)]
mod tests;
