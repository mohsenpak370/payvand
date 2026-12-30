//! A fixed-window limiter for the endpoints a stranger can reach.
//!
//! The counts live in the API's database, not in this process: the API runs as
//! serverless functions, so a map per isolate is multiplied by every warm
//! instance and forgotten on every cold start. Task 3.1 of `plans/0020` decided
//! the shape — a `rate_limits` table, one atomic upsert per hit, a hashed caller
//! key and a sweep of expired windows — and this is it.
//!
//! When the statement cannot answer, the password paths fail closed and the rest
//! fail open: an unmetered guess at a password is the one thing this limiter
//! exists to prevent, while a checkout, a faucet claim or a relayer request is
//! already bounded by caps that do not depend on this table.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::http::HeaderMap;
use libsql::{Database, Value};
use sha2::{Digest, Sha256};

use crate::auth;
use crate::payments::{ApiError, ApiResult};

/// Named window lengths, so a policy reads as a sentence.
pub(crate) const MINUTE: u64 = 60;
pub(crate) const HOUR: u64 = 3600;

/// The per-account count behind `signin`, which guards the password check
/// itself. It is the one guarded bucket that is not a route's — it is named
/// from `auth::accounts::signin` — so it is defined here: the call site and the
/// list below cannot drift into two spellings of it.
pub(crate) const SIGNIN_EMAIL: &str = "signin-email";

/// The buckets whose store failure must refuse the request: signing up, signing
/// in (the route's own count and the per-account one behind it), resetting a
/// password and asking for a wallet challenge. Each of them, spent unmetered, is
/// a guess this limiter exists to slow down. Every other bucket carries on: the
/// mail counters are best-effort notices, and the faucet, discount, push and
/// relayer paths are bounded by deployment-wide caps that do not depend on this
/// table.
///
/// `throttle::every_password_route_refuses_without_a_count` ties these names to
/// the routes and handlers that count them, so a renamed bucket cannot leave a
/// password path failing open while every test stays green.
pub(crate) const REFUSES_WITHOUT_A_COUNT: &[&str] = &[
    "signup",
    "signin",
    SIGNIN_EMAIL,
    "forgot",
    "reset",
    "challenge",
];

/// One hit in this many also sweeps expired windows, so the table cannot keep a
/// row for every caller the deployment has ever seen. The daily cron sweeps too.
const SWEEP_ONE_IN: u64 = 1_000;

/// The longest window any bucket keeps, and so the age at which a row can no
/// longer count: the sweep forgets anything older. A bucket paced more slowly
/// than this would have live counts swept out from under it, so it needs this
/// raised in the same change — `every_window_fits_the_sweep` holds the routes
/// to it.
pub(crate) const LONGEST_WINDOW: u64 = HOUR;

static HITS: AtomicU64 = AtomicU64::new(0);

/// Counts one hit for `bucket` + `key`, and fails once the window is full.
///
/// The key is stored as `sha256(bucket:caller)`: the table counts callers and
/// keeps no address.
pub(crate) async fn hit(
    db: &Database,
    bucket: &str,
    key: &str,
    limit: u32,
    window_secs: u64,
) -> ApiResult<()> {
    match count(db, bucket, &digest(bucket, key), window_secs).await {
        Ok(Some(hits)) => {
            if hits > u64::from(limit) {
                let window = Duration::from_secs(window_secs);
                return Err(ApiError::TooManyRequests {
                    message: format!("Too many attempts. Wait {} and try again.", about(window)),
                    retry_after: Some(window_secs),
                });
            }
            maybe_sweep(db).await;
            Ok(())
        }
        // An upsert that answered with no row counted nothing, and a guess is
        // not a count: this is the store failing, so the paths that guard a
        // secret refuse rather than let a guess through unmetered.
        Ok(None) => uncounted(bucket, &"the upsert answered with no row"),
        Err(error) => uncounted(bucket, &error),
    }
}

/// One statement both counts and starts a new window, so two isolates racing on
/// the same caller cannot each begin their own. It returns the new count, or
/// `None` for the statement that answered with no row.
async fn count(
    db: &Database,
    bucket: &str,
    key: &str,
    window_secs: u64,
) -> Result<Option<u64>, libsql::Error> {
    let connection = db.connect()?;
    let mut rows = connection
        .query(
            "INSERT INTO rate_limits (bucket, key, window_start, hits) \
             VALUES (?1, ?2, ?3, 1) \
             ON CONFLICT (bucket, key) DO UPDATE SET \
                 hits = CASE WHEN excluded.window_start - window_start >= ?4 \
                             THEN 1 ELSE hits + 1 END, \
                 window_start = CASE WHEN excluded.window_start - window_start >= ?4 \
                             THEN excluded.window_start ELSE window_start END \
             RETURNING hits",
            [
                Value::Text(bucket.to_owned()),
                Value::Text(key.to_owned()),
                Value::Integer(auth::unix_now()),
                Value::Integer(window_secs as i64),
            ],
        )
        .await?;
    match rows.next().await? {
        Some(row) => Ok(Some(row.get::<i64>(0)?.max(0) as u64)),
        None => Ok(None),
    }
}

/// The store could not answer: refuse where an unmetered guess matters, carry on
/// where a deployment-wide cap already bounds the work.
fn uncounted(bucket: &str, error: &dyn std::fmt::Display) -> ApiResult<()> {
    // One report per process, however long the outage: the log below is written
    // for every request, and a Sentry event for each would spend the month's
    // budget on one outage.
    crate::telemetry::report_rate_limit_store();
    if REFUSES_WITHOUT_A_COUNT.contains(&bucket) {
        tracing::error!(%error, %bucket, "the request limit could not be counted; refusing");
        return Err(ApiError::ServiceUnavailable(
            "We could not check the request limit just now. Try again in a moment.".to_string(),
        ));
    }
    tracing::warn!(%error, %bucket, "the request limit could not be counted; allowing");
    Ok(())
}

/// Forgets windows that can no longer count: no bucket keeps one longer than
/// `LONGEST_WINDOW`, so a row untouched for longer can never be read again.
pub(crate) async fn sweep(db: &Database) -> Result<u64, libsql::Error> {
    let connection = db.connect()?;
    connection
        .execute(
            "DELETE FROM rate_limits WHERE window_start < ?1",
            [Value::Integer(auth::unix_now() - LONGEST_WINDOW as i64)],
        )
        .await
}

async fn maybe_sweep(db: &Database) {
    if HITS.fetch_add(1, Ordering::Relaxed) % SWEEP_ONE_IN == SWEEP_ONE_IN - 1 {
        if let Err(error) = sweep(db).await {
            tracing::warn!(%error, "expired rate-limit windows were not swept");
        }
    }
}

pub(crate) fn digest(bucket: &str, key: &str) -> String {
    format!("{:x}", Sha256::digest(format!("{bucket}:{key}").as_bytes()))
}

/// "an hour", "5 minutes", "a minute" — what the caller is told to wait.
fn about(window: Duration) -> String {
    let secs = window.as_secs();
    if secs >= 3600 {
        "an hour".to_string()
    } else if secs >= 120 {
        format!("{} minutes", secs / 60)
    } else {
        "a minute".to_string()
    }
}

/// The caller's address as the platform in front of the API saw it. When it
/// cannot be read (a direct hit, a local run) every caller shares one bucket:
/// a limiter that cannot tell who is asking must not hand out free attempts.
///
/// The **last** entry of a forwarded chain is the one our own hop wrote; a
/// caller's made-up prefix sits to its left, and an appending proxy keeps it,
/// so reading the leftmost entry hands out a fresh bucket per invented
/// address. Vercel strips the caller's chain and writes its own, and
/// `x-vercel-forwarded-for` carries that value where a proxy in front of the
/// deployment cannot replace `x-forwarded-for` — so it is read first.
pub(crate) fn caller(headers: &HeaderMap) -> String {
    for name in ["x-vercel-forwarded-for", "x-forwarded-for"] {
        let address = headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.rsplit(',').next())
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if let Some(address) = address {
            return address.to_owned();
        }
    }
    headers
        .get("x-real-ip")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use axum::http::header::RETRY_AFTER;
    use axum::http::HeaderValue;
    use axum::response::IntoResponse;
    use libsql::Builder;

    use super::*;

    /// A database of its own, migrated exactly as a deployment's is: the table
    /// this limiter counts in is created by the same pass as every other.
    async fn migrated() -> (PathBuf, Database) {
        // Random, not the clock: the clock can hand two tests running at the
        // same instant one name, and then both migrate the same file and one
        // fails with "database is locked".
        let path = std::env::temp_dir().join(format!(
            "payvand-rate-limit-{}.db",
            crate::auth::random_id()
        ));
        let db = Builder::new_local(&path).build().await.expect("database");
        crate::db::migrate(&db).await.expect("migrated");
        (path, db)
    }

    async fn stored_hits(db: &Database, bucket: &str, key: &str) -> i64 {
        let connection = db.connect().expect("connection");
        let mut rows = connection
            .query(
                "SELECT hits FROM rate_limits WHERE bucket = ?1 AND key = ?2",
                [
                    Value::Text(bucket.to_owned()),
                    Value::Text(digest(bucket, key)),
                ],
            )
            .await
            .expect("read");
        rows.next()
            .await
            .expect("step")
            .expect("a row")
            .get(0)
            .expect("hits")
    }

    async fn drop_the_table(db: &Database) {
        db.connect()
            .expect("connection")
            .execute("DROP TABLE rate_limits", ())
            .await
            .expect("dropped");
    }

    #[tokio::test]
    async fn counts_until_the_limit_and_then_refuses() {
        let (path, db) = migrated().await;
        for _ in 0..3 {
            assert!(hit(&db, "test-limit", "one-caller", 3, HOUR).await.is_ok());
        }
        let response = hit(&db, "test-limit", "one-caller", 3, HOUR)
            .await
            .expect_err("the fourth request is refused")
            .into_response();
        assert_eq!(
            response.headers().get(RETRY_AFTER),
            Some(&HeaderValue::from_static("3600"))
        );
        std::fs::remove_file(path).expect("cleanup");
    }

    #[tokio::test]
    async fn keeps_each_caller_in_its_own_bucket() {
        let (path, db) = migrated().await;
        assert!(hit(&db, "test-separate", "a", 1, HOUR).await.is_ok());
        assert!(hit(&db, "test-separate", "b", 1, HOUR).await.is_ok());
        assert!(hit(&db, "test-separate", "a", 1, HOUR).await.is_err());
        std::fs::remove_file(path).expect("cleanup");
    }

    /// Two handles on one database are two isolates: the count is shared, and a
    /// caller is refused on the request a single handle would have refused.
    #[tokio::test]
    async fn two_connections_share_one_count() {
        let (path, first) = migrated().await;
        let second = Builder::new_local(&path).build().await.expect("second");

        assert!(hit(&first, "shared", "a", 2, HOUR).await.is_ok());
        assert!(hit(&second, "shared", "a", 2, HOUR).await.is_ok());
        assert!(
            matches!(
                hit(&second, "shared", "a", 2, HOUR).await,
                Err(ApiError::TooManyRequests { .. })
            ),
            "the third hit is over the limit however many handles count it"
        );
        std::fs::remove_file(path).expect("cleanup");
    }

    /// A row whose window has run out counts the new hit as the first of a new
    /// window, not as one more in the old one.
    #[tokio::test]
    async fn an_expired_window_starts_over() {
        let (path, db) = migrated().await;
        db.connect()
            .expect("connection")
            .execute(
                "INSERT INTO rate_limits (bucket, key, window_start, hits) VALUES (?1, ?2, ?3, 99)",
                [
                    Value::Text("window".to_owned()),
                    Value::Text(digest("window", "a")),
                    Value::Integer(auth::unix_now() - 2 * HOUR as i64),
                ],
            )
            .await
            .expect("an old window");

        assert!(hit(&db, "window", "a", 5, HOUR).await.is_ok());
        assert_eq!(stored_hits(&db, "window", "a").await, 1);
        std::fs::remove_file(path).expect("cleanup");
    }

    /// A password attempt whose count cannot be taken is refused — as a 503,
    /// because the caller did nothing wrong — for every path that guards a
    /// secret. Read from the list itself, not from a copy of it, so a bucket
    /// added to the policy is exercised here without another edit.
    #[tokio::test]
    async fn a_failing_store_refuses_the_password_paths() {
        let (path, db) = migrated().await;
        drop_the_table(&db).await;

        for bucket in REFUSES_WITHOUT_A_COUNT {
            assert!(
                matches!(
                    hit(&db, bucket, "a", 10, HOUR).await,
                    Err(ApiError::ServiceUnavailable(_))
                ),
                "{bucket} must refuse when it cannot be counted"
            );
        }
        std::fs::remove_file(path).expect("cleanup");
    }

    /// Everything else carries on: a checkout, a faucet claim or a relayer
    /// request is bounded by caps that do not depend on this table, and
    /// refusing would break it for a counter that is not the money rule.
    #[tokio::test]
    async fn a_failing_store_allows_the_capped_paths() {
        let (path, db) = migrated().await;
        drop_the_table(&db).await;

        for bucket in [
            "faucet",
            "receipt",
            "forgot-email",
            "signup-notice",
            "sponsor-wallet",
            "sponsor-budget-wallet",
            "discount",
            "discount-use",
            "push-device",
            "push-test",
            "sponsor-prepare",
            "sponsor-settle",
            "sponsor-budget-prepare",
            "sponsor-budget-settle",
            "solana-pay",
            "waitlist",
        ] {
            assert!(
                hit(&db, bucket, "a", 10, HOUR).await.is_ok(),
                "{bucket} must carry on when it cannot be counted"
            );
        }
        std::fs::remove_file(path).expect("cleanup");
    }

    /// The table counts callers, not addresses: what is stored is the digest,
    /// and the caller's own address is nowhere in the row.
    #[tokio::test]
    async fn no_caller_address_is_stored() {
        let (path, db) = migrated().await;
        hit(&db, "privacy", "203.0.113.9", 10, HOUR)
            .await
            .expect("counted");

        let connection = db.connect().expect("connection");
        let mut rows = connection
            .query(
                "SELECT bucket, key, window_start, hits FROM rate_limits",
                (),
            )
            .await
            .expect("read");
        let row = rows.next().await.expect("step").expect("a row");
        let stored: String = row.get(1).expect("key");
        assert_eq!(stored, digest("privacy", "203.0.113.9"));
        assert!(
            !stored.contains("203.0.113.9"),
            "the row keeps an address: {stored}"
        );
        std::fs::remove_file(path).expect("cleanup");
    }

    #[test]
    fn names_the_wait() {
        assert_eq!(about(Duration::from_secs(60)), "a minute");
        assert_eq!(about(Duration::from_secs(3600)), "an hour");
        assert_eq!(about(Duration::from_secs(600)), "10 minutes");
    }

    #[test]
    fn reads_the_trusted_hop_of_a_forwarded_chain() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            "198.51.100.7, 203.0.113.9".parse().unwrap(),
        );
        assert_eq!(caller(&headers), "203.0.113.9");

        // The platform's own header wins over one a front proxy can replace.
        headers.insert("x-vercel-forwarded-for", "192.0.2.44".parse().unwrap());
        assert_eq!(caller(&headers), "192.0.2.44");

        assert_eq!(caller(&HeaderMap::new()), "unknown");
    }

    /// A caller that writes its own leading entry keeps the bucket the proxy
    /// gave it: the prefix is the caller's to forge, the tail is not.
    #[tokio::test]
    async fn a_spoofed_leading_entry_does_not_buy_a_fresh_bucket() {
        let (path, db) = migrated().await;
        let with = |prefix: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(
                "x-forwarded-for",
                format!("{prefix}, 203.0.113.9").parse().unwrap(),
            );
            caller(&headers)
        };

        assert!(hit(&db, "test-spoofed-prefix", &with("1.2.3.4"), 1, HOUR)
            .await
            .is_ok());
        let second = hit(&db, "test-spoofed-prefix", &with("5.6.7.8"), 1, HOUR).await;
        assert!(
            matches!(second, Err(ApiError::TooManyRequests { .. })),
            "a forged prefix must not reset the count"
        );
        std::fs::remove_file(path).expect("cleanup");
    }
}
