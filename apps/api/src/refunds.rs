//! Refunds of settled shop payments (plan 0023).
//!
//! A refund moves money as a plain wallet transfer from the seller's wallet back
//! to the wallet that paid: Payvand never holds it and the relayer is not part of
//! it. The route records a refund only after it reads the confirmed transfer on
//! chain and finds the right amount, in the right coin, from the seller to the
//! buyer. The sum of an invoice's refunds never passes what the buyer paid.
//!
//! The history marks a fully refunded payment `refunded`; a partial refund keeps
//! the payment settled and carries `refunded_amount`, which is what lets a seller
//! refund the rest from the same modal.

use axum::extract::{Json, Path, State};
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;
use std::collections::HashMap;

use crate::auth;
use crate::payments::{self, ApiError, ApiResult, PaymentStatus};
use crate::spl;

/// How long a refund note may be. It is the seller's own reminder, not a chat.
const MAX_NOTE_LEN: usize = 200;

#[derive(Debug, Deserialize)]
pub struct RefundRequest {
    /// The invoice address the buyer paid.
    pub invoice: String,
    /// How much to return, in the paid currency's base units.
    pub amount: u64,
    /// The signature of the transfer the seller's wallet sent.
    pub signature: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Serialize)]
pub struct RefundResponse {
    pub id: String,
    pub invoice: String,
    /// The amount this call recorded.
    pub amount: u64,
    pub currency: String,
    /// Everything refunded on this invoice now.
    pub refunded: u64,
    /// What is still left to refund.
    pub remaining: u64,
    pub signature: String,
    pub refunded_at_unix: i64,
}

/// What the history and the receipt show about an invoice's refunds.
#[derive(Debug, Clone, Default)]
pub(crate) struct RefundSummary {
    pub amount: u64,
    pub refunded_at_unix: i64,
}

struct InvoiceRow {
    seller: String,
    cluster: String,
    endpoint: String,
    currency: String,
}

struct Paid {
    seller: String,
    buyer: String,
    currency: String,
    mint: String,
    amount: u64,
}

struct RefundInput<'a> {
    invoice: &'a str,
    endpoint: &'a str,
    shop_id: &'a str,
    user_id: &'a str,
    paid: &'a Paid,
    amount: u64,
    signature: &'a str,
    note: &'a str,
}

/// `POST /api/shops/{id}/refunds`: record a refund the seller's wallet sent.
///
/// Only the shop's owning account can call it, and only with the wallet the
/// invoice was paid to. The amount is checked against what is left before the
/// cluster is asked, and the transfer is checked on chain before anything is
/// recorded.
pub async fn refund(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Json(request): Json<RefundRequest>,
) -> ApiResult<Json<RefundResponse>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let shop_id = crate::shops::require_own_shop(&state.db, &user.id, Some(&shop_id))
        .await?
        .ok_or_else(|| ApiError::BadRequest("That shop no longer exists.".into()))?;
    let wallet = user.wallet.clone().ok_or_else(|| {
        ApiError::BadRequest("Link your wallet on the profile page first.".into())
    })?;
    let invoice = payments::parse_pubkey(request.invoice.trim(), "invoice")?;
    let invoice_text = invoice.to_string();
    let signature = request.signature.trim().to_string();
    if signature.parse::<solana_signature::Signature>().is_err() {
        return Err(ApiError::BadRequest(
            "The refund transaction signature is not valid.".into(),
        ));
    }
    let note = request.note.trim().to_string();
    if note.chars().count() > MAX_NOTE_LEN {
        return Err(ApiError::BadRequest(format!(
            "The refund note can be at most {MAX_NOTE_LEN} characters."
        )));
    }

    let row = read_invoice(&state.db, &invoice_text, &user.id, &shop_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("We could not find that payment on this shop.".into()))?;
    ensure_wallet(&row.seller, &wallet)?;
    let cluster = if row.cluster.trim().is_empty() {
        payments::default_cluster()
    } else {
        row.cluster.clone()
    };
    let endpoint = if row.endpoint.trim().is_empty() {
        payments::resolve_endpoint(None, &cluster)?
    } else {
        row.endpoint.clone()
    };

    let paid = paid_settlement(&state.db, &endpoint, &cluster, invoice, &row).await?;
    ensure_wallet(&paid.seller, &wallet)?;
    let refunded = sum_refunded(&state.db, &invoice_text, &endpoint).await?;
    let remaining = paid.amount.saturating_sub(refunded);
    validate_amount(request.amount, remaining)?;
    if signature_used(&state.db, &signature).await? {
        return Err(ApiError::Conflict(
            "That refund transaction was already recorded.".into(),
        ));
    }

    let seller_key = payments::parse_pubkey(&paid.seller, "seller")?;
    let buyer_key = payments::parse_pubkey(&paid.buyer, "buyer")?;
    let mint_key =
        if paid.mint.trim().is_empty() {
            None
        } else {
            Some(payments::parse_pubkey(&paid.mint, "mint").map_err(|_| {
                ApiError::Internal("The payment's mint is not a valid address.".into())
            })?)
        };
    verify_on_chain(
        &cluster,
        &endpoint,
        &signature,
        &seller_key,
        &buyer_key,
        &paid.currency,
        mint_key,
        request.amount,
    )
    .await?;

    record_refund(
        &state.db,
        RefundInput {
            invoice: &invoice_text,
            endpoint: &endpoint,
            shop_id: &shop_id,
            user_id: &user.id,
            paid: &paid,
            amount: request.amount,
            signature: &signature,
            note: &note,
        },
    )
    .await
}

/// The invoice's own row, when it is this shop's and this account's.
///
/// The shop condition mirrors `payments::db::invoices::shop`: an invoice carries
/// its shop, and a reusable code's lookup belongs to the shop its code is filed
/// under. Another account's invoice answers the same as none.
async fn read_invoice(
    db: &libsql::Database,
    invoice: &str,
    user_id: &str,
    shop_id: &str,
) -> ApiResult<Option<InvoiceRow>> {
    let connection = db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT m.seller, m.cluster, m.endpoint, m.currency \
             FROM invoice_meta m \
             WHERE m.id = ?1 AND m.seller_user = ?2 \
               AND (m.shop_id = ?3 OR (m.shop_id IS NULL AND m.reusable_id <> '' AND \
                   m.reusable_id IN (SELECT id FROM reusable_links \
                                     WHERE shop_id = ?3 AND seller_user = ?2)))",
            libsql::params![
                invoice.to_string(),
                user_id.to_string(),
                shop_id.to_string()
            ],
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Ok(None);
    };
    Ok(Some(InvoiceRow {
        seller: row.get::<String>(0).unwrap_or_default(),
        cluster: row.get::<String>(1).unwrap_or_default(),
        endpoint: row.get::<String>(2).unwrap_or_default(),
        currency: row.get::<String>(3).unwrap_or_default(),
    }))
}

/// Refuses a refund from a wallet that is not the one the invoice names.
fn ensure_wallet(seller: &str, wallet: &str) -> ApiResult<()> {
    if seller != wallet {
        return Err(ApiError::Forbidden(
            "Only the shop's linked wallet can refund its payments.".into(),
        ));
    }
    Ok(())
}

/// The settled payment behind an invoice: from the settlement row history wrote,
/// or read from the cluster when this instance has not seen it yet.
async fn paid_settlement(
    db: &libsql::Database,
    endpoint: &str,
    cluster: &str,
    invoice: Pubkey,
    row: &InvoiceRow,
) -> ApiResult<Paid> {
    let invoice_text = invoice.to_string();
    let connection = db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT seller, payer, mint, amount FROM settled_payments \
             WHERE invoice = ?1 AND endpoint = ?2",
            libsql::params![invoice_text, endpoint.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    if let Some(found) = rows.next().await.map_err(auth::internal)? {
        drop(rows);
        let seller: String = found.get(0).unwrap_or_default();
        let buyer: String = found.get(1).unwrap_or_default();
        let mint: String = found.get(2).unwrap_or_default();
        let amount = found.get::<i64>(3).unwrap_or(0).max(0) as u64;
        if amount == 0 || buyer.is_empty() || seller.is_empty() {
            return Err(ApiError::Conflict(
                "This payment has not settled yet.".into(),
            ));
        }
        let currency = if row.currency.is_empty() {
            currency_for_mint(&mint, cluster)
        } else {
            row.currency.clone()
        };
        return Ok(Paid {
            seller,
            buyer,
            currency,
            mint,
            amount,
        });
    }
    drop(rows);
    drop(connection);

    let record = payments::fetch_payment_at(endpoint, cluster, invoice, db).await?;
    ensure_settled(record.status)?;
    let buyer = record
        .settled_by
        .clone()
        .filter(|payer| !payer.is_empty())
        .ok_or_else(|| {
            ApiError::Conflict("This payment's settlement has not been read yet. Try again.".into())
        })?;
    let option = record.options.first().ok_or_else(|| {
        ApiError::Conflict("This payment's settlement has not been read yet. Try again.".into())
    })?;
    if option.amount == 0 || record.seller.is_empty() {
        return Err(ApiError::Conflict(
            "This payment's settlement has not been read yet. Try again.".into(),
        ));
    }
    Ok(Paid {
        seller: record.seller.clone(),
        buyer,
        currency: option.currency.clone(),
        mint: option.mint.clone(),
        amount: option.amount,
    })
}

/// Only a settled payment can be refunded; an unpaid or expired invoice is a
/// conflict, not a bad request.
fn ensure_settled(status: PaymentStatus) -> ApiResult<()> {
    if status == PaymentStatus::Settled {
        Ok(())
    } else {
        Err(ApiError::Conflict(
            "Only a settled payment can be refunded.".into(),
        ))
    }
}

/// The coin a mint names on this cluster, or SOL when the mint is empty or
/// unknown.
fn currency_for_mint(mint: &str, cluster: &str) -> String {
    if mint.trim().is_empty() {
        return payments::SOL_CURRENCY.to_string();
    }
    let parsed = payments::parse_pubkey(mint, "mint").ok();
    parsed
        .as_ref()
        .and_then(|key| payments::currency_for_mint(key, cluster))
        .unwrap_or(payments::SOL_CURRENCY)
        .to_string()
}

/// Zero is not a refund, and more than what is left is refused before the
/// cluster is asked.
fn validate_amount(amount: u64, remaining: u64) -> ApiResult<()> {
    if amount == 0 {
        return Err(ApiError::BadRequest(
            "The refund amount must be more than zero.".into(),
        ));
    }
    if amount > remaining {
        return Err(ApiError::BadRequest(
            "The refund is larger than what is left to refund.".into(),
        ));
    }
    Ok(())
}

async fn sum_refunded(db: &libsql::Database, invoice: &str, endpoint: &str) -> ApiResult<u64> {
    let connection = db.connect().map_err(auth::internal)?;
    sum_refunded_in(&connection, invoice, endpoint).await
}

async fn sum_refunded_in(
    connection: &libsql::Connection,
    invoice: &str,
    endpoint: &str,
) -> ApiResult<u64> {
    let mut rows = connection
        .query(
            "SELECT COALESCE(SUM(amount), 0) FROM refunds \
             WHERE invoice = ?1 AND endpoint = ?2",
            libsql::params![invoice.to_string(), endpoint.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    match rows.next().await.map_err(auth::internal)? {
        Some(row) => Ok(row.get::<i64>(0).unwrap_or(0).max(0) as u64),
        None => Ok(0),
    }
}

async fn signature_used(db: &libsql::Database, signature: &str) -> ApiResult<bool> {
    let connection = db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT 1 FROM refunds WHERE signature = ?1 LIMIT 1",
            libsql::params![signature.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    Ok(rows.next().await.map_err(auth::internal)?.is_some())
}

/// Records the refund in one transaction: the remaining amount is read again
/// next to the insert, so two requests cannot both spend the same last part of
/// an invoice.
async fn record_refund(
    db: &libsql::Database,
    input: RefundInput<'_>,
) -> ApiResult<Json<RefundResponse>> {
    let connection = db.connect().map_err(auth::internal)?;
    let transaction = connection.transaction().await.map_err(auth::internal)?;
    let refunded = match sum_refunded_in(&transaction, input.invoice, input.endpoint).await {
        Ok(value) => value,
        Err(error) => {
            let _ = transaction.rollback().await;
            return Err(error);
        }
    };
    let remaining = input.paid.amount.saturating_sub(refunded);
    if let Err(error) = validate_amount(input.amount, remaining) {
        let _ = transaction.rollback().await;
        return Err(error);
    }
    let id = auth::random_id();
    let now = auth::unix_now();
    let inserted = transaction
        .execute(
            "INSERT INTO refunds \
                (id, invoice, endpoint, seller, buyer, currency, mint, amount, \
                 signature, note, user_id, shop_id, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            libsql::params![
                id.clone(),
                input.invoice.to_string(),
                input.endpoint.to_string(),
                input.paid.seller.clone(),
                input.paid.buyer.clone(),
                input.paid.currency.clone(),
                input.paid.mint.clone(),
                input.amount as i64,
                input.signature.to_string(),
                input.note.to_string(),
                input.user_id.to_string(),
                input.shop_id.to_string(),
                now,
            ],
        )
        .await;
    if let Err(error) = inserted {
        let _ = transaction.rollback().await;
        if error.to_string().to_lowercase().contains("unique") {
            return Err(ApiError::Conflict(
                "That refund transaction was already recorded.".into(),
            ));
        }
        return Err(auth::internal(error));
    }
    transaction.commit().await.map_err(auth::internal)?;
    crate::progress::refund_issued(db, input.user_id, input.invoice, now).await;
    let refunded = refunded.saturating_add(input.amount);
    Ok(Json(RefundResponse {
        id,
        invoice: input.invoice.to_string(),
        amount: input.amount,
        currency: input.paid.currency.clone(),
        refunded,
        remaining: input.paid.amount.saturating_sub(refunded),
        signature: input.signature.to_string(),
        refunded_at_unix: now,
    }))
}

/// Refunds for many invoices at once, for the history rows' `refunded_amount`
/// and `refunded` status. A read that fails leaves the rows unmarked rather than
/// failing the whole history.
pub(crate) async fn refunds_by_invoice(
    db: &libsql::Database,
    invoices: &[String],
) -> HashMap<String, RefundSummary> {
    let mut found = HashMap::new();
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
                "SELECT invoice, COALESCE(SUM(amount), 0), COALESCE(MAX(created_at), 0) \
                 FROM refunds WHERE invoice IN ({placeholders}) GROUP BY invoice"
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
        let amount = row.get::<i64>(1).unwrap_or(0).max(0) as u64;
        let refunded_at_unix = row.get::<i64>(2).unwrap_or(0);
        found.insert(
            invoice,
            RefundSummary {
                amount,
                refunded_at_unix,
            },
        );
    }
    found
}

/// The cluster answer for one signature, or `None` when it has no such
/// transaction.
async fn fetch_transaction(
    cluster: &str,
    endpoint: &str,
    signature: &str,
) -> ApiResult<Option<serde_json::Value>> {
    payments::get_transaction(cluster, endpoint, signature)
        .await
        .map_err(|_| ApiError::Internal("The cluster did not answer. Try again.".into()))
}

/// Checks that the signature is a confirmed transfer of `amount` from the
/// seller to the buyer, in the paid currency.
#[allow(clippy::too_many_arguments)]
async fn verify_on_chain(
    cluster: &str,
    endpoint: &str,
    signature: &str,
    seller: &Pubkey,
    buyer: &Pubkey,
    currency: &str,
    mint: Option<Pubkey>,
    amount: u64,
) -> ApiResult<()> {
    let transaction = fetch_transaction(cluster, endpoint, signature)
        .await?
        .ok_or_else(|| {
            ApiError::BadRequest("We could not find that refund transaction on chain.".into())
        })?;
    if !transfer_refund_matches(&transaction, seller, buyer, currency, mint, amount) {
        return Err(ApiError::BadRequest(
            "That transaction is not a confirmed refund of this payment.".into(),
        ));
    }
    Ok(())
}

/// Whether a `getTransaction` (jsonParsed) answer is a confirmed transfer of
/// exactly `amount` from the seller to the buyer: a system transfer for SOL, or
/// an SPL token transfer between their associated token accounts for a stable.
pub(crate) fn transfer_refund_matches(
    transaction: &serde_json::Value,
    seller: &Pubkey,
    buyer: &Pubkey,
    currency: &str,
    mint: Option<Pubkey>,
    amount: u64,
) -> bool {
    if amount == 0
        || !transaction
            .pointer("/meta/err")
            .is_some_and(serde_json::Value::is_null)
    {
        return false;
    }
    let Some(instructions) = transaction
        .pointer("/transaction/message/instructions")
        .and_then(serde_json::Value::as_array)
    else {
        return false;
    };
    let seller_text = seller.to_string();
    let buyer_text = buyer.to_string();
    let mut total: u64 = 0;

    if currency.eq_ignore_ascii_case("sol") {
        for instruction in instructions {
            let Some(parsed) = instruction.get("parsed") else {
                continue;
            };
            if parsed.get("type").and_then(serde_json::Value::as_str) != Some("transfer") {
                continue;
            }
            let program = instruction
                .get("program")
                .and_then(serde_json::Value::as_str);
            let program_id = instruction
                .get("programId")
                .and_then(serde_json::Value::as_str);
            let is_system = program == Some("system") || program_id == Some(spl::SYSTEM_PROGRAM);
            if !is_system {
                continue;
            }
            let Some(info) = parsed.get("info") else {
                continue;
            };
            if info.get("source").and_then(serde_json::Value::as_str) != Some(seller_text.as_str())
                || info.get("destination").and_then(serde_json::Value::as_str)
                    != Some(buyer_text.as_str())
            {
                continue;
            }
            if let Some(lamports) = info.get("lamports").and_then(json_amount) {
                total = total.saturating_add(lamports);
            }
        }
        return total == amount;
    }

    let Some(mint) = mint else {
        return false;
    };
    let source = spl::ata_for(seller, &mint).to_string();
    let destination = spl::ata_for(buyer, &mint).to_string();
    let mint_text = mint.to_string();
    for instruction in instructions {
        let Some(parsed) = instruction.get("parsed") else {
            continue;
        };
        let kind = parsed.get("type").and_then(serde_json::Value::as_str);
        if !matches!(kind, Some("transfer" | "transferChecked")) {
            continue;
        }
        let program = instruction
            .get("program")
            .and_then(serde_json::Value::as_str);
        let program_id = instruction
            .get("programId")
            .and_then(serde_json::Value::as_str);
        let is_token = program == Some("spl-token") || program_id == Some(spl::TOKEN_PROGRAM);
        if !is_token {
            continue;
        }
        let Some(info) = parsed.get("info") else {
            continue;
        };
        if info.get("source").and_then(serde_json::Value::as_str) != Some(source.as_str())
            || info.get("destination").and_then(serde_json::Value::as_str)
                != Some(destination.as_str())
        {
            continue;
        }
        if let Some(ix_mint) = info.get("mint").and_then(serde_json::Value::as_str) {
            if ix_mint != mint_text {
                continue;
            }
        }
        let units = info
            .get("amount")
            .and_then(json_amount)
            .or_else(|| info.pointer("/tokenAmount/amount").and_then(json_amount));
        if let Some(units) = units {
            total = total.saturating_add(units);
        }
    }
    total == amount
}

/// A JSON-RPC amount, which comes as a number in one encoding and a decimal
/// string in another.
fn json_amount(value: &serde_json::Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

#[cfg(test)]
mod tests;
