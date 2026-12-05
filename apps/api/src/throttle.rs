//! Rate-limit policy for the endpoints a stranger can hammer.

use axum::extract::Request;
use axum::http::Method;
use axum::response::IntoResponse;

use crate::rate_limit::{self, HOUR, MINUTE};

/// The routes a stranger can hammer without an account: passwords, discount
/// codes and the waiting list. Everything else already needs a session, so its
/// volume is bounded by the account that spends it.
///
/// One row per path — `(path, bucket per caller, limit, window seconds)` —
/// rather than a `match`, so a test can hold every path here against `ROUTES`:
/// a route renamed without its row would keep a limiter nothing reaches, and
/// the endpoint would answer anonymous callers unchallenged.
const THROTTLED: &[(&str, &str, u32, u64)] = &[
    ("/api/auth/signup", "signup", 10, HOUR),
    ("/api/auth/signin", "signin", 30, MINUTE),
    ("/api/auth/forgot-password", "forgot", 10, HOUR),
    ("/api/auth/wallet/challenge", "challenge", 30, MINUTE),
    // Low on purpose: a person applies a code or two, while guessing one
    // is the only way to find another seller's discount.
    ("/api/discounts/validate", "discount", 12, MINUTE),
    // Recording a use follows a payment, so it is bounded by real invoices
    // rather than by guessing, and it is cheap to answer either way.
    ("/api/discounts/use", "discount-use", 30, MINUTE),
    ("/api/waitlist", "waitlist", 10, HOUR),
    // The relayer signs a settle for anyone who names an invoice, before any
    // wallet has signed, so the only protection in front of that signature
    // is a caller's pace and the deployment's daily cap. This bounds each
    // address, whatever wallet it names.
    ("/api/sponsor/prepare", "sponsor-prepare", 30, MINUTE),
    ("/api/sponsor/settle", "sponsor-settle", 30, MINUTE),
    // An allowance is set up once in a while, not in a loop: this bounds a
    // script in front of the relayer's daily open caps.
    (
        "/api/sponsor/budget/prepare",
        "sponsor-budget-prepare",
        10,
        MINUTE,
    ),
    (
        "/api/sponsor/budget/settle",
        "sponsor-budget-settle",
        10,
        MINUTE,
    ),
    // One claim per account is the handler's rule; this is the floor under
    // a script that retries, and it keeps the treasury from being probed.
    ("/api/faucet", "faucet", 6, HOUR),
    // A subscription is a row per device, and a test send spends a push
    // service's quota: both are cheap, but neither should be a loop.
    ("/api/push/subscribe", "push-device", 30, HOUR),
    ("/api/push/unsubscribe", "push-device", 30, HOUR),
    ("/api/push/test", "push-test", 12, HOUR),
];

/// Counts a hit per caller before the request reaches a handler. Only POST is
/// counted: a page read costs nothing, a guess at a password does.
pub(super) async fn throttle(
    request: Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    if request.method() == Method::POST {
        let path = request.uri().path();
        if let Some(&(_, bucket, limit, window_secs)) =
            THROTTLED.iter().find(|(route, ..)| *route == path)
        {
            let caller = rate_limit::caller(request.headers());
            if let Err(error) = rate_limit::hit(bucket, &caller, limit, window_secs) {
                return error.into_response();
            }
        }
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every limited path is one the router actually serves, and no path has
    /// two rows. A route renamed without its policy would leave the limiter
    /// matching a path nobody calls — the endpoint would then answer an
    /// anonymous caller unchallenged, which is the failure this pins.
    #[test]
    fn every_limited_path_is_a_route() {
        let stray: Vec<&str> = THROTTLED
            .iter()
            .map(|(path, ..)| *path)
            .filter(|path| !crate::router::ROUTES.contains(path))
            .collect();
        assert!(
            stray.is_empty(),
            "throttled paths that are not routes: {stray:?}"
        );

        let mut paths: Vec<&str> = THROTTLED.iter().map(|(path, ..)| *path).collect();
        paths.sort_unstable();
        let rows = paths.len();
        paths.dedup();
        assert_eq!(rows, paths.len(), "a path has more than one policy");
    }
}
