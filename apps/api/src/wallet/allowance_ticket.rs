//! Plan 0030: approving the installed app's allowance from the wallet's own
//! browser.
//!
//! The installed iPhone app keeps its session key, and no wallet answer can come
//! back to it. But `open_budget` / `open_token_budget` take the session key as a
//! plain account, not a signer, so the wallet can approve the app's key from
//! anywhere: the app asks for a ticket naming that key, the wallet's browser
//! reads it and signs the usual allowance transaction, and the app sees the key
//! on chain when the person comes back.
//!
//! A ticket is not a secret that moves money: the wallet's signature approves
//! the transaction. It binds the request to an account, so the page signs only
//! with that account's linked wallet. Without it, anyone could hand out a link
//! naming their own key and have a victim fund a pot that key can spend.
//!
//! What the ticket cannot stop is someone holding this account's login: they
//! can name their own key too. So the ticket keeps the wallet linked when it
//! was issued, and the approve page and the app both show the key, for the
//! person to match before signing.
//!
//! Single use, ten minutes, like a link ticket. No `RETURNING` on the shared
//! Turso connection: a checked `UPDATE`, then a `SELECT`.

use std::str::FromStr;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use solana_pubkey::Pubkey;

use crate::auth;
use crate::payments::{ApiError, ApiResult};

use super::model::{AllowanceTicket, AllowanceTicketRequest, LinkTicketResponse};

/// As long as a link ticket: time to open the wallet and approve.
pub const ALLOWANCE_TICKET_TTL_SECS: i64 = 600;

/// No allowance is anywhere near this, in any currency; a larger one is a typo.
const MAX_LIMIT: f64 = 1_000_000_000.0;

const CURRENCIES: &[&str] = &["sol", "usdc", "eurc"];
const INTENTS: &[&str] = &["save", "refill", "rotate"];

const GONE: &str = "This approval expired or was already used. Start again from the Payvand app.";

fn check(request: &AllowanceTicketRequest) -> ApiResult<()> {
    if Pubkey::from_str(request.session_key.trim()).is_err() {
        return Err(ApiError::BadRequest(
            "session_key must be a Solana address".into(),
        ));
    }
    if !CURRENCIES.contains(&request.currency.as_str()) {
        return Err(ApiError::BadRequest(
            "currency must be sol, usdc or eurc".into(),
        ));
    }
    if !INTENTS.contains(&request.intent.as_str()) {
        return Err(ApiError::BadRequest(
            "intent must be save, refill or rotate".into(),
        ));
    }
    if !request.limit.is_finite() || request.limit <= 0.0 || request.limit > MAX_LIMIT {
        return Err(ApiError::BadRequest(
            "limit must be a positive amount".into(),
        ));
    }
    Ok(())
}

/// `POST /api/wallet/allowance-tickets` — the signed-in app names its session
/// key and the allowance it wants approved.
pub async fn issue(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Json(request): Json<AllowanceTicketRequest>,
) -> ApiResult<Json<LinkTicketResponse>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let Some(wallet) = user.wallet else {
        return Err(ApiError::BadRequest(
            "Link a wallet before setting an allowance.".into(),
        ));
    };
    check(&request)?;

    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();
    let ticket = auth::random_id();
    connection
        .execute(
            "INSERT INTO allowance_tickets \
             (ticket, user_id, session_key, wallet, currency, monthly_limit, intent, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            libsql::params![
                ticket.clone(),
                user.id,
                request.session_key.trim().to_string(),
                wallet,
                request.currency,
                request.limit,
                request.intent,
                now
            ],
        )
        .await
        .map_err(auth::internal)?;

    // Opportunistic cleanup: a ticket past its life can do nothing.
    let _ = connection
        .execute(
            "DELETE FROM allowance_tickets WHERE created_at <= ?1",
            [now - ALLOWANCE_TICKET_TTL_SECS],
        )
        .await;

    Ok(Json(LinkTicketResponse {
        ticket,
        expires_at: now + ALLOWANCE_TICKET_TTL_SECS,
    }))
}

/// `GET /api/wallet/allowance-tickets/{ticket}` — the wallet's browser, with no
/// session, reads what to approve and which wallet must sign it.
pub async fn read(
    State(state): State<crate::AppState>,
    Path(ticket): Path<String>,
) -> ApiResult<Json<AllowanceTicket>> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();
    let mut rows = connection
        .query(
            "SELECT t.session_key, t.currency, t.monthly_limit, t.intent, t.created_at, t.wallet \
             FROM allowance_tickets t JOIN users u ON u.id = t.user_id \
             WHERE t.ticket = ?1 AND t.used_at IS NULL AND t.created_at > ?2 \
             AND u.wallet = t.wallet",
            libsql::params![ticket.trim().to_string(), now - ALLOWANCE_TICKET_TTL_SECS],
        )
        .await
        .map_err(auth::internal)?;
    let row = rows
        .next()
        .await
        .map_err(auth::internal)?
        .ok_or_else(|| ApiError::NotFound(GONE.into()))?;

    // The wallet linked when the ticket was issued, and still linked now: one
    // unlinked or swapped for another since has nobody to sign for, so the
    // query above finds no row.
    let wallet: String = row.get(5).map_err(auth::internal)?;
    let created_at: i64 = row.get(4).map_err(auth::internal)?;

    Ok(Json(AllowanceTicket {
        session_key: row.get(0).map_err(auth::internal)?,
        currency: row.get(1).map_err(auth::internal)?,
        limit: row.get(2).map_err(auth::internal)?,
        intent: row.get(3).map_err(auth::internal)?,
        wallet,
        expires_at: created_at + ALLOWANCE_TICKET_TTL_SECS,
    }))
}

/// `POST /api/wallet/allowance-tickets/{ticket}/done` — the page has the
/// wallet's signature, so the ticket cannot be shown again. Whether the
/// allowance exists is the chain's to say; the app reads it there.
pub async fn done(
    State(state): State<crate::AppState>,
    Path(ticket): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();
    let claimed = connection
        .execute(
            "UPDATE allowance_tickets SET used_at = ?2 \
             WHERE ticket = ?1 AND used_at IS NULL AND created_at > ?3",
            libsql::params![
                ticket.trim().to_string(),
                now,
                now - ALLOWANCE_TICKET_TTL_SECS
            ],
        )
        .await
        .map_err(auth::internal)?;
    if claimed == 0 {
        return Err(ApiError::NotFound(GONE.into()));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}
