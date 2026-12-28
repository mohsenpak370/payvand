//! The ledger and badge store: idempotent awards, badge recalculation and the
//! read behind `GET /api/me/progress`.

use std::collections::HashMap;

use serde::Serialize;

use crate::auth::{self, internal};
use crate::payments::{ApiError, ApiResult};

use super::rules::{self, BadgeRule, EventKind, Level};

/// One award to try to record.
#[derive(Debug, Clone, Copy)]
pub struct Award<'a> {
    pub user_id: &'a str,
    pub kind: EventKind,
    pub source_key: &'a str,
    pub created_at: i64,
}

/// What an `award` call did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AwardOutcome {
    /// The event was written and gave this many points.
    Awarded(i64),
    /// The same user, kind and source key already had an event; nothing changed.
    Duplicate,
    /// The kind's daily limit was already used: the event was written without
    /// points, so it still counts toward a badge.
    OverDailyLimit,
}

/// The XP, level and badges of one account.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ProgressResponse {
    pub xp: i64,
    pub level: ProgressLevel,
    pub badges: Vec<BadgeProgress>,
}

/// The current level and the next one, when there is one.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ProgressLevel {
    pub number: i64,
    pub key: &'static str,
    pub min_xp: i64,
    pub next: Option<Level>,
}

/// One badge with its state and progress toward its target.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct BadgeProgress {
    pub key: &'static str,
    pub earned: bool,
    pub awarded_at: Option<i64>,
    pub progress: i64,
    pub target: i64,
}

/// Records one event if it is new, then brings the account's badges up to date.
/// Past the daily limit an event gives no points; it is kept all the same, so
/// "receive 100 sales" counts sales and not rewarded sales. The event and the
/// badges change in one transaction, so either both commit or neither does.
pub async fn award(db: &libsql::Database, award: Award<'_>) -> ApiResult<AwardOutcome> {
    let source_key = award.source_key.trim();
    if source_key.is_empty() || award.user_id.trim().is_empty() {
        return Err(ApiError::Internal(
            "a progress event needs an account and a source key".into(),
        ));
    }
    let award = Award {
        source_key,
        ..award
    };
    let connection = db.connect().map_err(internal)?;
    let transaction = connection.transaction().await.map_err(internal)?;
    let outcome = match award_in(&transaction, award).await {
        Ok(outcome) => outcome,
        Err(error) => {
            let _ = transaction.rollback().await;
            return Err(error);
        }
    };
    transaction.commit().await.map_err(internal)?;
    Ok(outcome)
}

async fn award_in(connection: &libsql::Connection, award: Award<'_>) -> ApiResult<AwardOutcome> {
    let inserted = connection
        .execute(
            "INSERT INTO progress_events (id, user_id, kind, source_key, points, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT(user_id, kind, source_key) DO NOTHING",
            libsql::params![
                auth::random_id(),
                award.user_id.to_string(),
                award.kind.as_str(),
                award.source_key.to_string(),
                award.kind.points(),
                award.created_at,
            ],
        )
        .await
        .map_err(internal)?;
    if inserted == 0 {
        return Ok(AwardOutcome::Duplicate);
    }
    let mut outcome = AwardOutcome::Awarded(award.kind.points());
    if let Some(limit) = award.kind.daily_limit() {
        let (start, end) = rules::utc_day_bounds(award.created_at);
        let count = daily_count_in(connection, award.user_id, award.kind, start, end).await?;
        if count > limit {
            connection
                .execute(
                    "UPDATE progress_events SET points = 0 \
                     WHERE user_id = ?1 AND kind = ?2 AND source_key = ?3",
                    libsql::params![
                        award.user_id.to_string(),
                        award.kind.as_str(),
                        award.source_key.to_string()
                    ],
                )
                .await
                .map_err(internal)?;
            outcome = AwardOutcome::OverDailyLimit;
        }
    }
    recalculate_badges_in(connection, award.user_id, award.created_at).await?;
    Ok(outcome)
}

/// Whether the account already has an event of this kind.
pub(super) async fn has_event(
    db: &libsql::Database,
    user_id: &str,
    kind: EventKind,
) -> ApiResult<bool> {
    let connection = db.connect().map_err(internal)?;
    let mut rows = connection
        .query(
            "SELECT 1 FROM progress_events WHERE user_id = ?1 AND kind = ?2 LIMIT 1",
            libsql::params![user_id.to_string(), kind.as_str()],
        )
        .await
        .map_err(internal)?;
    Ok(rows.next().await.map_err(internal)?.is_some())
}

/// Rewarded events of one kind in the UTC day `[start, end)`.
async fn daily_count_in(
    connection: &libsql::Connection,
    user_id: &str,
    kind: EventKind,
    start: i64,
    end: i64,
) -> ApiResult<i64> {
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM progress_events \
             WHERE user_id = ?1 AND kind = ?2 AND points > 0 \
               AND created_at >= ?3 AND created_at < ?4",
            libsql::params![user_id.to_string(), kind.as_str(), start, end],
        )
        .await
        .map_err(internal)?;
    match rows.next().await.map_err(internal)? {
        Some(row) => row.get(0).map_err(internal),
        None => Ok(0),
    }
}

/// When the account was created, from `users.created_at`.
async fn account_created_at_in(
    connection: &libsql::Connection,
    user_id: &str,
) -> ApiResult<Option<i64>> {
    let mut rows = connection
        .query(
            "SELECT created_at FROM users WHERE id = ?1",
            libsql::params![user_id.to_string()],
        )
        .await
        .map_err(internal)?;
    match rows.next().await.map_err(internal)? {
        Some(row) => Ok(Some(row.get(0).map_err(internal)?)),
        None => Ok(None),
    }
}

/// How many events of each kind the account has.
async fn event_counts_in(
    connection: &libsql::Connection,
    user_id: &str,
) -> ApiResult<HashMap<String, i64>> {
    let mut rows = connection
        .query(
            "SELECT kind, COUNT(*) FROM progress_events WHERE user_id = ?1 GROUP BY kind",
            libsql::params![user_id.to_string()],
        )
        .await
        .map_err(internal)?;
    let mut counts = HashMap::new();
    while let Some(row) = rows.next().await.map_err(internal)? {
        let kind: String = row.get(0).map_err(internal)?;
        let count: i64 = row.get(1).map_err(internal)?;
        counts.insert(kind, count);
    }
    Ok(counts)
}

/// Brings `user_badges` in line with the ledger: inserts every badge that now
/// qualifies (keeping the date of one already earned), and removes one that
/// no longer does. Progress never drops below zero.
async fn recalculate_badges_in(
    connection: &libsql::Connection,
    user_id: &str,
    awarded_at: i64,
) -> ApiResult<()> {
    let counts = event_counts_in(connection, user_id).await?;
    let joined_at = account_created_at_in(connection, user_id).await?;
    for badge in rules::BADGES {
        let (earned, badge_time) = match badge.rule {
            BadgeRule::Events { kind, target } => {
                let count = counts.get(kind.as_str()).copied().unwrap_or(0).max(0);
                (count >= target, awarded_at)
            }
            BadgeRule::JoinedBefore(until) => (
                joined_at.is_some_and(|created_at| created_at < until),
                joined_at.unwrap_or(awarded_at),
            ),
        };
        if earned {
            insert_badge_in(connection, user_id, badge.key, badge_time).await?;
        } else {
            connection
                .execute(
                    "DELETE FROM user_badges WHERE user_id = ?1 AND badge_key = ?2",
                    libsql::params![user_id.to_string(), badge.key.to_string()],
                )
                .await
                .map_err(internal)?;
        }
    }
    Ok(())
}

/// Inserts one earned badge, keeping the date an existing row already has.
async fn insert_badge_in(
    connection: &libsql::Connection,
    user_id: &str,
    badge_key: &str,
    awarded_at: i64,
) -> ApiResult<()> {
    connection
        .execute(
            "INSERT INTO user_badges (user_id, badge_key, awarded_at) \
             VALUES (?1, ?2, ?3) \
             ON CONFLICT(user_id, badge_key) DO NOTHING",
            libsql::params![user_id.to_string(), badge_key.to_string(), awarded_at],
        )
        .await
        .map_err(internal)?;
    Ok(())
}

/// Makes sure the rows for badges earned by account age exist. These badges
/// need no progress event, so a read or a backfill has to write them.
pub(super) async fn ensure_joined_badges_in(
    connection: &libsql::Connection,
    user_id: &str,
    created_at: i64,
) -> ApiResult<()> {
    for badge in rules::BADGES {
        if let BadgeRule::JoinedBefore(until) = badge.rule {
            if created_at < until {
                insert_badge_in(connection, user_id, badge.key, created_at).await?;
            }
        }
    }
    Ok(())
}

/// Reads one account's XP, level and badges. The answer holds only aggregate
/// values: no wallet address, email or payment amount.
pub async fn read(db: &libsql::Database, user_id: &str) -> ApiResult<ProgressResponse> {
    let connection = db.connect().map_err(internal)?;
    let xp = total_xp_in(&connection, user_id).await?;
    let counts = event_counts_in(&connection, user_id).await?;
    let joined_at = account_created_at_in(&connection, user_id).await?;
    if let Some(created_at) = joined_at {
        ensure_joined_badges_in(&connection, user_id, created_at).await?;
    }
    let awarded = awarded_badges_in(&connection, user_id).await?;
    let level = rules::level_for_xp(xp);
    let badges = rules::BADGES
        .iter()
        .map(|badge| {
            let (earned, progress) = match badge.rule {
                BadgeRule::Events { kind, target } => {
                    let count = counts.get(kind.as_str()).copied().unwrap_or(0).max(0);
                    (count >= target, count.min(target))
                }
                BadgeRule::JoinedBefore(until) => {
                    let earned = joined_at.is_some_and(|created_at| created_at < until);
                    (earned, i64::from(earned))
                }
            };
            BadgeProgress {
                key: badge.key,
                earned,
                awarded_at: if earned {
                    awarded.get(badge.key).copied()
                } else {
                    None
                },
                progress,
                target: badge.target(),
            }
        })
        .collect();
    Ok(ProgressResponse {
        xp,
        level: ProgressLevel {
            number: level.number,
            key: level.key,
            min_xp: level.min_xp,
            next: rules::next_level(level),
        },
        badges,
    })
}

async fn total_xp_in(connection: &libsql::Connection, user_id: &str) -> ApiResult<i64> {
    let mut rows = connection
        .query(
            "SELECT COALESCE(SUM(points), 0) FROM progress_events WHERE user_id = ?1",
            libsql::params![user_id.to_string()],
        )
        .await
        .map_err(internal)?;
    match rows.next().await.map_err(internal)? {
        Some(row) => row.get(0).map_err(internal),
        None => Ok(0),
    }
}

async fn awarded_badges_in(
    connection: &libsql::Connection,
    user_id: &str,
) -> ApiResult<HashMap<String, i64>> {
    let mut rows = connection
        .query(
            "SELECT badge_key, awarded_at FROM user_badges WHERE user_id = ?1",
            libsql::params![user_id.to_string()],
        )
        .await
        .map_err(internal)?;
    let mut badges = HashMap::new();
    while let Some(row) = rows.next().await.map_err(internal)? {
        let key: String = row.get(0).map_err(internal)?;
        let awarded_at: i64 = row.get(1).map_err(internal)?;
        badges.insert(key, awarded_at);
    }
    Ok(badges)
}
