//! Reading one seller's invoice rows, newest first: the history a feed lists,
//! and the reusable lookups it still watches. No cluster read happens here.

use crate::payments::model::{
    PaymentOption, PaymentRecord, PaymentStatus, HISTORY_READ_MAX, SOL_CURRENCY, SOL_DECIMALS,
    STABLE_DECIMALS,
};

/// How many of a seller's unpaid reusable invoices a feed still watches. A code
/// is opened far more often than it is paid, so this is deliberately a handful:
/// the newest ones, which are the invoices a code on screen was minted into. An
/// older lookup that settles is found by the watch on its own address, the
/// buyer's poll, or the program scan.
pub const AWAITING_REUSABLE_LIMIT: usize = 32;

/// When this API wrote the invoice behind an address, if it wrote one.
///
/// The chain cannot date an unpaid invoice: the account only exists once it
/// settles. This row is the only clock an expiry can be measured from, and an
/// address with no row (an older invoice, or one read off a scan) is left
/// undated rather than guessed at.
pub async fn invoice_created_at(db: &libsql::Database, invoice: &str) -> Option<i64> {
    let read = async {
        let connection = db.connect()?;
        connection
            .query(
                "SELECT created_at FROM invoice_meta WHERE id = ?1",
                libsql::params![invoice.to_string()],
            )
            .await
    }
    .await;
    let mut rows = read.ok()?;
    rows.next().await.ok()??.get::<i64>(0).ok()
}

/// The invoices this wallet made, newest first, as far as our own rows can
/// say — no cluster read at all.
///
/// Each row is one address the invoice can be paid at, so an invoice priced in
/// SOL and USDC is two entries — the same shape a chain read returns. The facts
/// come from the row rather than from a `pending_record`, on purpose: the chain
/// answering nothing (a hiccup, an invoice not yet created) must not make an
/// invoice disappear from its own seller's history.
///
/// A reusable code mints an invoice on every visit, paid or not, so those rows
/// are history only once they settle: reloading a code page would otherwise
/// fill the seller's page with lookups and push the payments off it. An unpaid
/// one is not lost — [`reusable_invoices_awaiting`] still watches it, and a paid
/// one is listed from the load that finds it.
///
/// `amount > 0` is the line between an invoice this API recorded and a row from
/// before it did: those carry only a name, and there is nothing left to fill them
/// from — the invoice account they once stood for is created and closed inside
/// the settle — so the program scan is their only answer.
pub async fn recorded_invoices(
    db: &libsql::Database,
    wallet: &str,
    cluster: &str,
    limit: usize,
) -> Vec<PaymentRecord> {
    invoice_rows(db, wallet, cluster, LISTED, Vec::new(), limit, 0).await
}

/// [`recorded_invoices`] as one page of a longer history: the newest `limit`
/// rows after skipping `offset` of them, which is how a feed walks a wallet's
/// payments without reading the ones already on screen.
pub async fn recorded_invoices_page(
    db: &libsql::Database,
    wallet: &str,
    cluster: &str,
    limit: usize,
    offset: usize,
) -> Vec<PaymentRecord> {
    invoice_rows(db, wallet, cluster, LISTED, Vec::new(), limit, offset).await
}

/// The reusable invoices of this seller that have not settled: not history, but
/// worth one watch each, so a payment made while nobody was polling its status
/// is still discovered here and becomes history.
pub async fn reusable_invoices_awaiting(
    db: &libsql::Database,
    wallet: &str,
    cluster: &str,
    limit: usize,
) -> Vec<PaymentRecord> {
    invoice_rows(db, wallet, cluster, AWAITING, Vec::new(), limit, 0).await
}

/// The rows a history lists: every one-time invoice, and a reusable code's
/// lookups once they are paid.
pub(crate) const LISTED: &str = "AND (reusable_id = '' OR paid_at > 0 \
     OR id IN (SELECT invoice FROM settled_payments))";

/// A reusable code's lookups that nobody has paid yet.
pub(super) const AWAITING: &str = "AND reusable_id <> '' AND paid_at = 0 \
     AND id NOT IN (SELECT invoice FROM settled_payments)";

/// One seller's invoice rows, newest first, narrowed by `selection`.
///
/// `selection` is a fragment this module owns, never a request value, so it is
/// written into the statement rather than bound — like the limit. The values it
/// asks for are bound from `?3` on, in the order of `extra`.
pub(super) async fn invoice_rows(
    db: &libsql::Database,
    wallet: &str,
    cluster: &str,
    selection: &str,
    extra: Vec<libsql::Value>,
    limit: usize,
    offset: usize,
) -> Vec<PaymentRecord> {
    let mut params: Vec<libsql::Value> =
        vec![wallet.to_string().into(), cluster.to_string().into()];
    params.extend(extra);
    let read = async {
        let connection = db.connect()?;
        connection
            .query(
                // The limit and the offset are numbers this module owns, so they
                // are written into the statement rather than bound: a bound LIMIT
                // is read as a string by some drivers, which is an error rather
                // than a page.
                &format!(
                    "SELECT id, seller, reference, endpoint, currency, mint, amount, memo, created_at \
                     FROM invoice_meta \
                     WHERE seller = ?1 AND cluster = ?2 AND amount > 0 {selection} \
                     ORDER BY created_at DESC, id ASC LIMIT {} OFFSET {}",
                    limit.min(HISTORY_READ_MAX),
                    offset
                ),
                libsql::params_from_iter(params),
            )
            .await
    }
    .await;

    let mut rows = match read {
        Ok(rows) => rows,
        Err(error) => {
            tracing::info!(%error, "recorded invoices were not readable");
            return Vec::new();
        }
    };
    let mut records = Vec::new();
    while let Ok(Some(row)) = rows.next().await {
        let Ok(id) = row.get::<String>(0) else {
            continue;
        };
        let seller = row.get::<String>(1).unwrap_or_default();
        let reference = row.get::<String>(2).unwrap_or_default();
        let endpoint = row.get::<String>(3).unwrap_or_default();
        let currency = row.get::<String>(4).unwrap_or_default();
        let mint = row.get::<String>(5).unwrap_or_default();
        let amount = row.get::<i64>(6).unwrap_or(0).max(0) as u64;
        let memo = row.get::<String>(7).unwrap_or_default();
        let created_at = row.get::<i64>(8).unwrap_or(0);
        let is_sol = currency == SOL_CURRENCY;
        records.push(PaymentRecord {
            id: id.clone(),
            status: PaymentStatus::Pending,
            payment_pda: id.clone(),
            seller,
            seller_user: None,
            reference,
            amount_lamports: if is_sol { amount } else { 0 },
            options: vec![PaymentOption {
                currency,
                mint,
                decimals: if is_sol {
                    SOL_DECIMALS
                } else {
                    STABLE_DECIMALS
                },
                amount,
                payment_pda: id,
            }],
            memo,
            name: String::new(),
            description: String::new(),
            items: Vec::new(),
            discount: None,
            allow_discounts: false,
            cluster: cluster.to_string(),
            endpoint,
            settled_by: None,
            created_at_unix: created_at,
            settled_at_unix: 0,
            fee: None,
            seller_proceeds: None,
        });
    }
    records
}
