//! Pausing whoever keeps causing the relayer losses.
//!
//! The one thing a relayer-signed settle can cost is the fee of a transaction
//! that was signed, sent and then failed on chain (`store.rs`). The dry run
//! refuses a settle that would fail when it is prepared, so a failure means the
//! buyer changed something between signing and sending — which a person does
//! by accident now and then, and an attacker does on purpose. The pause is
//! aimed at whoever caused the failures, never at everyone:
//!
//! - **Not signed in:** keyed by the caller's address (hashed). Three failed
//!   settles within an hour pause relayer-paid payments from that address for
//!   an hour. Signing in or creating an account lifts it, because an account's
//!   own limit applies from then on.
//! - **Signed in:** keyed by the account. Five failed settles within an hour
//!   pause the account's payments for 30 minutes; every further pause within 30
//!   days doubles (30 min, 1 h, 2 h, … up to a day). Thirty days without one and
//!   the account starts over.
//!
//! Failures that already triggered a pause are not counted again for the next
//! one. Only resolved failures count here: a settle whose outcome is not known
//! yet never pauses anyone. See `docs/payment-costs.md`, "Limits".

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::auth;
use crate::payments::{ApiError, ApiResult};
use crate::AppState;

const HOUR: i64 = 60 * 60;
/// The window failures are counted over, for both kinds of caller.
pub(super) const WINDOW_SECS: i64 = HOUR;
/// Failures that pause a caller who is not signed in, and for how long.
pub(super) const ANONYMOUS_FAILURES: i64 = 3;
pub(super) const ANONYMOUS_PAUSE_SECS: i64 = HOUR;
/// Failures that pause an account, and its first pause.
pub(super) const ACCOUNT_FAILURES: i64 = 5;
pub(super) const ACCOUNT_FIRST_PAUSE_SECS: i64 = 30 * 60;
/// The longest an account's pause grows to.
pub(super) const MAX_PAUSE_SECS: i64 = 24 * HOUR;
/// How long an account must go without a pause for its strikes to be forgotten.
pub(super) const STRIKES_FORGOTTEN_AFTER_SECS: i64 = 30 * 24 * HOUR;

/// Who a pause is for, which decides what the page tells them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    /// Not signed in: signing in lifts it.
    Anonymous,
    /// An account: it lasts until `until`.
    Account,
}

/// A pause in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pause {
    pub who: Who,
    /// Unix seconds.
    pub until: i64,
}

impl Pause {
    /// Seconds left, never less than zero: what a 429's `Retry-After` says.
    pub(super) fn retry_after(&self) -> u64 {
        (self.until - auth::unix_now()).max(0) as u64
    }
}

/// The key an anonymous caller is counted under: the address hashed, so the
/// table never holds one.
pub(super) fn caller_key(address: &str) -> String {
    let digest = Sha256::digest(format!("payvand-sponsor:{address}").as_bytes());
    let hex: String = digest
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("ip:{hex}")
}

fn user_key(user_id: &str) -> String {
    format!("user:{user_id}")
}

/// An account's pause for its `strikes`-th block: 30 minutes, doubling, at most
/// a day.
pub(super) fn account_pause_secs(strikes: i64) -> i64 {
    let doublings = (strikes.max(1) - 1).min(16) as u32;
    (ACCOUNT_FIRST_PAUSE_SECS << doublings).min(MAX_PAUSE_SECS)
}

/// The strike a new block is: one more than the last, unless the last was long
/// enough ago to be forgotten.
pub(super) fn next_strikes(strikes: i64, last_strike_at: i64, now: i64) -> i64 {
    if strikes <= 0 || now - last_strike_at > STRIKES_FORGOTTEN_AFTER_SECS {
        1
    } else {
        strikes + 1
    }
}

struct Block {
    until: i64,
    strikes: i64,
    last_strike_at: i64,
}

async fn read_block(state: &AppState, key: &str) -> ApiResult<Option<Block>> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT blocked_until, strikes, last_strike_at FROM sponsor_blocks WHERE key = ?1",
            [key],
        )
        .await
        .map_err(auth::internal)?;
    Ok(match rows.next().await.map_err(auth::internal)? {
        Some(row) => Some(Block {
            until: row.get(0).map_err(auth::internal)?,
            strikes: row.get(1).map_err(auth::internal)?,
            last_strike_at: row.get(2).map_err(auth::internal)?,
        }),
        None => None,
    })
}

/// The pause in force for this caller, if any. A signed-in caller is judged by
/// their account alone — which is what lets an account lift an address's pause.
pub(super) async fn current_pause(
    state: &AppState,
    user_id: Option<&str>,
    caller: &str,
) -> ApiResult<Option<Pause>> {
    let (key, who) = match user_id {
        Some(id) => (user_key(id), Who::Account),
        None => (caller.to_owned(), Who::Anonymous),
    };
    let now = auth::unix_now();
    Ok(read_block(state, &key)
        .await?
        .filter(|block| block.until > now)
        .map(|block| Pause {
            who,
            until: block.until,
        }))
}

/// Called when a signed settle has just been resolved as failed: pauses its
/// account, or its address when it was started without one, once the failures
/// in the window reach the limit. Returns the pause it set, if any.
pub(super) async fn after_failure(
    state: &AppState,
    user_id: Option<&str>,
    caller: Option<&str>,
) -> ApiResult<Option<Pause>> {
    let now = auth::unix_now();
    let (key, who, filter, value) = match (user_id, caller) {
        (Some(id), _) => (user_key(id), Who::Account, "user_id = ?1", id.to_owned()),
        (None, Some(caller)) => (
            caller.to_owned(),
            Who::Anonymous,
            "user_id IS NULL AND caller = ?1",
            caller.to_owned(),
        ),
        // A settle with neither (signed before callers were recorded) has
        // nobody to pause.
        (None, None) => return Ok(None),
    };
    let existing = read_block(state, &key).await?;
    // Failures that already paused this caller do not pause them again.
    let since = (now - WINDOW_SECS).max(existing.as_ref().map_or(0, |block| block.until));
    let connection = state.db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            &format!(
                "SELECT COUNT(*) FROM sponsored_settlements \
                 WHERE {filter} AND outcome = 'failed' AND created_at > ?2"
            ),
            (value, since),
        )
        .await
        .map_err(auth::internal)?;
    let failures: i64 = match rows.next().await.map_err(auth::internal)? {
        Some(row) => row.get(0).map_err(auth::internal)?,
        None => 0,
    };
    let threshold = match who {
        Who::Anonymous => ANONYMOUS_FAILURES,
        Who::Account => ACCOUNT_FAILURES,
    };
    if failures < threshold {
        return Ok(None);
    }

    let (strikes, last_strike_at) = existing
        .as_ref()
        .map_or((0, 0), |block| (block.strikes, block.last_strike_at));
    let strikes = next_strikes(strikes, last_strike_at, now);
    let until = now
        + match who {
            Who::Anonymous => ANONYMOUS_PAUSE_SECS,
            Who::Account => account_pause_secs(strikes),
        };
    connection
        .execute(
            "INSERT INTO sponsor_blocks (key, blocked_until, strikes, last_strike_at) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT(key) DO UPDATE SET blocked_until = excluded.blocked_until, \
                strikes = excluded.strikes, last_strike_at = excluded.last_strike_at",
            (key.clone(), until, strikes, now),
        )
        .await
        .map_err(auth::internal)?;
    tracing::warn!(%key, failures, strikes, until, "relayer-paid payments paused");
    Ok(Some(Pause { who, until }))
}

/// The 429 a paused caller gets: the sentence in the message, and the same
/// wait in `Retry-After`, so a wallet backs off by the number instead of
/// parsing the sentence.
pub(super) fn paused(pause: &Pause) -> ApiError {
    ApiError::TooManyRequests {
        message: explanation(pause),
        retry_after: Some(pause.retry_after()),
    }
}

/// What the API tells a paused caller, in English: the page shows its own
/// translation from `GET /api/sponsor`, and this is what a Solana Pay wallet or
/// a direct caller reads.
pub(super) fn explanation(pause: &Pause) -> String {
    let minutes = pause.retry_after().div_ceil(60);
    match pause.who {
        Who::Anonymous => format!(
            "Payments from this connection are paused for {minutes} more minutes. Several payments started here in the last hour were signed and then failed on the Solana network, and each failure costs Payvand a network fee it cannot get back. Sign in or create a free Payvand account to keep paying now."
        ),
        Who::Account => format!(
            "Payments from your account are paused for {minutes} more minutes. Several payments you started in the last hour were signed and then failed on the Solana network, and each failure costs Payvand a network fee it cannot get back. If it keeps happening, the pause gets longer."
        ),
    }
}

#[cfg(test)]
mod tests;
