//! Writing invoice rows: an invoice this API made, what a fallback scan found,
//! and a reusable code's lookup once it is paid. Every write here is best
//! effort — the invoice is on chain already, and a cache that failed to write
//! must never turn a working code into an error.

use crate::payments::model::{PaymentRecord, SOL_CURRENCY};

/// Remembers an invoice this API made: what it is called, what it sells, and
/// everything a status read or a history row needs to rebuild it — the seller,
/// the reference, the cluster, and per address the currency, mint and amount.
///
/// The name, the description and the receipt lines exist only in the code the
/// seller shares, so the chain cannot supply them. Everything else could be read
/// back from the cluster, one `getProgramAccounts` for the whole program; this
/// row is what lets a feed ask about its own invoices instead.
///
/// A row is written for every currency the invoice accepts, not only for its
/// primary address: the history is keyed by the address that was actually paid,
/// so an invoice taking SOL and USDC paid in USDC would otherwise find nothing
/// under that PDA.
///
/// Best effort by design. The invoice already exists on chain when this runs,
/// and a cache that failed to write must never turn a working code into an
/// error.
///
/// `reusable_id` names the code that minted this invoice, when one did: a code
/// is opened far more often than it is paid, and a row that says so is what
/// keeps those unpaid lookups out of the seller's history until they settle.
///
/// `shop_id` is the shop the invoice was made on, already checked to be the
/// seller's own: it is what lists the payment on that shop's page. A reusable
/// code's invoice leaves it out — the code itself names its shop.
pub async fn remember_invoice(
    db: &libsql::Database,
    record: &PaymentRecord,
    seller_user: Option<&str>,
    reusable_id: Option<&str>,
    shop_id: Option<&str>,
) {
    let discount_code = record
        .discount
        .as_ref()
        .map(|discount| discount.code.clone());
    remember_invoice_with_code(
        db,
        record,
        seller_user,
        reusable_id,
        shop_id,
        discount_code.as_deref(),
        &[],
    )
    .await;
}

/// The same write with the discount code named explicitly. Shop invoices bake
/// their discount into the option amounts, so their payment record carries no
/// discount field; the code is still stored here to count its redemption once
/// the invoice settles.
///
/// `product_ids` names the products an order contained: a rating of this order
/// is copied to them as well. Empty for an invoice not built from a cart.
pub async fn remember_invoice_with_code(
    db: &libsql::Database,
    record: &PaymentRecord,
    seller_user: Option<&str>,
    reusable_id: Option<&str>,
    shop_id: Option<&str>,
    discount_code: Option<&str>,
    product_ids: &[String],
) {
    let name = record.name.trim().to_string();
    let description = record.description.trim().to_string();
    let items = serde_json::to_string(&record.items).unwrap_or_default();
    let discount_code = discount_code.unwrap_or_default().to_string();
    let product_ids = product_ids.join(",");
    let now = crate::auth::unix_now();

    let rows = addresses(record);

    let written = async {
        let connection = db.connect()?;
        for (id, currency, mint, amount) in &rows {
            connection
                .execute(
                    "INSERT INTO invoice_meta \
                        (id, seller, reference, cluster, endpoint, currency, mint, amount, \
                         memo, seller_user, name, description, items, reusable_id, created_at, \
                         shop_id, discount_code, product_ids) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18) \
                     ON CONFLICT(id) DO UPDATE SET \
                        seller = excluded.seller, reference = excluded.reference, \
                        cluster = excluded.cluster, endpoint = excluded.endpoint, \
                        currency = excluded.currency, mint = excluded.mint, \
                        amount = excluded.amount, memo = excluded.memo, \
                        seller_user = COALESCE(excluded.seller_user, invoice_meta.seller_user), \
                        name = excluded.name, description = excluded.description, \
                        items = excluded.items, \
                        reusable_id = CASE WHEN excluded.reusable_id <> '' \
                            THEN excluded.reusable_id ELSE invoice_meta.reusable_id END, \
                        shop_id = COALESCE(excluded.shop_id, invoice_meta.shop_id), \
                        discount_code = excluded.discount_code, \
                        product_ids = CASE WHEN excluded.product_ids <> '' \
                            THEN excluded.product_ids ELSE invoice_meta.product_ids END",
                    libsql::params![
                        id.clone(),
                        record.seller.clone(),
                        record.reference.clone(),
                        record.cluster.clone(),
                        record.endpoint.clone(),
                        currency.clone(),
                        mint.clone(),
                        *amount as i64,
                        record.memo.clone(),
                        seller_user.map(str::to_owned),
                        name.clone(),
                        description.clone(),
                        items.clone(),
                        // Empty rather than NULL: the column is NOT NULL, and an
                        // invoice that came from no code is the ordinary case.
                        reusable_id.unwrap_or_default().to_string(),
                        now,
                        shop_id.map(str::to_owned),
                        discount_code.clone(),
                        product_ids.clone()
                    ],
                )
                .await?;
        }
        Ok::<(), libsql::Error>(())
    }
    .await;

    if let Err(error) = written {
        tracing::info!(%error, "invoice row was not written");
    }
}

/// Writes what a fallback scan found, so the next request is answered from our
/// own rows: the fallback is a one-off cost per invoice, not a per-request one.
///
/// `INSERT OR IGNORE` on purpose — a row this API wrote carries a seller's name,
/// description and receipt lines, and a scan cannot improve on any of them. The
/// facts it does add are the ones the old rows were missing.
pub async fn remember_scanned(db: &libsql::Database, records: &[PaymentRecord]) {
    let now = crate::auth::unix_now();
    let written = async {
        let connection = db.connect()?;
        for record in records {
            let rows = addresses(record);
            for (id, currency, mint, amount) in &rows {
                connection
                    .execute(
                        "INSERT OR IGNORE INTO invoice_meta \
                            (id, seller, reference, cluster, endpoint, currency, mint, amount, \
                             memo, seller_user, name, description, items, created_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, '', '', '', ?10)",
                        libsql::params![
                            id.clone(),
                            record.seller.clone(),
                            record.reference.clone(),
                            record.cluster.clone(),
                            record.endpoint.clone(),
                            currency.clone(),
                            mint.clone(),
                            *amount as i64,
                            record.memo.clone(),
                            now
                        ],
                    )
                    .await?;
            }
        }
        Ok::<(), libsql::Error>(())
    }
    .await;

    if let Err(error) = written {
        tracing::info!(%error, "scanned invoices were not recorded");
    }
}

/// Marks reusable invoices a feed found settled, so they are history from then
/// on whether or not their settlement row was ever written: that row needs a
/// history read that can be out of budget or fail, and an unpaid visit that
/// newer visits pushed out of
/// [`AWAITING_REUSABLE_LIMIT`](super::AWAITING_REUSABLE_LIMIT) is never asked about
/// again. Best effort, like every write here — the next load marks it again.
pub async fn mark_reusable_paid(db: &libsql::Database, ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    let placeholders = (2..=ids.len() + 1)
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut params: Vec<libsql::Value> = vec![crate::auth::unix_now().into()];
    params.extend(ids.iter().cloned().map(libsql::Value::from));
    let written = async {
        db.connect()?
            .execute(
                &format!(
                    "UPDATE invoice_meta SET paid_at = ?1 \
                     WHERE paid_at = 0 AND reusable_id <> '' AND id IN ({placeholders})"
                ),
                libsql::params_from_iter(params),
            )
            .await
    }
    .await;
    if let Err(error) = written {
        tracing::info!(%error, "paid reusable invoices were not marked");
    }
}

/// Every address an invoice can be paid at, with the currency, mint and amount
/// it charges there — one row each, because a history is keyed by the address
/// that was actually paid. A record with no options is the older one-address
/// shape: the record's own id is the invoice, priced in SOL.
fn addresses(record: &PaymentRecord) -> Vec<(String, String, String, u64)> {
    let rows: Vec<(String, String, String, u64)> = record
        .options
        .iter()
        .filter(|option| !option.payment_pda.is_empty())
        .map(|option| {
            (
                option.payment_pda.clone(),
                option.currency.clone(),
                option.mint.clone(),
                option.amount,
            )
        })
        .collect();
    if !rows.is_empty() {
        return rows;
    }
    vec![(
        record.id.clone(),
        SOL_CURRENCY.to_string(),
        String::new(),
        record.amount_lamports,
    )]
}
