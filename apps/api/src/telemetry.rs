//! Crash reporting for the API, off unless an operator turns it on.
//!
//! This API has its own Sentry project (`payvand-api`), apart from the web
//! app's (`payvand-web`), so an API fault and a browser fault are counted
//! separately and either can be silenced on its own. Each project's free plan is
//! a budget of 5 000 exceptions a month, so only panics and 5xx responses are
//! sent. A buyer's 400, 401 and 429 are answers,
//! not faults, and are counted in the funnel instead
//! (`plans/0012-observability-and-rent-preflight.md`, D7).
//!
//! With `SENTRY_DSN` unset — the development and test default — nothing is
//! initialized and no request leaves the process. `SENTRY_ENABLED=false` turns
//! capture off without unsetting the DSN, which is what a rollback needs when a
//! vendor outage is what the errors are about.

use std::borrow::Cow;

/// Initializes the client and hands back the guard the process must hold for as
/// long as it wants to report: dropping it flushes and closes the transport.
///
/// `None` means "not configured", which is not an error.
pub fn init() -> Option<sentry::ClientInitGuard> {
    if std::env::var("SENTRY_ENABLED").is_ok_and(|value| value.trim() == "false") {
        return None;
    }
    let dsn = std::env::var("SENTRY_DSN").unwrap_or_default();
    let dsn = dsn.trim();
    if dsn.is_empty() {
        return None;
    }
    let release: Cow<'static, str> =
        Cow::Owned(format!("payvand-api@{}", env!("CARGO_PKG_VERSION")));
    // Vercel names the deployment's environment; a local run is development.
    let environment = std::env::var("SENTRY_ENVIRONMENT")
        .or_else(|_| std::env::var("VERCEL_ENV"))
        .unwrap_or_else(|_| "development".to_string());

    // Built by assignment: `ClientOptions` is non-exhaustive, so a struct
    // expression with `..Default::default()` is not allowed outside the crate.
    let mut options = sentry::ClientOptions::default();
    options.release = Some(release);
    options.environment = Some(Cow::Owned(environment));
    // A body or a header can carry a wallet, an invoice or a session.
    options.send_default_pii = false;

    Some(sentry::init((dsn.to_string(), options)))
}

/// Reports a 5xx answer.
///
/// The variant name, never the message: an internal error can quote a query, an
/// address or a program log, and a crash report is not a log. The route comes
/// from the request the SDK attached to this request's scope.
pub fn report_failure(kind: &str) {
    sentry::capture_message(
        &format!("the API answered 5xx: {kind}"),
        sentry::Level::Error,
    );
}

/// Reports the relayer's emergency stop, which is the one condition an operator
/// has to hear about while it is happening: it refuses every sponsored payment
/// until the day rolls over. The log line alone is only read by whoever is
/// already watching.
pub fn report_emergency(message: &str) {
    sentry::capture_message(message, sentry::Level::Error);
}
