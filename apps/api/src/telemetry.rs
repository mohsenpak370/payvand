//! The API's log format and its crash reporting, the latter off unless an
//! operator turns it on.
//!
//! This API has its own Sentry project (`payvand-api`), apart from the web
//! app's (`payvand-web`), so an API fault and a browser fault are counted
//! separately and either can be silenced on its own. Each project's free plan is
//! a budget of 5 000 exceptions a month, so only panics and 5xx responses are
//! sent — and a dependency failing, which fails every request that needs it, is
//! reported once per process rather than once per response. A buyer's 400, 401
//! and 429 are answers, not faults, and are counted in the funnel instead
//! (`plans/0012-observability-and-rent-preflight.md`, D7).
//!
//! With `SENTRY_DSN` unset — the development and test default — nothing is
//! initialized and no request leaves the process. `SENTRY_ENABLED=false` turns
//! capture off without unsetting the DSN, which is what a rollback needs when a
//! vendor outage is what the errors are about.

use std::borrow::Cow;

/// Installs the process's one log format: the level from `RUST_LOG`, `info`
/// when it is unset, and every line on stderr — which both a local run and the
/// platform's log viewer read. Called once by each binary, before anything
/// else has something to say.
pub fn init_logging() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .try_init()
        .expect("the log subscriber is installed once, by the binary");
}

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
    options.environment = Some(Cow::Owned(environment.clone()));
    // A body or a header can carry a wallet, an invoice or a session.
    options.send_default_pii = false;
    options.before_send = Some(std::sync::Arc::new(strip_credentials));

    tracing::info!(
        environment = %environment,
        "sentry: reporting is on"
    );
    Some(sentry::init((dsn.to_string(), options)))
}

/// Names this request in a crash report, so a report and the response that
/// produced it can be joined by one id. It lands on the scope the tower layer
/// binds for the request; the degraded router, which has no such layer, sets it
/// on the process's scope instead — harmless, because nothing there reports.
pub fn tag_request(id: &str) {
    sentry::configure_scope(|scope| scope.set_tag("request_id", id));
}

/// Removes the headers that authorize a caller from a report's request.
///
/// The tower layer attaches the request as Sentry saw it, headers and all, and
/// `send_default_pii` does not take them back — so a crash on a signed-in route
/// would ship a session token. The route, the URL and an id stay, which is what
/// a report is read for.
fn strip_credentials(
    mut event: sentry::protocol::Event<'static>,
) -> Option<sentry::protocol::Event<'static>> {
    if let Some(request) = event.request.as_mut() {
        // Matched by suffix, not by the two spellings this expects to see: a
        // `proxy-authorization` carries the same secret under the proxy's name,
        // and a list of names is a list someone has to remember to extend.
        request.headers.retain(|name, _| {
            let name = name.to_ascii_lowercase();
            name != "cookie" && !name.ends_with("authorization")
        });
    }
    Some(event)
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

/// Reports the rate-limit store failing to answer, once per process.
///
/// It fails every request that needs it, so a report per request would spend
/// the month's exception budget on one outage and say nothing the first did
/// not. The log line names the bucket and the error; this is the alert.
pub fn report_rate_limit_store() {
    static REPORTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if REPORTED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    sentry::capture_message("the rate-limit store did not answer", sentry::Level::Error);
}

/// Reports the relayer's emergency stop, which is the one condition an operator
/// has to hear about while it is happening: it refuses every sponsored payment
/// until the day rolls over. The log line alone is only read by whoever is
/// already watching.
///
/// The event carries a `kind` tag rather than only a sentence, so the alert rule
/// matches a tag and a copy edit of the wording cannot silently unarm it. The
/// identical message keeps every stop in one issue, which is where the first one
/// went.
pub fn report_emergency(message: &str) {
    sentry::capture_event(emergency_event(message));
}

fn emergency_event(message: &str) -> sentry::protocol::Event<'static> {
    let mut event = sentry::protocol::Event {
        level: sentry::Level::Error,
        message: Some(message.to_owned()),
        ..Default::default()
    };
    event
        .tags
        .insert("kind".to_owned(), "emergency_stop".to_owned());
    event
}

/// Counts one answered request and records how long it took.
///
/// Two application metrics rather than a log scan, so the p95 and the error rate
/// are a query (`plans/0020`, Task 5.2). They ride the DSN the process already
/// has: every Sentry plan includes 5 GB of metrics, and no new key is needed.
/// The attributes describe the request's shape, never its content — the route is
/// the router's template, or `unmatched`, never a raw path, so an invoice
/// address is not a value and a probe at random URLs is not a new series.
pub fn record_request(route: &str, method: &str, status: u16, elapsed: std::time::Duration) {
    let status = status as u64;
    sentry::metrics::distribution("api.latency", elapsed.as_secs_f64() * 1000.0)
        .unit(sentry::protocol::Unit::Millisecond)
        .attribute("http.route", route)
        .attribute("http.request.method", method)
        .attribute("http.response.status_code", status)
        .capture();
    sentry::metrics::counter("api.requests", 1)
        .attribute("http.route", route)
        .attribute("http.request.method", method)
        .attribute("http.response.status_code", status)
        .capture();
    flush_metrics();
}

/// The longest a request waits for what it just recorded to reach Sentry.
const FLUSH_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(1500);

/// Sends what `record_request` has buffered.
///
/// The SDK holds metrics for five seconds and sends them from a worker thread.
/// A Vercel Function is suspended as soon as its response goes out, so that
/// worker never runs: on 2026-12-11 the deployed API's requests never reached
/// the metrics store, and the only `api.requests` ever seen came from a local
/// run. Flushing here costs one POST to Sentry before the response returns,
/// capped by `FLUSH_TIMEOUT`, so a slow or unreachable vendor adds a bounded
/// worst case to the answer and no more. Without a DSN there is no client and
/// this is a no-op, which is every test run.
fn flush_metrics() {
    let Some(client) = sentry::Hub::current().client() else {
        return;
    };
    let started = std::time::Instant::now();
    let sent = client.flush(Some(FLUSH_TIMEOUT));
    // `debug`, so a normal run keeps its one line per request: the timing is
    // read with `RUST_LOG=debug` while the flush is new, and the request's own
    // `INFO` line is what a log query counts.
    tracing::debug!(
        sentry_flush_ms = started.elapsed().as_millis(),
        sent,
        "sentry: flushed the request's metrics"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentry::protocol::{Event, Request};

    /// A report keeps its route and its id and loses every header that
    /// authorizes a caller: the layer attaches the request's headers and
    /// `send_default_pii` does not take them back, so a crash on a signed-in
    /// route would otherwise ship a session token.
    #[test]
    fn a_report_carries_no_session_header() {
        let mut request = Request::default();
        request
            .headers
            .insert("authorization".to_owned(), "Bearer secret".to_owned());
        request
            .headers
            .insert("cookie".to_owned(), "sid=secret".to_owned());
        request
            .headers
            .insert("proxy-authorization".to_owned(), "Basic secret".to_owned());
        request
            .headers
            .insert("x-request-id".to_owned(), "abc123".to_owned());
        let event = Event {
            request: Some(request),
            ..Default::default()
        };

        let sent = strip_credentials(event).expect("an event is sent");
        let headers = sent.request.expect("the request is kept").headers;
        assert!(!headers.contains_key("authorization"), "a token was sent");
        assert!(
            !headers.contains_key("proxy-authorization"),
            "a proxy credential was sent"
        );
        assert!(!headers.contains_key("cookie"), "a cookie was sent");
        assert_eq!(
            headers.get("x-request-id").map(String::as_str),
            Some("abc123"),
            "the id is what makes the report findable"
        );
    }

    /// An event with no request — a panic report, an alert — is passed on
    /// untouched.
    #[test]
    fn a_report_without_a_request_is_passed_on() {
        assert!(strip_credentials(Event::default()).is_some());
    }

    /// The emergency stop is what an operator is paged for, so it arrives as an
    /// error an alert rule can match by tag, not by reading the wording.
    #[test]
    fn the_emergency_stop_is_tagged_for_a_rule() {
        let event = emergency_event("the relayer's daily loss limit is reached");
        assert_eq!(event.level, sentry::Level::Error);
        assert_eq!(
            event.tags.get("kind").map(String::as_str),
            Some("emergency_stop")
        );
        assert_eq!(
            event.message.as_deref(),
            Some("the relayer's daily loss limit is reached")
        );
    }
}
