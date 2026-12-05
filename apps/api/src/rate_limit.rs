//! A fixed-window limiter for the endpoints a stranger can reach.
//!
//! These counts belong in the API's database, not in this process: the API runs
//! as serverless functions, so a map per isolate is multiplied by every warm
//! instance and forgotten on every cold start. Task 3.1 of `plans/0020` decides
//! the shape — a `rate_limits` table, one atomic upsert per hit, a hashed
//! caller key and a sweep of expired windows. When that table cannot answer,
//! the password paths fail closed while the faucet, discount and relayer paths
//! fail open with a warning, because deployment-wide caps still bound them.
//!
//! Until the table lands, the map below is the stand-in: it turns "try a
//! million passwords" into "try twenty per instance", which is the part one
//! process can do for itself. The proxy in front of the function keeps a coarse
//! floor for floods; it is not the quota.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;

use crate::payments::{ApiError, ApiResult};

/// The longest window any caller asks for. Sweeping with this horizon can
/// never drop a key that is still counting.
const MAX_WINDOW: Duration = Duration::from_secs(3600);

/// Sweep once the map outgrows this, so a busy hour cannot grow it forever.
const SWEEP_ABOVE: usize = 10_000;

/// Named window lengths, so a policy reads as a sentence.
pub(crate) const MINUTE: u64 = 60;
pub(crate) const HOUR: u64 = 3600;

struct Limiter {
    /// Bucket key → the window's start and the hits inside it.
    hits: Mutex<HashMap<String, (Instant, u32)>>,
}

static LIMITER: OnceLock<Limiter> = OnceLock::new();

/// Counts one hit for `bucket` + `key`, and fails once the window is full.
pub(crate) fn hit(bucket: &str, key: &str, limit: u32, window_secs: u64) -> ApiResult<()> {
    let limiter = LIMITER.get_or_init(|| Limiter {
        hits: Mutex::new(HashMap::new()),
    });
    limiter.count(
        &format!("{bucket}:{key}"),
        limit,
        Duration::from_secs(window_secs),
    )
}

impl Limiter {
    fn count(&self, key: &str, limit: u32, window: Duration) -> ApiResult<()> {
        // A poisoned lock is still a counter: recover the data and carry on,
        // rather than turning one failed thread into a failed endpoint.
        let mut hits = self
            .hits
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Instant::now();
        if hits.len() > SWEEP_ABOVE {
            hits.retain(|_, (start, _)| now.duration_since(*start) < MAX_WINDOW);
        }

        let entry = hits.entry(key.to_owned()).or_insert((now, 0));
        if now.duration_since(entry.0) >= window {
            *entry = (now, 0);
        }
        entry.1 += 1;

        if entry.1 > limit {
            return Err(ApiError::TooManyRequests {
                message: format!("Too many attempts. Wait {} and try again.", about(window)),
                retry_after: Some(window.as_secs()),
            });
        }
        Ok(())
    }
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
    use axum::response::IntoResponse;

    use super::*;

    #[test]
    fn counts_until_the_limit_and_then_refuses() {
        let bucket = "test-limit";
        for _ in 0..3 {
            assert!(hit(bucket, "one-caller", 3, HOUR).is_ok());
        }
        let response = hit(bucket, "one-caller", 3, HOUR)
            .expect_err("the fourth request is refused")
            .into_response();
        assert_eq!(
            response.headers().get(axum::http::header::RETRY_AFTER),
            Some(&axum::http::HeaderValue::from_static("3600"))
        );
    }

    #[test]
    fn keeps_each_caller_in_its_own_bucket() {
        assert!(hit("test-separate", "a", 1, HOUR).is_ok());
        assert!(hit("test-separate", "b", 1, HOUR).is_ok());
        assert!(hit("test-separate", "a", 1, HOUR).is_err());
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
    #[test]
    fn a_spoofed_leading_entry_does_not_buy_a_fresh_bucket() {
        let with = |prefix: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(
                "x-forwarded-for",
                format!("{prefix}, 203.0.113.9").parse().unwrap(),
            );
            caller(&headers)
        };

        let bucket = "test-spoofed-prefix";
        assert!(hit(bucket, &with("1.2.3.4"), 1, HOUR).is_ok());
        let second = hit(bucket, &with("5.6.7.8"), 1, HOUR);
        assert!(
            matches!(second, Err(ApiError::TooManyRequests { .. })),
            "a forged prefix must not reset the count"
        );
    }
}
