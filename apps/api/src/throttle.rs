//! Rate-limit policy for the endpoints a stranger can hammer.

use axum::extract::{MatchedPath, Request, State};
use axum::http::Method;
use axum::response::IntoResponse;

use crate::rate_limit::{self, HOUR, MINUTE};

/// The routes a stranger can hammer without an account: passwords, discount
/// codes and the waiting list. Everything else already needs a session, so its
/// volume is bounded by the account that spends it. The one exception is the
/// username change, which has a row so a signed-in script cannot loop on it.
///
/// One row per route — the template when it has parameters — as
/// `(route, bucket per caller, limit, window seconds)` rather than a `match`,
/// so a test can hold every row against `ROUTES`: a route renamed without its
/// row would keep a limiter nothing reaches, and the endpoint would answer
/// anonymous callers unchallenged.
const THROTTLED: &[(&str, &str, u32, u64)] = &[
    ("/api/auth/signup", "signup", 10, HOUR),
    ("/api/auth/signin", "signin", 30, MINUTE),
    // Changing the optional username needs a session, but a signed-in script
    // has no reason to loop on it. PATCH is counted here like POST.
    ("/api/auth/me", "me-update", 20, MINUTE),
    ("/api/auth/forgot-password", "forgot", 10, HOUR),
    // A wallet sign-in's fields: anonymous, and each one a stored row.
    ("/api/auth/wallet/sign-in-input", "challenge", 30, MINUTE),
    // A ticket is cheap to issue and worthless without a wallet signature, but
    // a signed-in caller has no reason to ask for many.
    ("/api/auth/wallet/link-ticket", "link-ticket", 20, HOUR),
    (
        "/api/auth/wallet/link-ticket/complete",
        "link-ticket-complete",
        20,
        HOUR,
    ),
    // Plan 0030: like a link ticket. Issuing needs an account; closing one
    // needs only the ticket, which is as random as a session id. Reading it is
    // a GET, which this middleware never counts: 128 random bits are its guard.
    (
        "/api/wallet/allowance-tickets",
        "allowance-ticket",
        20,
        HOUR,
    ),
    (
        "/api/wallet/allowance-tickets/{ticket}/done",
        "allowance-ticket-done",
        30,
        MINUTE,
    ),
    // Low on purpose: a person applies a code or two, while guessing one
    // is the only way to find another seller's discount.
    ("/api/discounts/validate", "discount", 12, MINUTE),
    // Recording a use follows a payment, so it is bounded by real invoices
    // rather than by guessing, and it is cheap to answer either way.
    ("/api/discounts/use", "discount-use", 30, MINUTE),
    ("/api/waitlist", "waitlist", 10, HOUR),
    // Starting a wallet session is cheap and anonymous, but one person needs a
    // handful a day: a script has no reason to open more.
    ("/api/wallet/sessions", "wallet-session", 30, MINUTE),
    // The answer key is worth 32 random bytes, so this only stops a flood of
    // guesses at an id that is equally random.
    (
        "/api/wallet/sessions/{id}/answer",
        "wallet-answer",
        30,
        MINUTE,
    ),
    // The relayer signs a settle for anyone who names an invoice, before any
    // wallet has signed, so the only protection in front of that signature
    // is a caller's pace and the deployment's daily cap. This bounds each
    // address, whatever wallet it names.
    ("/api/sponsor/prepare", "sponsor-prepare", 30, MINUTE),
    ("/api/sponsor/settle", "sponsor-settle", 30, MINUTE),
    // The wallet asks for the same relayer-signed settle as `prepare`, just
    // through the Solana Pay request: the same pace bounds it per address,
    // and the in-flight and daily caps stay the second line.
    ("/api/solana-pay/{token}", "solana-pay", 30, MINUTE),
    // The same request with the currency named: one bucket, so naming a
    // currency is no way around the pace.
    (
        "/api/solana-pay/{currency}/{token}",
        "solana-pay",
        30,
        MINUTE,
    ),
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
    // A close is asked for once in a while too, and its fee is a real spend.
    (
        "/api/sponsor/budget/close/prepare",
        "sponsor-close-prepare",
        10,
        MINUTE,
    ),
    (
        "/api/sponsor/budget/close/settle",
        "sponsor-close-settle",
        10,
        MINUTE,
    ),
    // One claim per account is the handler's rule; this is the floor under
    // a script that retries, and it keeps the treasury from being probed.
    ("/api/faucet", "faucet", 6, HOUR),
    // A visitor reports a shop with no account: five an hour is enough for a
    // person and stops a script from filling the admin's list.
    ("/api/shops/{id}/reports", "shop-report", 5, HOUR),
    // A subscription is a row per device, and a test send spends a push
    // service's quota: both are cheap, but neither should be a loop.
    ("/api/push/subscribe", "push-device", 30, HOUR),
    ("/api/push/unsubscribe", "push-device", 30, HOUR),
    ("/api/push/test", "push-test", 12, HOUR),
];

/// Counts a hit per caller before the request reaches a handler. Only POST and
/// PATCH are counted: a page read costs nothing, a guess at a password does.
/// PATCH counts only where a row names the route.
pub(super) async fn throttle(
    State(state): State<crate::AppState>,
    request: Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let method = request.method();
    if method == Method::POST || method == Method::PATCH {
        // The route the router matched, not the path in the request: a row that
        // names a parameter (`{token}`) equals the template alone, and a
        // literal comparison would leave every Solana Pay request unmetered.
        let matched = request
            .extensions()
            .get::<MatchedPath>()
            .map(MatchedPath::as_str);
        if let Some(&(_, bucket, limit, window_secs)) =
            THROTTLED.iter().find(|(path, ..)| Some(*path) == matched)
        {
            let caller = rate_limit::caller(request.headers());
            if let Err(error) =
                rate_limit::hit(&state.db, bucket, &caller, limit, window_secs).await
            {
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

    /// The routes that guard a secret must refuse when their count cannot be
    /// taken, and this is what ties that list to the routes: pinned by path,
    /// not by bucket name. A row re-bucketed without
    /// `REFUSES_WITHOUT_A_COUNT` following — `signin` becoming `signin-route`,
    /// say — would leave a password path failing open on a store failure while
    /// `rate_limit`'s own failure test stayed green, because that test would be
    /// exercising a name nothing calls.
    #[test]
    fn every_password_route_refuses_without_a_count() {
        for path in [
            "/api/auth/signup",
            "/api/auth/signin",
            "/api/auth/forgot-password",
            "/api/auth/wallet/sign-in-input",
        ] {
            let bucket = THROTTLED
                .iter()
                .find(|(route, ..)| *route == path)
                .map(|&(_, bucket, ..)| bucket)
                .unwrap_or_else(|| panic!("{path} has no row to refuse with"));
            assert!(
                rate_limit::REFUSES_WITHOUT_A_COUNT.contains(&bucket),
                "{path} counts in `{bucket}`, which fails open when the store does"
            );
        }
    }

    /// And every name in that list is one something actually counts: a stale
    /// entry would make the policy look wider than it is, and would keep a
    /// renamed route's old spelling green here.
    #[test]
    fn every_refused_bucket_is_one_something_counts() {
        for bucket in rate_limit::REFUSES_WITHOUT_A_COUNT {
            let on_a_route = THROTTLED.iter().any(|&(_, counted, ..)| counted == *bucket);
            let behind_a_handler = *bucket == rate_limit::SIGNIN_EMAIL;
            assert!(
                on_a_route || behind_a_handler,
                "`{bucket}` refuses without a count, but no route or handler counts it"
            );
        }
    }

    /// The Solana Pay request asks for the same relayer-signed settle as
    /// `prepare`, so it is paced at the same rate.
    #[test]
    fn the_solana_pay_request_is_paced_like_prepare() {
        let pace = |path: &str| {
            let &(_, _, limit, window_secs) = THROTTLED
                .iter()
                .find(|(route, ..)| *route == path)
                .expect("a row");
            (limit, window_secs)
        };
        assert_eq!(
            pace("/api/solana-pay/{token}"),
            pace("/api/sponsor/prepare")
        );
        assert_eq!(
            pace("/api/solana-pay/{currency}/{token}"),
            pace("/api/sponsor/prepare")
        );
    }

    /// The sweep forgets a window older than `LONGEST_WINDOW`, and that is what
    /// keeps the table from growing a row per caller forever. A route paced
    /// more slowly than that would have live counts deleted and hand every
    /// caller free attempts, so no row may outlast it.
    #[test]
    fn every_window_fits_the_sweep() {
        for (path, _, _, window_secs) in THROTTLED {
            assert!(
                *window_secs <= rate_limit::LONGEST_WINDOW,
                "{path} is paced over a window the sweep would forget"
            );
        }
    }

    /// A route with a parameter is matched by its template, so the policy
    /// reaches every token. A lookup on `uri().path()` finds no row, and the
    /// signing path would answer every caller unmetered.
    #[tokio::test]
    async fn a_route_with_a_parameter_is_throttled() {
        use tower::ServiceExt;

        // A database of this test's own: the counts are rows now, and every hit
        // opens its own connection, so the database must be a file — an in-memory
        // one is private to the connection that made it.
        let path = std::env::temp_dir().join(format!(
            "payvand-throttle-{}.db",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("a clock")
                .as_nanos()
        ));
        let db = libsql::Builder::new_local(&path)
            .build()
            .await
            .expect("database");
        crate::db::migrate(&db).await.expect("migrated");
        let state = crate::AppState {
            db: std::sync::Arc::new(db),
        };

        let app = axum::Router::new()
            .route(
                "/api/solana-pay/{token}",
                axum::routing::post(|| async { "" }),
            )
            .layer(axum::middleware::from_fn_with_state(state, throttle));
        let request = || {
            axum::http::Request::builder()
                .method(Method::POST)
                .uri("/api/solana-pay/abc")
                .body(axum::body::Body::empty())
                .expect("request")
        };
        // The row's own limit, so this pins routing rather than the number.
        let limit = THROTTLED
            .iter()
            .find(|(path, ..)| *path == "/api/solana-pay/{token}")
            .map(|&(_, _, limit, _)| limit)
            .expect("a row");
        for _ in 0..limit {
            let response = app.clone().oneshot(request()).await.expect("response");
            assert_ne!(response.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
        }
        let response = app.oneshot(request()).await.expect("response");
        assert_eq!(response.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
        std::fs::remove_file(path).expect("cleanup");
    }
}
