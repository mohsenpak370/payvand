//! The once-per-account record in `faucet_claims`: reserved before sending,
//! recorded with the signature once sent, released if nothing landed.
//!
//! A kids wallet (plan 0035) has no account, so its claim is a row of
//! `kids_faucet_claims`, keyed by the wallet and bounded by a daily cap.

use crate::auth;
use crate::payments::{ApiError, ApiResult};
use crate::AppState;

use super::amounts::{sol_lamports, token_base_units};

pub(super) async fn claimed(state: &AppState, user_id: &str) -> ApiResult<bool> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT 1 FROM faucet_claims WHERE user_id = ?1",
            [user_id.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    Ok(rows.next().await.map_err(auth::internal)?.is_some())
}

/// Claims the slot before sending, so a double tap cannot send twice.
pub(super) async fn reserve(
    state: &AppState,
    user_id: &str,
    wallet: &str,
    cluster: &str,
) -> ApiResult<()> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let inserted = connection
        .execute(
            "INSERT INTO faucet_claims \
             (user_id, wallet, cluster, sol_lamports, token_base_units, signature, claimed_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, '', ?6)",
            (
                user_id.to_string(),
                wallet.to_string(),
                cluster.to_string(),
                sol_lamports() as i64,
                token_base_units() as i64,
                auth::unix_now(),
            ),
        )
        .await;
    match inserted {
        Ok(_) => Ok(()),
        // Only a primary-key clash means "already claimed"; a database that is
        // down or a broken migration is not something to blame on the caller.
        Err(error) if crate::auth::is_unique_violation(&error) => Err(ApiError::Forbidden(
            "This account has already claimed its starter tokens.".into(),
        )),
        Err(error) => {
            let message = error.to_string();
            tracing::error!(%message, "could not reserve a starter-token claim");
            Err(ApiError::Internal(
                "The starter tokens could not be prepared. Try again in a moment.".into(),
            ))
        }
    }
}

pub(super) async fn record(state: &AppState, user_id: &str, signature: &str) -> ApiResult<()> {
    let connection = state.db.connect().map_err(auth::internal)?;
    connection
        .execute(
            "UPDATE faucet_claims SET signature = ?2, claimed_at = ?3 WHERE user_id = ?1",
            (user_id.to_string(), signature.to_string(), auth::unix_now()),
        )
        .await
        .map_err(auth::internal)?;
    Ok(())
}

pub(super) async fn release(state: &AppState, user_id: &str) {
    let Ok(connection) = state.db.connect() else {
        return;
    };
    let _ = connection
        .execute(
            "DELETE FROM faucet_claims WHERE user_id = ?1 AND signature = ''",
            [user_id.to_string()],
        )
        .await;
}

/// Claims a kids wallet's one slot, if today still has one. The cap is counted
/// inside the insert, so claims racing for the last slot cannot both take it.
pub(super) async fn reserve_kids(
    state: &AppState,
    wallet: &str,
    cluster: &str,
    currency: &str,
    daily_cap: u64,
    now: i64,
) -> ApiResult<()> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let (day_start, _) = crate::progress::utc_day_bounds(now);
    let inserted = connection
        .execute(
            "INSERT INTO kids_faucet_claims (wallet, cluster, currency, signature, claimed_at) \
             SELECT ?1, ?2, ?3, '', ?4 \
             WHERE (SELECT COUNT(*) FROM kids_faucet_claims WHERE claimed_at >= ?5) < ?6",
            (
                wallet.to_string(),
                cluster.to_string(),
                currency.to_string(),
                now,
                day_start,
                i64::try_from(daily_cap).unwrap_or(i64::MAX),
            ),
        )
        .await;
    match inserted {
        Ok(0) => {
            tracing::warn!(daily_cap, "the kids faucet reached its daily cap");
            Err(ApiError::KidsDailyLimit)
        }
        Ok(_) => Ok(()),
        // Its own status: the page then remembers that this device had its share.
        Err(error) if auth::is_unique_violation(&error) => Err(ApiError::Conflict(
            "This wallet already has its test money.".into(),
        )),
        Err(error) => Err(auth::internal(error)),
    }
}

pub(super) async fn record_kids(state: &AppState, wallet: &str, signature: &str) -> ApiResult<()> {
    let connection = state.db.connect().map_err(auth::internal)?;
    connection
        .execute(
            "UPDATE kids_faucet_claims SET signature = ?2 WHERE wallet = ?1",
            (wallet.to_string(), signature.to_string()),
        )
        .await
        .map_err(auth::internal)?;
    Ok(())
}

pub(super) async fn release_kids(state: &AppState, wallet: &str) {
    let Ok(connection) = state.db.connect() else {
        return;
    };
    let _ = connection
        .execute(
            "DELETE FROM kids_faucet_claims WHERE wallet = ?1 AND signature = ''",
            [wallet.to_string()],
        )
        .await;
}

#[cfg(test)]
mod tests;
