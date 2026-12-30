//! Plan 0022, Phase 2: a wallet session that outlives the browser it is answered
//! in.
//!
//! iOS opens a wallet's answer in the default browser, never in the installed
//! app, and the two have separate storage. So the app keeps the encryption key
//! and the pending request, and the server keeps only what it cannot use: the
//! digest of a poll token, the digest of an answer key, the sealed answer and a
//! ten-minute clock. The answer arrives on `/wallet/return` in whatever browser
//! the wallet chose, is posted here, and is read once by the app.
//!
//! Nothing here logs the answer or either secret, and no row can be turned back
//! into a wallet: the payload is encrypted to the app's own key.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use sha2::{Digest, Sha256};

use crate::auth;
use crate::payments::{ApiError, ApiResult};

use super::model::{SessionAccepted, SessionAnswerRequest, SessionCreated, SessionPoll};

/// Ten minutes: as long as a wallet keeps a connect request alive.
pub const SESSION_TTL_SECS: i64 = 10 * 60;
/// A connect answer is a few kilobytes of base58; a larger body is not one.
const MAX_ANSWER: usize = 16 * 1024;
/// The header the app polls with. Not `Authorization`: this route has no account.
pub const POLL_HEADER: &str = "x-poll-token";

/// The SHA-256 digest stored in place of a secret, so a database dump cannot be
/// replayed as a live session.
fn digest(secret: &str) -> String {
    let bytes = Sha256::digest(secret.as_bytes());
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// Compares two digests without stopping at the first different byte.
fn same(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.bytes()
        .zip(right.bytes())
        .fold(0u8, |seen, (a, b)| seen | (a ^ b))
        == 0
}

/// `POST /api/wallet/sessions` — the app asks where to bring its answer.
///
/// The three secrets are returned once and stored as digests. A signed-in app
/// ties the session to its account; a connect happens before any account, so an
/// anonymous one is allowed.
pub async fn create(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<SessionCreated>> {
    let user = auth::optional_user(&state.db, &headers).await;
    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();
    let id = auth::random_id();
    let poll_token = auth::random_id();
    let answer_key = auth::random_id();
    let expires_at = now + SESSION_TTL_SECS;

    connection
        .execute(
            "INSERT INTO wallet_sessions \
             (id, poll_hash, answer_hash, user_id, state, answer, created_at, expires_at, answered_at) \
             VALUES (?1, ?2, ?3, ?4, 'pending', NULL, ?5, ?6, NULL)",
            (
                id.clone(),
                digest(&poll_token),
                digest(&answer_key),
                user.map(|account| account.id),
                now,
                expires_at,
            ),
        )
        .await
        .map_err(auth::internal)?;

    // Opportunistic cleanup, as the challenge route does: the sweep is not a job
    // of its own.
    let _ = connection
        .execute("DELETE FROM wallet_sessions WHERE expires_at <= ?1", [now])
        .await;

    Ok(Json(SessionCreated {
        id,
        poll_token,
        answer_key,
        expires_at,
    }))
}

/// `POST /api/wallet/sessions/{id}/answer` — the return page posts what the
/// wallet opened with. The answer key says it is that page, not a guess.
pub async fn answer(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
    Json(body): Json<SessionAnswerRequest>,
) -> ApiResult<Json<SessionAccepted>> {
    if body.answer.len() > MAX_ANSWER {
        return Err(ApiError::BadRequest(
            "that answer is larger than a connect answer".into(),
        ));
    }

    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();

    let (answer_hash, expires_at) = {
        let mut rows = connection
            .query(
                "SELECT answer_hash, expires_at FROM wallet_sessions WHERE id = ?1",
                [id.clone()],
            )
            .await
            .map_err(auth::internal)?;
        let row = rows
            .next()
            .await
            .map_err(auth::internal)?
            .ok_or_else(|| ApiError::NotFound("that wallet session is not here".into()))?;
        (
            row.get::<String>(0).map_err(auth::internal)?,
            row.get::<i64>(1).map_err(auth::internal)?,
        )
    };

    if expires_at <= now {
        let _ = connection
            .execute("DELETE FROM wallet_sessions WHERE id = ?1", [id])
            .await;
        return Err(ApiError::NotFound("that wallet session expired".into()));
    }

    if !same(&digest(&body.key), &answer_hash) {
        // A wrong key is told the same thing as an unknown id: the session's
        // existence is not a caller's business.
        return Err(ApiError::NotFound("that wallet session is not here".into()));
    }

    // The state guard is the claim: two requests racing on one session cannot
    // both store an answer, and an answered one keeps its first answer.
    let stored = connection
        .execute(
            "UPDATE wallet_sessions \
             SET answer = ?1, state = 'answered', answered_at = ?2 \
             WHERE id = ?3 AND state = 'pending'",
            (body.answer, now, id),
        )
        .await
        .map_err(auth::internal)?;
    if stored == 0 {
        return Err(ApiError::Conflict(
            "that wallet session already has its answer".into(),
        ));
    }

    Ok(Json(SessionAccepted { stored: true }))
}

/// `GET /api/wallet/sessions/{id}` — the app reads the answer once and only
/// with the token it kept.
pub async fn poll(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> ApiResult<Json<SessionPoll>> {
    let token = headers
        .get(POLL_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| ApiError::NotFound("that wallet session is not here".into()))?;

    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();

    let (poll_hash, stored_state, answer, expires_at) = {
        let mut rows = connection
            .query(
                "SELECT poll_hash, state, answer, expires_at FROM wallet_sessions WHERE id = ?1",
                [id.clone()],
            )
            .await
            .map_err(auth::internal)?;
        let row = rows
            .next()
            .await
            .map_err(auth::internal)?
            .ok_or_else(|| ApiError::NotFound("that wallet session is not here".into()))?;
        (
            row.get::<String>(0).map_err(auth::internal)?,
            row.get::<String>(1).map_err(auth::internal)?,
            row.get::<Option<String>>(2).map_err(auth::internal)?,
            row.get::<i64>(3).map_err(auth::internal)?,
        )
    };

    if expires_at <= now {
        let _ = connection
            .execute("DELETE FROM wallet_sessions WHERE id = ?1", [id])
            .await;
        return Err(ApiError::NotFound("that wallet session expired".into()));
    }

    if !same(&digest(token), &poll_hash) {
        return Err(ApiError::NotFound("that wallet session is not here".into()));
    }

    match stored_state.as_str() {
        "answered" => {
            let answer = answer.ok_or_else(|| {
                ApiError::Internal("an answered wallet session lost its answer".into())
            })?;
            // One read, and the state guard is the claim: two polls racing on
            // this session cannot both receive the answer. The row stays as
            // `consumed` until it expires, so the loser is told the answer was
            // read rather than told the session never existed.
            let consumed = connection
                .execute(
                    "UPDATE wallet_sessions SET state = 'consumed', answer = NULL \
                     WHERE id = ?1 AND state = 'answered'",
                    [id.clone()],
                )
                .await
                .map_err(auth::internal)?;
            if consumed == 0 {
                return Err(ApiError::Conflict("that answer was already read".into()));
            }
            Ok(Json(SessionPoll {
                state: "answered",
                answer: Some(answer),
            }))
        }
        "consumed" => Err(ApiError::Conflict("that answer was already read".into())),
        _ => Ok(Json(SessionPoll {
            state: "pending",
            answer: None,
        })),
    }
}
