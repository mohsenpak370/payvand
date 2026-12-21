//! The receipt a buyer asks for after paying from a shop's menu, sent as text
//! and as the branded HTML layout.
//!
//! Nothing here decides money: an invoice has already settled before this is
//! reachable, and the endpoint only reads rows the API wrote when it made the
//! invoice, to repeat what the buyer just bought. The address is used once, for
//! this one message, and is kept only as a dedupe key — no route returns it and
//! the seller never sees it.
//!
//! The same invoice and address twice sends one email: the claim row is the
//! fact every isolate shares, and a send that fails deletes it so the buyer can
//! try again.

use axum::extract::{Json, Path, State};
use axum::http::HeaderMap;
use serde::Deserialize;

use crate::auth;
use crate::format::{amount_text, iso_utc, readable_utc};
use crate::payments::{
    self, ApiError, ApiResult, PaymentItem, PaymentStatus, SOL_CURRENCY, SOL_DECIMALS,
    STABLE_DECIMALS,
};

/// How many receipts one caller may ask for in an hour, per invoice.
const RECEIPT_LIMIT: u32 = 3;

#[derive(Debug, Deserialize)]
pub struct ReceiptRequest {
    /// The invoice address the buyer paid.
    pub invoice: String,
    /// Where to send it. Asked for after payment, never before.
    pub email: String,
}

/// `POST /api/shops/{id}/receipt`: email the buyer their receipt.
///
/// Unauthenticated, because a buyer who scanned a counter code has no account:
/// what keeps it from being a relay is that the invoice must be this shop's own
/// row, must have settled on chain, and the body is built from that row rather
/// than from anything the request carries.
pub async fn receipt(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Json(request): Json<ReceiptRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let pubkey = payments::parse_pubkey(request.invoice.trim(), "invoice")?;
    let invoice = pubkey.to_string();
    let email = auth::normalize_email(&request.email)?;

    crate::rate_limit::hit(
        &state.db,
        "receipt",
        &format!("{}:{invoice}", crate::rate_limit::caller(&headers)),
        RECEIPT_LIMIT,
        crate::rate_limit::HOUR,
    )
    .await?;

    let paid = read_paid(&state.db, &shop_id, &invoice).await?;
    // The endpoint is the one the row was made with; a row from before it kept
    // one falls back to the cluster's own endpoint.
    let endpoint = if paid.endpoint.trim().is_empty() {
        payments::resolve_endpoint(None, &paid.cluster)?
    } else {
        paid.endpoint.clone()
    };
    let record = payments::fetch_payment_at(&endpoint, &paid.cluster, pubkey, &state.db).await?;
    if record.status != PaymentStatus::Settled {
        return Err(ApiError::Conflict(
            "This payment has not settled yet.".to_string(),
        ));
    }

    let settled_at = if record.settled_at_unix > 0 {
        record.settled_at_unix
    } else {
        paid.paid_at
    };
    let message = crate::email::Email {
        subject: format!("Your receipt from {}", paid.shop),
        text: body(&paid, &invoice, settled_at),
        html: html(&paid, &invoice, settled_at),
    };

    claim_and_send(&state.db, &invoice, &email, message, |to, message| {
        crate::email::send(&to, &message)
    })
    .await?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

/// What the receipt repeats, read from the invoice's own row.
struct Paid {
    shop: String,
    shop_id: String,
    currency: String,
    /// The unit every amount on the row is in: 9 for SOL, 6 for a stablecoin.
    decimals: u8,
    amount: u64,
    items: Vec<PaymentItem>,
    cluster: String,
    endpoint: String,
    paid_at: i64,
    /// What the seller returned, in the same base units; zero when nothing was
    /// refunded.
    refunded: u64,
    /// When the latest refund was recorded, zero when none was.
    refunded_at: i64,
}

/// The invoice's row, when it is this shop's own.
///
/// An unknown address, another shop's invoice and a code's invoice (which
/// carries no shop) all answer the same 404: the endpoint must not become a way
/// to ask which invoices exist.
async fn read_paid(db: &libsql::Database, shop_id: &str, invoice: &str) -> ApiResult<Paid> {
    let connection = db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT m.cluster, m.endpoint, m.currency, m.amount, m.items, m.paid_at, s.name, \
                 COALESCE((SELECT SUM(r.amount) FROM refunds r WHERE r.invoice = m.id), 0), \
                 COALESCE((SELECT MAX(r.created_at) FROM refunds r WHERE r.invoice = m.id), 0) \
             FROM invoice_meta m JOIN shops s ON s.id = m.shop_id \
             WHERE m.id = ?1 AND m.shop_id = ?2",
            (invoice, shop_id),
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Err(ApiError::NotFound(
            "We could not find that payment.".to_string(),
        ));
    };
    let currency: String = row.get(2).unwrap_or_default();
    Ok(Paid {
        shop: row.get::<String>(6).unwrap_or_default(),
        shop_id: shop_id.to_string(),
        decimals: decimals_for(&currency),
        currency,
        amount: row.get::<i64>(3).unwrap_or(0).max(0) as u64,
        // A malformed line list is no reason to refuse the receipt: the total
        // still stands.
        items: row
            .get::<String>(4)
            .ok()
            .and_then(|json| serde_json::from_str::<Vec<PaymentItem>>(&json).ok())
            .unwrap_or_default(),
        cluster: row.get::<String>(0).unwrap_or_default(),
        endpoint: row.get::<String>(1).unwrap_or_default(),
        paid_at: row.get::<i64>(5).unwrap_or(0),
        refunded: row.get::<i64>(7).unwrap_or(0).max(0) as u64,
        refunded_at: row.get::<i64>(8).unwrap_or(0),
    })
}

/// The unit an amount in this currency is in.
fn decimals_for(currency: &str) -> u8 {
    match currency.to_ascii_lowercase().as_str() {
        SOL_CURRENCY => SOL_DECIMALS,
        _ => STABLE_DECIMALS,
    }
}

/// The receipt itself: what was bought, what it cost, when it settled, and the
/// two links a buyer might want next. No fee and no seller proceeds — those are
/// the seller's, and this is the buyer's record.
fn body(paid: &Paid, invoice: &str, settled_at: i64) -> String {
    let mut text = format!("{} — your receipt\n\n", paid.shop);
    for item in &paid.items {
        let line = item
            .amount_lamports
            .saturating_mul(u64::from(item.quantity));
        text.push_str(&format!(
            "{} × {} — {}\n",
            item.quantity,
            item.name,
            money(line, paid.decimals, &paid.currency)
        ));
    }
    text.push_str(&format!(
        "\nTotal: {}\n\nPaid {}\n",
        money(paid.amount, paid.decimals, &paid.currency),
        iso_utc(settled_at)
    ));
    if paid.refunded > 0 {
        text.push_str(&format!(
            "Refunded {} on {}\n",
            money(paid.refunded, paid.decimals, &paid.currency),
            iso_utc(paid.refunded_at)
        ));
    }
    text.push_str(&format!("Invoice: {invoice}\n\n"));
    text.push_str(&format!(
        "{}/s/{}\n{}\n\n",
        auth::frontend_base_url(),
        paid.shop_id,
        explorer_link(invoice, &paid.cluster)
    ));
    text.push_str("This is a payment record, not a tax invoice.");
    text
}

/// The same record as [`body`], in the branded layout.
fn html(paid: &Paid, invoice: &str, settled_at: i64) -> String {
    use crate::email::template::{Detail, Layout};

    let lines: Vec<(String, String)> = paid
        .items
        .iter()
        .map(|item| {
            let line = item
                .amount_lamports
                .saturating_mul(u64::from(item.quantity));
            (
                format!("{} × {}", item.quantity, item.name),
                money(line, paid.decimals, &paid.currency),
            )
        })
        .collect();
    let total = money(paid.amount, paid.decimals, &paid.currency);
    let shop_url = format!("{}/s/{}", auth::frontend_base_url(), paid.shop_id);

    let mut details: Vec<(&str, Detail)> = vec![
        ("Paid", Detail::Text(readable_utc(settled_at))),
        ("Invoice", Detail::Code(invoice.to_string())),
    ];
    if paid.refunded > 0 {
        details.push((
            "Refunded",
            Detail::Text(format!(
                "{} on {}",
                money(paid.refunded, paid.decimals, &paid.currency),
                readable_utc(paid.refunded_at)
            )),
        ));
    }
    details.push((
        "On chain",
        Detail::Link(
            "View on Solana Explorer".to_string(),
            explorer_link(invoice, &paid.cluster),
        ),
    ));
    details.push(("Shop", Detail::Link(paid.shop.clone(), shop_url)));

    Layout::new(&format!("{total} paid to {}.", paid.shop))
        .heading(&format!("Your receipt from {}", paid.shop))
        .paragraph("Thanks for your purchase. Here is what you paid for.")
        .items(&lines, "Total", &total)
        .details(&details)
        .divider()
        .note("This is a payment record, not a tax invoice.")
        .footer("You are getting this because you asked for a receipt after paying.")
        .finish()
}

/// An amount with its currency: `12.345678901 SOL`, `12.00 USDC`.
fn money(amount: u64, decimals: u8, currency: &str) -> String {
    format!(
        "{} {}",
        amount_text(amount, decimals),
        currency.to_uppercase()
    )
}

/// The invoice's own page on the cluster explorer.
fn explorer_link(invoice: &str, cluster: &str) -> String {
    let query = match cluster {
        "" | "mainnet" => String::new(),
        other => format!("?cluster={other}"),
    };
    format!("https://explorer.solana.com/address/{invoice}{query}")
}

/// Claims the invoice for this address, sends, and gives the claim back if the
/// send failed. A claim already there means the buyer has this receipt: the
/// request answers success and sends nothing.
pub(crate) async fn claim_and_send<F>(
    db: &libsql::Database,
    invoice: &str,
    email: &str,
    message: crate::email::Email,
    send: F,
) -> ApiResult<()>
where
    F: FnOnce(String, crate::email::Email) -> Result<(), String> + Send + 'static,
{
    if !claim(db, invoice, email).await? {
        return Ok(());
    }
    let to = email.to_string();
    // SMTP is blocking, so it runs off the async runtime — the same shape as
    // the password reset, which also reports success to the caller.
    let delivered = tokio::task::spawn_blocking(move || send(to, message))
        .await
        .unwrap_or_else(|error| Err(format!("email task failed: {error}")));
    match delivered {
        Ok(()) => Ok(()),
        Err(error) => {
            // Free the claim: the buyer can ask again for the same address.
            release(db, invoice, email).await;
            tracing::warn!(%error, "[email] the receipt could not be sent");
            Err(ApiError::BadGateway(
                "We could not send that email. Try again.".to_string(),
            ))
        }
    }
}

/// Whether this address still needs the receipt: `true` when this call wrote the
/// claim, `false` when it was already there.
pub(crate) async fn claim(db: &libsql::Database, invoice: &str, email: &str) -> ApiResult<bool> {
    let connection = db.connect().map_err(auth::internal)?;
    let written = connection
        .execute(
            "INSERT INTO receipt_emails (invoice, email, sent_at) VALUES (?1, ?2, ?3) \
             ON CONFLICT(invoice, email) DO NOTHING",
            (invoice, email, auth::unix_now()),
        )
        .await
        .map_err(auth::internal)?;
    Ok(written == 1)
}

/// Gives a failed send's claim back. Best effort: the row is what stops a
/// duplicate, and a delete that fails means a retry sends nothing rather than
/// the wrong thing.
pub(crate) async fn release(db: &libsql::Database, invoice: &str, email: &str) {
    let Ok(connection) = db.connect() else {
        return;
    };
    let _ = connection
        .execute(
            "DELETE FROM receipt_emails WHERE invoice = ?1 AND email = ?2",
            (invoice, email),
        )
        .await;
}

#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod tests;
