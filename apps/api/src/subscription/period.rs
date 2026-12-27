//! The account's paid period, the grace window after it, and the gate shop
//! actions go through.

use crate::auth;
use crate::payments::ApiResult;

#[cfg(test)]
use super::pricing::PERIOD_SECS;

/// New shop changes and payments stop this long after the paid period ends.
pub const GRACE_SECS: i64 = 7 * 24 * 60 * 60;

/// Where an account stands relative to its paid period and the grace window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShopAccess {
    /// The paid period has not ended.
    Active,
    /// The paid period ended, but the grace window has not.
    Grace,
    /// The grace window has ended.
    Expired,
    /// No period was ever paid.
    NotSubscribed,
}

impl ShopAccess {
    /// Whether new shop changes and payments are allowed.
    pub fn allows_shops(self) -> bool {
        matches!(self, ShopAccess::Active | ShopAccess::Grace)
    }

    /// Whether a paid period has ended, with or without grace left.
    pub fn is_expired(self) -> bool {
        matches!(self, ShopAccess::Grace | ShopAccess::Expired)
    }
}

/// The standing implied by an account's latest expiry.
pub(super) fn access_at(expires_at: i64, now: i64) -> ShopAccess {
    if expires_at <= 0 {
        ShopAccess::NotSubscribed
    } else if expires_at > now {
        ShopAccess::Active
    } else if now < expires_at.saturating_add(GRACE_SECS) {
        ShopAccess::Grace
    } else {
        ShopAccess::Expired
    }
}

/// When the grace window closes; 0 when no period was ever paid.
pub(super) fn grace_until(expires_at: i64) -> i64 {
    if expires_at > 0 {
        expires_at.saturating_add(GRACE_SECS)
    } else {
        0
    }
}

pub(super) async fn latest(
    state: &crate::AppState,
    user_id: &str,
) -> ApiResult<(bool, i64, Option<String>, Option<u64>)> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let mut rows = connection
        .query(
            "SELECT currency, amount, expires_at FROM subscriptions \
             WHERE user_id = ?1 ORDER BY expires_at DESC LIMIT 1",
            [user_id.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    match rows.next().await.map_err(auth::internal)? {
        Some(row) => {
            let currency: String = row.get(0).map_err(auth::internal)?;
            let amount: i64 = row.get(1).map_err(auth::internal)?;
            let expires_at: i64 = row.get(2).map_err(auth::internal)?;
            Ok((
                expires_at > auth::unix_now(),
                expires_at,
                Some(currency),
                u64::try_from(amount).ok(),
            ))
        }
        None => Ok((false, 0, None, None)),
    }
}

/// The account's standing, including the grace window after expiry.
pub async fn shop_access(state: &crate::AppState, user_id: &str) -> ApiResult<ShopAccess> {
    let (_, expires_at, _, _) = latest(state, user_id).await?;
    Ok(access_at(expires_at, auth::unix_now()))
}

/// Mutations a lapsed subscription refuses once the grace window has closed.
pub async fn require_shop_access(state: &crate::AppState, user_id: &str) -> ApiResult<()> {
    match shop_access(state, user_id).await? {
        ShopAccess::Active | ShopAccess::Grace => Ok(()),
        ShopAccess::Expired => Err(crate::payments::ApiError::Forbidden(
            "Your shops subscription has expired. Renew it to create or edit shops, products and payments. Existing shop pages and shared payment links still work."
                .into(),
        )),
        ShopAccess::NotSubscribed => Err(crate::payments::ApiError::Forbidden(
            "The shops feature needs an active subscription (€1.70 for 30 days).".into(),
        )),
    }
}

/// Grants one paid period, for the suites that need a subscribed seller without
/// a cluster to settle against.
#[cfg(test)]
pub(crate) async fn activate_for_tests(db: &libsql::Database, user_id: &str) {
    let connection = db.connect().expect("connection");
    connection
        .execute(
            "INSERT INTO subscriptions \
             (id, user_id, currency, amount, payment_id, paid_at, expires_at) \
             VALUES (?1, ?2, 'eurc', 1700000, ?3, ?4, ?5)",
            (
                auth::random_id(),
                user_id.to_string(),
                auth::random_id(),
                auth::unix_now(),
                auth::unix_now() + PERIOD_SECS,
            ),
        )
        .await
        .expect("grant subscription");
}

/// Moves an account's latest period to a chosen expiry, for the grace tests.
#[cfg(test)]
pub(crate) async fn set_expiry_for_tests(db: &libsql::Database, user_id: &str, expires_at: i64) {
    let connection = db.connect().expect("connection");
    connection
        .execute(
            "UPDATE subscriptions SET expires_at = ?1 WHERE user_id = ?2",
            (expires_at, user_id.to_string()),
        )
        .await
        .expect("move subscription expiry");
}

#[cfg(test)]
mod tests;
