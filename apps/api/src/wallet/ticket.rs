//! Linking a wallet from inside the wallet's own browser.
//!
//! That browser is a fresh browsing context: it holds none of this app's
//! session, so it cannot call `link` as the account. Instead the signed-in
//! profile issues a one-time ticket and puts it in the link it opens. The page
//! there proves the wallet with the usual sign-in (`sign_in`), and the ticket says
//! which account to attach it to. The ticket is single use and short lived, and
//! is worth nothing without a signature from the wallet.

use axum::extract::{Json, State};
use axum::http::HeaderMap;

use crate::auth;
use crate::payments::{ApiError, ApiResult};

use super::model::{ChallengePurpose, LinkTicketResponse, TicketLinkRequest};
use super::sign_in::consume_sign_in;

/// A ticket is valid for ten minutes and works once.
pub const TICKET_TTL_SECS: i64 = 600;

/// `POST /api/auth/wallet/link-ticket` — a ticket the profile can hand to the
/// wallet's browser.
pub async fn issue_ticket(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<LinkTicketResponse>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();
    let ticket = auth::random_id();

    connection
        .execute(
            "INSERT INTO wallet_link_tickets (ticket, user_id, created_at) \
             VALUES (?1, ?2, ?3)",
            (ticket.clone(), user.id.clone(), now),
        )
        .await
        .map_err(auth::internal)?;

    // Opportunistic cleanup: a ticket past its life can do nothing.
    let _ = connection
        .execute(
            "DELETE FROM wallet_link_tickets WHERE created_at <= ?1",
            [now - TICKET_TTL_SECS],
        )
        .await;

    Ok(Json(LinkTicketResponse {
        ticket,
        expires_at: now + TICKET_TTL_SECS,
    }))
}

/// `POST /api/auth/wallet/link-ticket/complete` — the wallet's signature, sent
/// from the wallet's own browser with no session.
pub async fn link_with_ticket(
    State(state): State<crate::AppState>,
    Json(request): Json<TicketLinkRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();
    let ticket = request.ticket.trim().to_string();

    // Claim the ticket first: one row changed means this caller owns it, so two
    // browsers offering the same ticket cannot both link.
    let claimed = connection
        .execute(
            "UPDATE wallet_link_tickets SET used_at = ?2 \
             WHERE ticket = ?1 AND used_at IS NULL AND created_at > ?3",
            (ticket.clone(), now, now - TICKET_TTL_SECS),
        )
        .await
        .map_err(auth::internal)?;
    if claimed == 0 {
        return Err(ApiError::BadRequest(
            "This link request expired or was already used. Start again from your profile.".into(),
        ));
    }

    let mut rows = connection
        .query(
            "SELECT user_id FROM wallet_link_tickets WHERE ticket = ?1",
            [ticket.as_str()],
        )
        .await
        .map_err(auth::internal)?;
    let user_id: String = rows
        .next()
        .await
        .map_err(auth::internal)?
        .ok_or_else(|| ApiError::Internal("the link ticket vanished".into()))?
        .get(0)
        .map_err(auth::internal)?;
    drop(rows);

    consume_sign_in(
        &connection,
        &request.address,
        ChallengePurpose::Link,
        &request.nonce,
        &request.signature,
    )
    .await?;

    let updated = connection
        .execute(
            "UPDATE users SET wallet = ?1 WHERE id = ?2",
            (request.address.clone(), user_id.clone()),
        )
        .await;
    match updated {
        Ok(0) => return Err(ApiError::Unauthorized),
        Ok(_) => {}
        Err(error) if auth::is_unique_violation(&error) => {
            return Err(ApiError::Conflict(
                "That wallet is already linked to another account.".into(),
            ));
        }
        Err(error) => return Err(auth::internal(error)),
    }

    crate::progress::wallet_linked(&state.db, &user_id).await;

    Ok(Json(serde_json::json!({ "ok": true })))
}
