//! Web Push when a shop invoice settles.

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

/// The facts a notice needs, or `None` when this settlement is not a fresh shop
/// payment that should alert.
#[derive(Debug, Clone)]
pub struct NoticeFacts {
    pub invoice: String,
    pub endpoint: String,
    pub user_id: String,
    pub shop_id: String,
    pub shop_name: String,
    pub amount: u64,
    pub currency: String,
    pub settled_at: i64,
}

/// Reads `invoice_meta` for one invoice and returns the notice facts, or `None`.
pub async fn payment_notice_facts(
    db: &libsql::Database,
    invoice: &str,
    endpoint: &str,
) -> Option<NoticeFacts> {
    if !notices_enabled() {
        return None;
    }
    if !vapid_configured() {
        return None;
    }

    let connection = db.connect().ok()?;
    let mut rows = connection
        .query(
            "SELECT shop_id, seller_user, name, currency, amount, settled_at \
             FROM invoice_meta WHERE id = ?1 AND endpoint = ?2",
            (invoice.to_string(), endpoint.to_string()),
        )
        .await
        .ok()?;
    let row = rows.next().await.ok()??;

    let shop_id: Option<String> = row.get(0).ok();
    let seller_user: Option<String> = row.get(1).ok();
    let name: String = row.get(2).unwrap_or_default();
    let currency: String = row.get(3).unwrap_or_default();
    let amount: i64 = row.get(4).unwrap_or(0);
    let settled_at: i64 = row.get(5).unwrap_or(0);

    let shop_id = shop_id.unwrap_or_default();
    let seller_user = seller_user.unwrap_or_default();
    if shop_id.trim().is_empty() || seller_user.trim().is_empty() {
        return None;
    }
    if settled_at == 0 {
        return None;
    }
    let now = auth::unix_now();
    if (now - settled_at).abs() > FRESHNESS_SECS {
        return None;
    }

    // Recipient must have at least one subscription.
    let count = async {
        let connection = db.connect().ok()?;
        let mut rows = connection
            .query(
                "SELECT COUNT(*) FROM push_subscriptions WHERE user_id = ?1",
                [seller_user.clone()],
            )
            .await
            .ok()?;
        let row = rows.next().await.ok()??;
        let count: i64 = row.get(0).ok()?;
        Some(count)
    }
    .await
    .unwrap_or(0);
    if count == 0 {
        return None;
    }

    Some(NoticeFacts {
        invoice: invoice.to_string(),
        endpoint: endpoint.to_string(),
        user_id: seller_user,
        shop_id,
        shop_name: name,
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

/// Copy for the notice, all five locales.
pub fn payment_copy(locale: &str, shop_name: &str, amount_str: &str) -> (String, String) {
    let title = match locale {
        "de" => "Zahlung erhalten".to_string(),
        "es" => "Pago recibido".to_string(),
        "fa" => "پرداخت دریافت شد".to_string(),
        "fr" => "Paiement reçu".to_string(),
        _ => "Payment received".to_string(),
    };
    let body = format!("{shop_name} · {amount_str}");
    (title, body)
}

/// Builds the JSON payload string for a payment notice.
pub fn payment_payload(title: &str, body: &str, shop_id: &str, invoice: &str) -> String {
    json!({
        "title": title,
        "body": body,
        "url": format!("/shops/{shop_id}"),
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
        Box::pin(async move { push::notify_account(db, user_id, payload).await })
    }
}

/// Claims and sends a payment notice. Returns whether a send happened.
pub async fn notify_payment(
    db: &libsql::Database,
    receipt_invoice: &str,
    endpoint: &str,
    notifier: &dyn Notifier,
) {
    if !notices_enabled() || !vapid_configured() {
        return;
    }

    let facts = match payment_notice_facts(db, receipt_invoice, endpoint).await {
        Some(f) => f,
        None => return,
    };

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
    let (title, body) = payment_copy(&locale, &facts.shop_name, &amount_str);
    let payload = payment_payload(&title, &body, &facts.shop_id, &facts.invoice);

    // Send with timeout.
    let send_result =
        tokio::time::timeout(SEND_TIMEOUT, notifier.notify(db, &facts.user_id, &payload)).await;

    let (sent, expired, failed, error) = match send_result {
        Ok(outcome) => (outcome.sent, outcome.expired, outcome.failed, None),
        Err(_) => (0, 0, 0, Some("timeout".to_string())),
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
