//! The record in `badge_nfts`: reserved before sending, marked claimed once the
//! token is on chain, released when nothing landed.

use crate::auth::{self, internal};
use crate::payments::ApiResult;

/// How long a reserved claim is left alone. A transaction can land for about 90
/// seconds after it was signed, so an older one either has or never will.
pub(super) const IN_FLIGHT_SECS: i64 = 120;

/// Which badge of which account, where.
#[derive(Debug, Clone, Copy)]
pub(super) struct Claim<'a> {
    pub user_id: &'a str,
    pub badge: &'a str,
    pub cluster: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reservation {
    /// This request may mint: nobody has, or an earlier try was never answered.
    Granted,
    /// Another request is minting it now.
    InFlight,
    /// Minted already, at this address.
    Claimed(String),
}

pub(super) async fn reserve(
    db: &libsql::Database,
    claim: Claim<'_>,
    wallet: &str,
    mint: &str,
    now: i64,
) -> ApiResult<Reservation> {
    let connection = db.connect().map_err(internal)?;
    let inserted = connection
        .execute(
            "INSERT INTO badge_nfts (user_id, badge_key, cluster, wallet, mint, reserved_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT(user_id, badge_key, cluster) DO NOTHING",
            libsql::params![claim.user_id, claim.badge, claim.cluster, wallet, mint, now],
        )
        .await
        .map_err(internal)?;
    if inserted > 0 {
        return Ok(Reservation::Granted);
    }
    // One statement decides who takes over a stale claim.
    let taken = connection
        .execute(
            "UPDATE badge_nfts SET wallet = ?4, mint = ?5, reserved_at = ?6 \
             WHERE user_id = ?1 AND badge_key = ?2 AND cluster = ?3 \
               AND claimed_at IS NULL AND reserved_at <= ?7",
            libsql::params![
                claim.user_id,
                claim.badge,
                claim.cluster,
                wallet,
                mint,
                now,
                now - IN_FLIGHT_SECS
            ],
        )
        .await
        .map_err(internal)?;
    if taken > 0 {
        return Ok(Reservation::Granted);
    }
    let claimed = claimed(db, claim.user_id, claim.cluster).await?;
    Ok(claimed
        .into_iter()
        .find(|(badge, _)| badge == claim.badge)
        .map_or(Reservation::InFlight, |(_, mint)| {
            Reservation::Claimed(mint)
        }))
}

pub(super) async fn confirm(db: &libsql::Database, claim: Claim<'_>) -> ApiResult<()> {
    let connection = db.connect().map_err(internal)?;
    connection
        .execute(
            "UPDATE badge_nfts SET claimed_at = ?4 \
             WHERE user_id = ?1 AND badge_key = ?2 AND cluster = ?3",
            libsql::params![claim.user_id, claim.badge, claim.cluster, auth::unix_now()],
        )
        .await
        .map_err(internal)?;
    Ok(())
}

pub(super) async fn release(db: &libsql::Database, claim: Claim<'_>) -> ApiResult<()> {
    let connection = db.connect().map_err(internal)?;
    connection
        .execute(
            "DELETE FROM badge_nfts \
             WHERE user_id = ?1 AND badge_key = ?2 AND cluster = ?3 AND claimed_at IS NULL",
            libsql::params![claim.user_id, claim.badge, claim.cluster],
        )
        .await
        .map_err(internal)?;
    Ok(())
}

/// How many NFTs were minted or are being minted since `since`, for everyone.
pub(super) async fn minted_since(
    db: &libsql::Database,
    cluster: &str,
    since: i64,
) -> ApiResult<i64> {
    let connection = db.connect().map_err(internal)?;
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM badge_nfts WHERE cluster = ?1 AND reserved_at > ?2",
            libsql::params![cluster, since],
        )
        .await
        .map_err(internal)?;
    match rows.next().await.map_err(internal)? {
        Some(row) => row.get(0).map_err(internal),
        None => Ok(0),
    }
}

/// The badges this account has an NFT of, each with its mint address.
pub(super) async fn claimed(
    db: &libsql::Database,
    user_id: &str,
    cluster: &str,
) -> ApiResult<Vec<(String, String)>> {
    let connection = db.connect().map_err(internal)?;
    let mut rows = connection
        .query(
            "SELECT badge_key, mint FROM badge_nfts \
             WHERE user_id = ?1 AND cluster = ?2 AND claimed_at IS NOT NULL",
            libsql::params![user_id, cluster],
        )
        .await
        .map_err(internal)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next().await.map_err(internal)? {
        found.push((row.get(0).map_err(internal)?, row.get(1).map_err(internal)?));
    }
    Ok(found)
}
