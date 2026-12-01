//! The funnel the database can prove, per UTC day.
//!
//! PostHog sees the stages a browser can report — the menu opening, the wallet
//! prompt, a refusal — and it sees none of them for a buyer whose ad-blocker
//! swallowed the script. This reads the three stages the API itself records, so
//! a funnel that looks empty can be checked against the rows: invoices created,
//! settles prepared, settlements recorded, and how the prepared ones ended.
//!
//! Read-only by design (`plans/0012-observability-and-rent-preflight.md`, D13):
//! no table, no migration, no write. Its blind spots are named in the response,
//! because a missing column read as a zero is the one way this card could lie.

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};

use super::require_admin;
use crate::auth;
use crate::payments::{ApiError, ApiResult};

/// The longest range this answers: a quarter, which is already more than the
/// admin page shows at once.
const MAX_DAYS: i64 = 90;

/// What the client may ask for, both ends optional and inclusive.
#[derive(Deserialize)]
pub struct FunnelQuery {
    from: Option<String>,
    to: Option<String>,
}

/// One UTC day of the stages the rows can prove.
#[derive(Serialize, Default, Clone)]
pub struct FunnelDay {
    pub day: String,
    /// Every invoice created, and how many of them came from a shop.
    pub invoices: i64,
    pub shop_invoices: i64,
    /// Every settle prepared that day, whatever became of it — so `settled`
    /// over `prepared` is the conversion, not a success rate of successes.
    pub prepared: i64,
    /// Settlements recorded, which is what the payment pages read.
    pub settled: i64,
    /// Prepared settles that landed failing, or expired unsent.
    pub failed: i64,
    pub expired: i64,
}

#[derive(Serialize)]
pub struct Funnel {
    pub from: String,
    pub to: String,
    pub days: Vec<FunnelDay>,
    /// The stages this view cannot see, stated rather than left as a zero.
    pub blind_spots: Vec<&'static str>,
}

/// The range a request asks for, as inclusive UTC day starts.
fn range(from: Option<&str>, to: Option<&str>) -> ApiResult<(i64, i64)> {
    let today = day_index(std::time::SystemTime::now());
    let to = match to {
        Some(raw) => crate::format::day_start(raw)
            .ok_or_else(|| ApiError::BadRequest("`to` is not a date (YYYY-MM-DD).".into()))?,
        None => today,
    };
    let from = match from {
        Some(raw) => crate::format::day_start(raw)
            .ok_or_else(|| ApiError::BadRequest("`from` is not a date (YYYY-MM-DD).".into()))?,
        None => to - 6 * 86_400,
    };
    if from > to {
        return Err(ApiError::BadRequest("`from` is after `to`.".to_string()));
    }
    if (to - from) / 86_400 >= MAX_DAYS {
        return Err(ApiError::BadRequest(format!(
            "Ask for at most {MAX_DAYS} days."
        )));
    }
    Ok((from, to))
}

/// The UTC day start `now` falls in.
fn day_index(now: std::time::SystemTime) -> i64 {
    let seconds = now
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0);
    seconds - seconds.rem_euclid(86_400)
}

/// Every day in the range, seeded at zero so an empty day is a zero and not a gap.
fn empty_days(from: i64, to: i64) -> Vec<FunnelDay> {
    let mut days = Vec::new();
    let mut day = from;
    while day <= to {
        days.push(FunnelDay {
            day: crate::format::iso_utc(day)[..10].to_string(),
            ..FunnelDay::default()
        });
        day += 86_400;
    }
    days
}

/// The counts themselves: one read per table, grouped by day.
async fn count(connection: &libsql::Connection, from: i64, to: i64) -> ApiResult<Vec<FunnelDay>> {
    let mut days = empty_days(from, to);
    let index: std::collections::HashMap<String, usize> = days
        .iter()
        .enumerate()
        .map(|(position, day)| (day.day.clone(), position))
        .collect();
    // The half-open end: `to` is a day start, so the range's last second is the
    // one before the following midnight.
    let until = to + 86_400;

    let mut rows = connection
        .query(
            "SELECT date(created_at, 'unixepoch') AS day, COUNT(*), \
                    SUM(CASE WHEN shop_id IS NULL THEN 0 ELSE 1 END) \
             FROM invoice_meta WHERE created_at >= ?1 AND created_at < ?2 GROUP BY day",
            (from, until),
        )
        .await
        .map_err(auth::internal)?;
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        let day: String = row.get(0).unwrap_or_default();
        if let Some(position) = index.get(&day) {
            days[*position].invoices = row.get(1).unwrap_or(0);
            days[*position].shop_invoices = row.get(2).unwrap_or(0);
        }
    }

    let mut rows = connection
        .query(
            "SELECT date(created_at, 'unixepoch') AS day, COALESCE(outcome, ''), COUNT(*) \
             FROM sponsored_settlements WHERE created_at >= ?1 AND created_at < ?2 \
             GROUP BY day, outcome",
            (from, until),
        )
        .await
        .map_err(auth::internal)?;
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        let day: String = row.get(0).unwrap_or_default();
        let Some(position) = index.get(&day) else {
            continue;
        };
        let outcome: String = row.get(1).unwrap_or_default();
        let count: i64 = row.get(2).unwrap_or(0);
        // Prepared counts every row, failed and expired included: the two are
        // how it ended, not a separate stage.
        days[*position].prepared += count;
        match outcome.as_str() {
            "failed" => days[*position].failed = count,
            "expired" => days[*position].expired = count,
            _ => {}
        }
    }

    let mut rows = connection
        .query(
            "SELECT date(settled_at, 'unixepoch') AS day, COUNT(*) \
             FROM settled_payments WHERE settled_at >= ?1 AND settled_at < ?2 GROUP BY day",
            (from, until),
        )
        .await
        .map_err(auth::internal)?;
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        let day: String = row.get(0).unwrap_or_default();
        if let Some(position) = index.get(&day) {
            days[*position].settled = row.get(1).unwrap_or(0);
        }
    }

    Ok(days)
}

/// `GET /api/admin/funnel` — admin only, read-only.
pub async fn funnel(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Query(query): Query<FunnelQuery>,
) -> ApiResult<Json<Funnel>> {
    require_admin(&state.db, &headers).await?;
    let (from, to) = range(query.from.as_deref(), query.to.as_deref())?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let days = count(&connection, from, to).await?;
    Ok(Json(Funnel {
        from: crate::format::iso_utc(from)[..10].to_string(),
        to: crate::format::iso_utc(to)[..10].to_string(),
        days,
        blind_spots: vec![
            "shop menu views: only the browser reports them",
            "wallet rejections: the wallet closes before anything is prepared",
            "a settle paid from an allowance: it is signed by the session key, not prepared here",
        ],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str) -> i64 {
        crate::format::day_start(date).expect("a date")
    }

    #[test]
    fn a_range_defaults_to_the_last_week() {
        let (from, to) = range(None, Some("2026-12-01")).unwrap();
        assert_eq!(to, day("2026-12-01"));
        assert_eq!(from, day("2026-11-25"));
    }

    #[test]
    fn a_date_that_does_not_parse_is_a_bad_request() {
        assert!(matches!(
            range(Some("December"), None),
            Err(ApiError::BadRequest(_))
        ));
        assert!(matches!(
            range(None, Some("2026-13-01")),
            Err(ApiError::BadRequest(_))
        ));
    }

    #[test]
    fn a_reversed_range_is_a_bad_request() {
        assert!(matches!(
            range(Some("2026-12-02"), Some("2026-12-01")),
            Err(ApiError::BadRequest(_))
        ));
    }

    #[test]
    fn a_range_longer_than_a_quarter_is_a_bad_request() {
        // 90 days inclusive is the cap: 2026-09-03..2026-12-01 is 90 days, and
        // one day more is refused.
        assert!(range(Some("2026-09-03"), Some("2026-12-01")).is_ok());
        assert!(matches!(
            range(Some("2026-09-01"), Some("2026-12-01")),
            Err(ApiError::BadRequest(_))
        ));
    }

    #[tokio::test]
    async fn every_day_is_a_row_and_the_counts_land_on_their_own_day() {
        let path = std::env::temp_dir().join(format!(
            "payvand-funnel-test-{}.db",
            crate::auth::random_id()
        ));
        let db = libsql::Builder::new_local(&path)
            .build()
            .await
            .expect("temp db");
        crate::db::migrate(&db).await.expect("migrate");
        let connection = db.connect().expect("connection");

        let first = day("2026-11-30");
        let second = day("2026-12-01");
        for (id, shop, created) in [
            ("invoice-a", Some("shop-1"), first),
            ("invoice-b", None, first),
            ("invoice-c", Some("shop-1"), second),
        ] {
            connection
                .execute(
                    "INSERT INTO invoice_meta \
                     (id, seller, cluster, created_at, name, description, shop_id) \
                     VALUES (?1, 'seller', 'devnet', ?2, 'Coffee', '', ?3)",
                    (id, created, shop),
                )
                .await
                .expect("invoice row");
        }
        for (id, outcome, created) in [
            ("settle-a", Some("landed"), first),
            ("settle-b", Some("failed"), first),
            ("settle-c", Some("expired"), first),
            ("settle-d", None, second),
        ] {
            connection
                .execute(
                    "INSERT INTO sponsored_settlements \
                     (id, wallet, cluster, amount, created_at, outcome) \
                     VALUES (?1, 'wallet', 'devnet', 1, ?2, ?3)",
                    (id, created, outcome),
                )
                .await
                .expect("settlement row");
        }
        connection
            .execute(
                "INSERT INTO settled_payments \
                 (invoice, endpoint, seller, reference, mint, amount, memo, payer, \
                  created_at, settled_at) \
                 VALUES ('invoice-a', 'https://api.devnet.solana.com', 'seller', 'ref', '', 1, '', \
                         'buyer', ?1, ?1)",
                [first],
            )
            .await
            .expect("settlement");

        let days = count(&connection, first, second).await.expect("counts");
        let _ = std::fs::remove_file(&path);

        assert_eq!(days.len(), 2, "an empty day is a row, not a gap");
        assert_eq!(days[0].day, "2026-11-30");
        assert_eq!(days[0].invoices, 2);
        assert_eq!(days[0].shop_invoices, 1);
        // Prepared counts every settle, and failed and expired say how two of
        // them ended.
        assert_eq!(days[0].prepared, 3);
        assert_eq!(days[0].failed, 1);
        assert_eq!(days[0].expired, 1);
        assert_eq!(days[0].settled, 1);
        assert_eq!(days[1].day, "2026-12-01");
        assert_eq!(days[1].invoices, 1);
        assert_eq!(days[1].settled, 0);
        // An unresolved settle is prepared, not failed: its outcome is not known.
        assert_eq!(days[1].prepared, 1);
        assert_eq!(days[1].failed, 0);
    }

    #[tokio::test]
    async fn a_range_with_nothing_in_it_is_a_row_of_zeros() {
        let path = std::env::temp_dir().join(format!(
            "payvand-funnel-empty-{}.db",
            crate::auth::random_id()
        ));
        let db = libsql::Builder::new_local(&path)
            .build()
            .await
            .expect("temp db");
        crate::db::migrate(&db).await.expect("migrate");
        let connection = db.connect().expect("connection");

        let days = count(&connection, day("2026-11-29"), day("2026-12-01"))
            .await
            .expect("counts");
        let _ = std::fs::remove_file(&path);

        assert_eq!(days.len(), 3);
        assert!(days.iter().all(|day| day.invoices == 0 && day.settled == 0));
    }
}
