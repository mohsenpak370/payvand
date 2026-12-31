//! Web Push when one of a seller's invoices settles, on a shop or not.
//!
//! The notice rides the status read that first sees the settlement: whoever is
//! watching the invoice (usually the buyer's checkout) is what makes the API
//! notice it, so the seller hears about it with their own app closed.

use std::time::Duration;

use serde_json::json;

use crate::auth;
use crate::push::{self, NoticeOutcome};

/// Freshness window: a settlement older than this does not notify.
pub const FRESHNESS_SECS: i64 = 300;

/// How long the send may take before the status read gives up on it.
const SEND_TIMEOUT: Duration = Duration::from_secs(3);

/// Kill switch: `PUSH_PAYMENT_NOTICES=off` disables all notices.
pub fn notices_enabled() -> bool {
    match std::env::var("PUSH_PAYMENT_NOTICES") {
        Ok(value) => !value.trim().eq_ignore_ascii_case("off"),
        Err(_) => true,
    }
}

/// VAPID configured: both keys and a subject present.
pub fn vapid_configured() -> bool {
    env_value("VAPID_PUBLIC_KEY").is_some()
        && env_value("VAPID_PRIVATE_KEY").is_some()
        && env_value("VAPID_SUBJECT").is_some()
}

fn env_value(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The facts a notice needs, or `None` when this settlement should not alert.
#[derive(Debug, Clone)]
pub struct NoticeFacts {
    pub invoice: String,
    pub endpoint: String,
    pub user_id: String,
    /// The shop the payment was made on, when it was; empty otherwise.
    pub shop_id: String,
    /// What the notice names the payment by: the shop's name, else the
    /// invoice's own, else nothing.
    pub label: String,
    pub amount: u64,
    pub currency: String,
    pub settled_at: i64,
}

/// Reads `invoice_meta` for one invoice and returns the notice facts, or `None`.
///
/// `settled_at` is the settlement's own time, from the receipt the caller just
/// resolved: `invoice_meta` records the offer, not the payment. A reusable
/// code's invoice keeps its seller account and shop on the code's row, so both
/// are read from there when the invoice's own are missing.
pub async fn payment_notice_facts(
    db: &libsql::Database,
    invoice: &str,
    endpoint: &str,
    settled_at: i64,
) -> Option<NoticeFacts> {
    notice_facts(db, invoice, endpoint, settled_at).await
}

async fn notice_facts(
    db: &libsql::Database,
    invoice: &str,
    endpoint: &str,
    settled_at: i64,
) -> Option<NoticeFacts> {
    if settled_at <= 0 || (auth::unix_now() - settled_at).abs() > FRESHNESS_SECS {
        return None;
    }

    let connection = db.connect().ok()?;
    let mut rows = connection
        .query(
            "SELECT COALESCE(m.seller_user, r.seller_user), \
                    COALESCE(m.shop_id, r.shop_id), s.name, \
                    CASE WHEN m.name <> '' THEN m.name ELSE COALESCE(r.name, '') END, \
                    m.currency, m.amount \
             FROM invoice_meta m \
             LEFT JOIN reusable_links r ON m.reusable_id <> '' AND r.id = m.reusable_id \
             LEFT JOIN shops s ON s.id = COALESCE(m.shop_id, r.shop_id) \
             WHERE m.id = ?1 AND m.endpoint = ?2",
            (invoice.to_string(), endpoint.to_string()),
        )
        .await
        .ok()?;
    let row = rows.next().await.ok()??;

    let user_id: String = row.get::<Option<String>>(0).ok().flatten()?;
    if user_id.trim().is_empty() {
        return None;
    }
    let shop_id: String = row
        .get::<Option<String>>(1)
        .ok()
        .flatten()
        .unwrap_or_default();
    let shop_name: String = row
        .get::<Option<String>>(2)
        .ok()
        .flatten()
        .unwrap_or_default();
    let invoice_name: String = row.get(3).unwrap_or_default();
    let currency: String = row.get(4).unwrap_or_default();
    let amount: i64 = row.get(5).unwrap_or(0);

    let label = if shop_name.trim().is_empty() {
        invoice_name.trim().to_string()
    } else {
        shop_name.trim().to_string()
    };
    Some(NoticeFacts {
        invoice: invoice.to_string(),
        endpoint: endpoint.to_string(),
        user_id,
        shop_id,
        label,
        amount: amount.max(0) as u64,
        currency,
        settled_at,
    })
}

/// Formats an amount in base units into a human string with currency.
pub fn format_amount(amount: u64, currency: &str) -> String {
    let currency_lower = currency.to_lowercase();
    let decimals = match currency_lower.as_str() {
        "sol" => 9usize,
        "usdc" | "eurc" => 6usize,
        _ => 9usize,
    };
    let factor = 10u64.pow(decimals as u32);
    let whole = amount / factor;
    let cents = (amount * 100) / factor % 100;
    let symbol = currency.to_uppercase();
    format!("{whole}.{cents:02} {symbol}")
}

/// Copy for the notice, all seven locales.
pub fn payment_copy(locale: &str, label: &str, amount_str: &str) -> (String, String) {
    let title = match locale {
        "de" => "Zahlung erhalten".to_string(),
        "es" => "Pago recibido".to_string(),
        "fa" => "پرداخت دریافت شد".to_string(),
        "fr" => "Paiement reçu".to_string(),
        "ja" => "支払いを受け取りました".to_string(),
        "ko" => "결제를 받았습니다".to_string(),
        _ => "Payment received".to_string(),
    };
    let body = if label.is_empty() {
        amount_str.to_string()
    } else {
        format!("{label} · {amount_str}")
    };
    (title, body)
}

/// Builds the JSON payload string for a payment notice. A shop's payment opens
/// that shop's page; any other opens the profile, where the seller's payment
/// history is.
pub fn payment_payload(title: &str, body: &str, shop_id: &str, invoice: &str) -> String {
    let url = if shop_id.is_empty() {
        "/profile".to_string()
    } else {
        format!("/shops/{shop_id}")
    };
    json!({
        "title": title,
        "body": body,
        "url": url,
        "tag": format!("payvand-payment-{invoice}"),
    })
    .to_string()
}

/// Notifier seam for tests.
pub trait Notifier: Send + Sync {
    fn notify<'a>(
        &'a self,
        db: &'a libsql::Database,
        user_id: &'a str,
        payload: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = NoticeOutcome> + Send + 'a>>;
}

/// Real notifier using push::notify_account.
pub struct RealNotifier;

impl Notifier for RealNotifier {
    fn notify<'a>(
        &'a self,
        db: &'a libsql::Database,
        user_id: &'a str,
        payload: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = NoticeOutcome> + Send + 'a>> {
        Box::pin(async move {
            if !notices_enabled() || !vapid_configured() {
                return NoticeOutcome::default();
            }
            push::notify_account(db, user_id, payload).await
        })
    }
}

/// Claims and sends a payment notice, at most once per invoice.
pub async fn notify_payment(
    db: &libsql::Database,
    receipt_invoice: &str,
    endpoint: &str,
    settled_at: i64,
    notifier: &dyn Notifier,
) {
    let Some(facts) = payment_notice_facts(db, receipt_invoice, endpoint, settled_at).await else {
        return;
    };
    send_notice(db, facts, notifier).await;
}

async fn send_notice(db: &libsql::Database, facts: NoticeFacts, notifier: &dyn Notifier) {
    // Claim the row.
    let now = auth::unix_now();
    let connection = match db.connect() {
        Ok(c) => c,
        Err(_) => return,
    };
    let affected = connection
        .execute(
            "INSERT INTO push_payment_notices \
             (invoice, endpoint, user_id, shop_id, amount, currency, claimed_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(invoice, endpoint) DO NOTHING",
            (
                facts.invoice.clone(),
                facts.endpoint.clone(),
                facts.user_id.clone(),
                facts.shop_id.clone(),
                facts.amount as i64,
                facts.currency.clone(),
                now,
            ),
        )
        .await
        .unwrap_or(0);
    if affected == 0 {
        return;
    }

    let amount_str = format_amount(facts.amount, &facts.currency);
    let locale = locale_for_user(db, &facts.user_id).await;
    let (title, body) = payment_copy(&locale, &facts.label, &amount_str);
    let payload = payment_payload(&title, &body, &facts.shop_id, &facts.invoice);
    let url = if facts.shop_id.is_empty() {
        "/profile".to_string()
    } else {
        format!("/shops/{}", facts.shop_id)
    };
    // Mirror the notice inside the app even when the seller has no device
    // subscribed or push is turned off.
    let _ = crate::notifications::record(
        db,
        &facts.user_id,
        crate::notifications::KIND_PAYMENT,
        &title,
        &body,
        &url,
    )
    .await;

    // Only call the push sender when the account has a subscribed device.
    let (sent, expired, failed, error) = if has_subscription(db, &facts.user_id).await {
        let send_result =
            tokio::time::timeout(SEND_TIMEOUT, notifier.notify(db, &facts.user_id, &payload)).await;
        match send_result {
            Ok(outcome) => (outcome.sent, outcome.expired, outcome.failed, None),
            Err(_) => (0, 0, 0, Some("timeout".to_string())),
        }
    } else {
        (0, 0, 0, None)
    };

    // Update the row.
    let _ = connection
        .execute(
            "UPDATE push_payment_notices SET sent_at = ?1, devices = ?2, error = ?3 \
             WHERE invoice = ?4 AND endpoint = ?5",
            (
                auth::unix_now(),
                (sent + expired) as i64,
                error,
                facts.invoice.clone(),
                facts.endpoint.clone(),
            ),
        )
        .await;

    let _ = (sent, expired, failed);
}

async fn has_subscription(db: &libsql::Database, user_id: &str) -> bool {
    let Ok(connection) = db.connect() else {
        return false;
    };
    let Ok(mut rows) = connection
        .query(
            "SELECT 1 FROM push_subscriptions WHERE user_id = ?1 LIMIT 1",
            [user_id.to_string()],
        )
        .await
    else {
        return false;
    };
    matches!(rows.next().await, Ok(Some(_)))
}

async fn locale_for_user(db: &libsql::Database, user_id: &str) -> String {
    if let Ok(conn) = db.connect() {
        if let Ok(mut rows) = conn
            .query(
                "SELECT locale FROM push_subscriptions WHERE user_id = ?1 LIMIT 1",
                [user_id.to_string()],
            )
            .await
        {
            if let Ok(Some(row)) = rows.next().await {
                if let Ok(loc) = row.get::<String>(0) {
                    return loc;
                }
            }
        }
    }
    "en".to_string()
}

#[cfg(test)]
mod tests;
