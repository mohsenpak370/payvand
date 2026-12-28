//! Route table: grouped by area, with the shared middleware applied once.

use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{header, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use sentry_tower::{NewSentryLayer, SentryHttpLayer};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::Instrument;

use crate::AppState;
use crate::{
    admin, auth, badge_nft, config, discounts, faucet, handlers, notifications, progress, push,
    reusable, shops, solana_pay, sponsor, subscription, waitlist, wallet,
};

/// Every path in the router, in route order. A test compares this list to the
/// `.route(...)` calls so the two cannot drift. The public index and OpenAPI
/// document show a filtered subset; the admin routes stay live but are not
/// part of the advertised public contract.
pub(crate) const ROUTES: &[&str] = &[
    "/",
    "/health",
    "/api/health",
    "/api/ready",
    "/api/openapi.json",
    "/api/docs",
    "/api/auth/signup",
    "/api/auth/signin",
    "/api/auth/forgot-password",
    "/api/auth/reset-password",
    "/api/auth/signout",
    "/api/auth/me",
    "/api/auth/wallet/sign-in-input",
    "/api/auth/wallet/link",
    "/api/auth/wallet/link-ticket",
    "/api/auth/wallet/link-ticket/complete",
    "/api/auth/wallet/signin",
    "/api/auth/wallet/unlink",
    "/api/me/transactions",
    "/api/me/progress",
    "/api/me/progress/pages",
    "/api/me/progress/allowance",
    "/api/me/badge-nfts",
    "/api/me/badge-nfts/{badge}",
    "/api/me/notifications",
    "/api/me/notifications/{id}/read",
    "/api/me/notifications/read-all",
    "/api/wallet/sessions",
    "/api/wallet/sessions/{id}",
    "/api/wallet/sessions/{id}/answer",
    "/api/wallet/allowance-tickets",
    "/api/wallet/allowance-tickets/{ticket}",
    "/api/wallet/allowance-tickets/{ticket}/done",
    "/api/config",
    "/api/payments",
    "/api/payments/watch",
    "/api/payments/{id}",
    "/api/payments/{id}/code",
    "/api/reusable",
    "/api/reusable/{id}",
    "/api/reusable/{id}/invoice",
    "/api/solana-pay/icon.svg",
    "/api/solana-pay/{token}",
    "/api/solana-pay/{currency}/{token}",
    "/api/sponsor",
    "/api/sponsor/prepare",
    "/api/sponsor/settle",
    "/api/sponsor/budget/prepare",
    "/api/sponsor/budget/settle",
    "/api/sponsor/budget/close/prepare",
    "/api/sponsor/budget/close/settle",
    "/api/faucet",
    "/api/admin/stats",
    "/api/admin/funnel",
    "/api/admin/users",
    "/api/admin/users/{id}",
    "/api/admin/payments",
    "/api/admin/chain",
    "/api/admin/airdrops",
    "/api/admin/waitlist",
    "/api/admin/waitlist/{email}",
    "/api/admin/reports",
    "/api/admin/reports/{id}",
    "/api/admin/notifications",
    "/api/admin/shops",
    "/api/admin/shops/{id}",
    "/api/admin/shops/{id}/hidden",
    "/api/admin/products",
    "/api/admin/products/{id}",
    "/api/admin/discounts",
    "/api/admin/discounts/{id}",
    "/api/admin/progress/backfill",
    "/api/discounts",
    "/api/discounts/validate",
    "/api/discounts/use",
    "/api/discounts/{id}",
    "/api/waitlist",
    "/api/push/key",
    "/api/push/subscribe",
    "/api/push/unsubscribe",
    "/api/push/test",
    "/api/cron/allowance-nudge",
    "/api/shops",
    "/api/subscription",
    "/api/subscription/invoice",
    "/api/subscription/confirm",
    "/api/shops/{id}",
    "/api/shops/{id}/appearance",
    "/api/shops/{id}/menu",
    "/api/shops/{id}/quote",
    "/api/shops/{id}/invoice",
    "/api/shops/{id}/transactions",
    "/api/shops/{id}/transactions.csv",
    "/api/shops/{id}/refunds",
    "/api/shops/{id}/ratings",
    "/api/shops/{id}/reports",
    "/api/shops/{id}/receipt",
    "/api/shops/{id}/products",
    "/api/shops/{id}/categories",
    "/api/shops/{id}/categories/{name}",
    "/api/shops/{id}/discounts",
    "/api/shops/{id}/discounts/{discount_id}",
    "/api/shops/{id}/products/{product_id}",
    "/api/shops/{id}/products/{product_id}/variants",
    "/api/shops/{id}/products/{product_id}/variants/{variant_id}",
    "/api/shops/{id}/products/{product_id}/variants/{variant_id}/default",
];

/// The routes advertised at the API index and in the public OpenAPI document.
/// Admin endpoints remain in the router — the Nuxt admin page calls them — but
/// are internal operations, not part of the public developer contract.
pub(crate) fn public_routes() -> Vec<&'static str> {
    ROUTES
        .iter()
        .copied()
        .filter(|path| !path.starts_with("/api/admin/"))
        .collect()
}

pub fn build_router(state: AppState) -> Router {
    Router::<AppState>::new()
        .merge(meta_routes())
        .merge(auth_routes())
        .merge(quote_routes())
        .merge(reusable_routes())
        .merge(integration_routes())
        .merge(admin_routes())
        .merge(discount_routes())
        .merge(waitlist_routes())
        .merge(push_routes())
        .merge(shop_routes())
        // Inside the CORS layer on purpose: a 429 still has to carry the
        // headers that let the browser read it. It takes the state because the
        // counts live in the database, not in this process.
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::throttle::throttle,
        ))
        // Before the throttle, so an oversized request costs no database write,
        // and inside CORS, so the browser can read why it was refused. The
        // body limit is the backstop for a body that names no length.
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(axum::middleware::from_fn(size_limits))
        .layer(cors_layer())
        .layer(TraceLayer::new_for_http())
        // Above the trace layer, so its span is the parent of the request's own
        // and every log line below carries the id — and inside Sentry's, so the
        // id lands on the request's scope and not the process's.
        .layer(axum::middleware::from_fn(request_id))
        // Attaches this request to the Sentry scope, so a report made while it
        // runs carries the route instead of nothing. Left at the default: no
        // performance transaction, and no PII, which the layer reads from the
        // client's `send_default_pii`. Panics are captured by the SDK's own
        // panic hook, which the guard in `telemetry::init` keeps installed, and
        // a 5xx is reported where it is turned into a response
        // (`ApiError::into_response`).
        .layer(SentryHttpLayer::new())
        .layer(NewSentryLayer::new_from_top())
        // Outermost, so a refusal from any layer below still carries them.
        .layer(axum::middleware::from_fn(security_headers))
        .with_state(state)
}

/// The largest body any route reads. The biggest honest one is an admin notice
/// to 1000 accounts, about 40 KB; every field has its own, much smaller limit.
const MAX_BODY_BYTES: usize = 64 * 1024;

/// The longest path and query any route reads. The longest honest one is a
/// Solana Pay request from an older code, with a whole invoice in its path.
const MAX_URI_BYTES: usize = 8 * 1024;

/// Refuses a request that is too large before anything parses, stores or
/// compares what it carries, with an error body the web app can show.
async fn size_limits(request: Request, next: Next) -> Response {
    let uri_bytes = request
        .uri()
        .path_and_query()
        .map_or(0, |target| target.as_str().len());
    if uri_bytes > MAX_URI_BYTES {
        return too_large(StatusCode::URI_TOO_LONG, "That address is too long.");
    }
    let declared = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok());
    if declared.is_some_and(|bytes| bytes > MAX_BODY_BYTES) {
        return too_large(
            StatusCode::PAYLOAD_TOO_LARGE,
            "That request is too large. Shorten the text and try again.",
        );
    }
    next.run(request).await
}

fn too_large(status: StatusCode, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": message }))).into_response()
}

/// The router for an API that is up without its database: it has no state to
/// serve the real routes with, so every path answers 503. The CORS and header
/// layers stay, because a browser still has to be able to read the sentence.
pub(crate) fn unavailable_router() -> Router {
    Router::new()
        // Liveness is about the process, and the process is up, so it answers
        // here too. Readiness names the dependency that is missing, in the
        // words the real handler uses when its own check fails.
        .route("/health", get(handlers::health))
        .route("/api/health", get(handlers::health))
        .route("/api/ready", get(handlers::ready_unavailable))
        .fallback(service_unavailable)
        .layer(cors_layer())
        .layer(axum::middleware::from_fn(request_id))
        .layer(axum::middleware::from_fn(security_headers))
}

/// The header a request id travels in, in and out: a caller may send its own so
/// its trace and this deployment's log lines share one name for one request.
const REQUEST_ID_HEADER: &str = "x-request-id";

/// Longer than this is not an id, and only characters an id is made of are
/// echoed: the value lands in a response header and in every log line.
const MAX_REQUEST_ID: usize = 64;

/// Gives every request an id — the caller's own when it sent one this server can
/// echo, a fresh one otherwise — and puts it on the response. The id is also the
/// span every log line for the request is written in, and a tag on the Sentry
/// scope, so the three can be joined by it.
///
/// The same span carries the one line a log query counts — `method`, `route`,
/// `status` and `elapsed_ms`, the last measured until the handler hands back its
/// response. That is the per-route error rate and p95 (`plans/0020`, Task 5.2)
/// without a second vendor: the hosting reads these lines already. `route` is the
/// template the router matched, so an invoice address is not a new route in every
/// line; a request nothing matched keeps its own path, which is what a 404 is
/// worth counting by.
async fn request_id(request: Request, next: Next) -> Response {
    let id = inbound_id(&request).unwrap_or_else(crate::auth::random_id);
    crate::telemetry::tag_request(&id);
    // The template when the router matched one, the raw path otherwise. The log
    // keeps the raw path — a 404's own path is what you debug — but the metric
    // uses a bounded label, so a probe at random paths does not become a new
    // route in every series.
    let matched = request
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|matched| matched.as_str().to_owned());
    let route = matched
        .clone()
        .unwrap_or_else(|| request.uri().path().to_owned());
    let method = request.method().clone();
    let started = std::time::Instant::now();

    let span = tracing::info_span!("request", request_id = %id);
    let mut response = next.run(request).instrument(span.clone()).await;
    let status = response.status().as_u16();
    let elapsed = started.elapsed();
    tracing::info!(
        parent: &span,
        %method,
        %route,
        status,
        elapsed_ms = elapsed.as_millis(),
        "request"
    );
    crate::telemetry::record_request(
        matched.as_deref().unwrap_or("unmatched"),
        method.as_str(),
        status,
        elapsed,
    );
    // A validated id is a header value by construction — ascii letters, digits,
    // `-` and `_`, at most 64 of them — so the insert cannot be the reason a
    // response goes out without the one header this exists to add.
    response.headers_mut().insert(
        HeaderName::from_static(REQUEST_ID_HEADER),
        HeaderValue::from_str(&id).expect("a validated request id is a header value"),
    );
    response
}

/// The caller's id when it sent one that can be safely echoed, and nothing
/// when it did not: a value with a space or a newline in it is not an id, and
/// one that long is not either.
fn inbound_id(request: &Request) -> Option<String> {
    let value = request
        .headers()
        .get(REQUEST_ID_HEADER)?
        .to_str()
        .ok()?
        .trim();
    let usable = !value.is_empty()
        && value.len() <= MAX_REQUEST_ID
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    usable.then(|| value.to_string())
}

/// Says what is true — up, but without its database — in a body a client can
/// show, and 503 so a load balancer keeps this instance out of rotation.
async fn service_unavailable() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(serde_json::json!({
            "error": "The service is up but its database is not reachable. Try again in a moment."
        })),
    )
}

/// The local Nuxt dev server, by both names a browser reaches it under. Always
/// allowed: a checkout on a laptop must work without a deployment setting.
const DEV_ORIGINS: [&str; 2] = ["http://localhost:3000", "http://127.0.0.1:3000"];

/// Where a browser may call the API from: the deployed web app — the same
/// `FRONTEND_BASE_URL` emailed links point at — and the local dev server. A
/// preview deployment whose origin nobody registered opens the door with
/// `CORS_ALLOW_ANY=1`; production should not set it.
fn cors_layer() -> CorsLayer {
    let cors = CorsLayer::new()
        // PATCH is how a shop and a product are edited, so it has to be here or
        // the browser refuses the request before it is sent.
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::DELETE])
        // `x-poll-token` is how the app reads a wallet session's answer
        // (plan 0022); without it here the browser drops the header and every
        // poll looks like an unknown session.
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            header::HeaderName::from_static("x-poll-token"),
        ])
        // A cross-origin export needs both to reach the page: the file name a
        // browser saves under, and whether the range was cut.
        .expose_headers([
            header::CONTENT_DISPOSITION,
            header::HeaderName::from_static("x-export-truncated"),
        ]);
    if allow_any_origin() {
        return cors.allow_origin(Any);
    }
    cors.allow_origin(AllowOrigin::list(allowed_origins()))
}

fn allow_any_origin() -> bool {
    matches!(
        std::env::var("CORS_ALLOW_ANY").as_deref(),
        Ok("1" | "true" | "yes")
    )
}

fn allowed_origins() -> Vec<HeaderValue> {
    DEV_ORIGINS
        .iter()
        .copied()
        .map(str::to_owned)
        .chain(std::iter::once(crate::auth::frontend_base_url()))
        .filter_map(|origin| origin.parse().ok())
        .collect()
}

/// Headers every answer carries, including the errors and the preflights:
/// no MIME sniffing, no referrer to another site, and HTTPS-only for a year.
/// The API reference also refuses to be framed, or a page could hide the real
/// one behind a lookalike and read what a visitor types into it.
async fn security_headers(request: Request, next: Next) -> Response {
    let docs = request.uri().path() == "/api/docs";
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000"),
    );
    if docs {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("frame-ancestors 'none'"),
        );
    }
    response
}

fn meta_routes() -> Router<AppState> {
    Router::<AppState>::new()
        .route("/", get(handlers::index))
        .route("/health", get(handlers::health))
        .route("/api/health", get(handlers::health))
        // Whether this instance can serve: one query against the database, and
        // the age of the last config read rather than a cluster read.
        .route("/api/ready", get(handlers::ready))
        // The interactive API reference and the document it renders. Static,
        // embedded at compile time, so they cost a handler and no storage.
        .route("/api/openapi.json", get(handlers::openapi))
        .route("/api/docs", get(handlers::docs))
}

fn auth_routes() -> Router<AppState> {
    Router::<AppState>::new()
        .route("/api/auth/signup", post(auth::signup))
        .route("/api/auth/signin", post(auth::signin))
        .route("/api/auth/forgot-password", post(auth::forgot_password))
        .route("/api/auth/reset-password", post(auth::reset_password))
        .route("/api/auth/signout", post(auth::signout))
        .route("/api/auth/me", get(auth::me).patch(auth::update_me))
        .route(
            "/api/auth/wallet/sign-in-input",
            post(wallet::sign_in_input),
        )
        .route("/api/auth/wallet/link", post(wallet::link))
        .route("/api/auth/wallet/link-ticket", post(wallet::issue_ticket))
        .route(
            "/api/auth/wallet/link-ticket/complete",
            post(wallet::link_with_ticket),
        )
        .route("/api/auth/wallet/signin", post(wallet::signin))
        .route("/api/auth/wallet/unlink", post(wallet::unlink))
        .route("/api/me/transactions", get(wallet::transactions))
        // Plan 0034: the signed-in account's private XP, level and badges.
        .route("/api/me/progress", get(progress::progress))
        // Reports toward a badge. Neither gives XP.
        .route("/api/me/progress/pages", post(progress::report_page))
        .route(
            "/api/me/progress/allowance",
            post(progress::report_allowance),
        )
        // The NFT of an earned badge, sent to the linked wallet once.
        .route("/api/me/badge-nfts", get(badge_nft::status))
        .route("/api/me/badge-nfts/{badge}", post(badge_nft::claim))
        .route("/api/me/notifications", get(notifications::list))
        .route(
            "/api/me/notifications/read-all",
            post(notifications::mark_all_read),
        )
        .route(
            "/api/me/notifications/{id}/read",
            post(notifications::mark_read),
        )
        // Plan 0022: the answer a wallet gives in one browser, waiting for the
        // app in another. The app keeps the key; only digests and the sealed
        // answer live here.
        .route("/api/wallet/sessions", post(wallet::session_create))
        .route("/api/wallet/sessions/{id}", get(wallet::session_poll))
        .route(
            "/api/wallet/sessions/{id}/answer",
            post(wallet::session_answer),
        )
        // Plan 0030: the installed app's allowance key, approved from the
        // wallet's own browser. The ticket names the account; the wallet signs.
        .route(
            "/api/wallet/allowance-tickets",
            post(wallet::allowance_ticket_issue),
        )
        .route(
            "/api/wallet/allowance-tickets/{ticket}",
            get(wallet::allowance_ticket_read),
        )
        .route(
            "/api/wallet/allowance-tickets/{ticket}/done",
            post(wallet::allowance_ticket_done),
        )
}

fn quote_routes() -> Router<AppState> {
    Router::<AppState>::new()
        // The numbers a quote needs — the fee policy, the mint addresses and the
        // cluster's rent minimums — read from the cluster once and cached for a
        // minute, so a browser tab does not read devnet for its own pricing.
        .route("/api/config", get(config::config))
        .route("/api/payments", post(handlers::create_payment))
        .route("/api/payments/watch", post(handlers::watch_payments))
        .route("/api/payments/{id}", get(handlers::get_payment))
        .route("/api/payments/{id}/code", get(handlers::payment_code))
}

fn reusable_routes() -> Router<AppState> {
    Router::<AppState>::new()
        // A code anyone can pay, as often as they like. The seller stores the
        // offer once; every visit mints a fresh one-time invoice from it, so two
        // payers never share an address the chain can only settle once.
        .route("/api/reusable", get(reusable::list).post(reusable::create))
        .route("/api/reusable/{id}", delete(reusable::delete))
        .route("/api/reusable/{id}/invoice", post(reusable::invoice))
}

fn integration_routes() -> Router<AppState> {
    Router::<AppState>::new()
        // Solana Pay transaction request: a wallet scans the QR, asks for a
        // transaction and signs it. GET is the metadata half of the spec.
        .route("/api/solana-pay/icon.svg", get(solana_pay::icon))
        .route(
            "/api/solana-pay/{token}",
            get(solana_pay::info).post(solana_pay::transaction),
        )
        // The same request in the currency the buyer picked on the page.
        .route(
            "/api/solana-pay/{currency}/{token}",
            get(solana_pay::info_in).post(solana_pay::transaction_in),
        )
        // The relayer that pays a token invoice's network fee and record rents
        // for a buyer who holds only the token. `info` is what the checkout
        // asks before it builds anything; `settle` signs only a message it has
        // rebuilt byte for byte.
        .route("/api/sponsor", get(sponsor::info))
        .route("/api/sponsor/prepare", post(sponsor::prepare))
        .route("/api/sponsor/settle", post(sponsor::settle))
        .route("/api/sponsor/budget/prepare", post(sponsor::prepare_budget))
        .route("/api/sponsor/budget/settle", post(sponsor::settle_budget))
        // Closing an allowance hands the buyer their own deposit back, and
        // Payvand pays that signature's fee too: the same relayer-first flow,
        // bounded by its own small daily caps.
        .route(
            "/api/sponsor/budget/close/prepare",
            post(sponsor::prepare_budget_close),
        )
        .route(
            "/api/sponsor/budget/close/settle",
            post(sponsor::settle_budget_close),
        )
        // Devnet starter tokens for a newly linked wallet: the balance check
        // and the one claim per account, from the deployment's own treasury.
        .route("/api/faucet", get(faucet::status).post(faucet::claim))
}

fn admin_routes() -> Router<AppState> {
    Router::<AppState>::new()
        .route("/api/admin/stats", get(admin::stats))
        .route("/api/admin/funnel", get(admin::funnel))
        .route("/api/admin/users", get(admin::list_users))
        .route("/api/admin/users/{id}", delete(admin::delete_user))
        .route("/api/admin/payments", get(admin::list_payments))
        // The deployment's accounts and server wallets, and what the faucet sent.
        .route("/api/admin/chain", get(admin::chain))
        .route("/api/admin/airdrops", get(admin::airdrops))
        .route("/api/admin/waitlist", get(admin::waitlist))
        .route(
            "/api/admin/waitlist/{email}",
            delete(admin::remove_waitlist),
        )
        // Reports: complaints about shops, read and cleared by an operator. The
        // route that takes them is `POST /api/shops/{id}/reports`.
        .route("/api/admin/reports", get(admin::list_reports))
        .route(
            "/api/admin/reports/{id}",
            patch(admin::set_report_handled).delete(admin::delete_report),
        )
        // Internal-only notices an admin writes to selected accounts or all.
        .route("/api/admin/notifications", post(notifications::admin_send))
        // Records: the seller-owned rows, read and corrected the way a
        // database console would.
        .route("/api/admin/shops", get(admin::list_shops))
        .route(
            "/api/admin/shops/{id}",
            patch(admin::update_shop).delete(admin::delete_shop),
        )
        .route(
            "/api/admin/shops/{id}/hidden",
            patch(admin::set_shop_hidden),
        )
        .route("/api/admin/products", get(admin::list_products))
        .route(
            "/api/admin/products/{id}",
            patch(admin::update_product).delete(admin::delete_product),
        )
        .route("/api/admin/discounts", get(admin::list_codes))
        .route("/api/admin/discounts/{id}", delete(admin::delete_code))
        // Idempotent progress backfill from existing rows.
        .route(
            "/api/admin/progress/backfill",
            post(admin::backfill_progress),
        )
}

fn discount_routes() -> Router<AppState> {
    Router::<AppState>::new()
        .route(
            "/api/discounts",
            get(discounts::list).post(discounts::create),
        )
        .route("/api/discounts/validate", post(discounts::validate))
        .route("/api/discounts/use", post(discounts::use_code))
        .route("/api/discounts/{id}", delete(discounts::delete))
}

fn waitlist_routes() -> Router<AppState> {
    Router::<AppState>::new()
        // Sellers who want to take real payments, before they have an account.
        .route("/api/waitlist", post(waitlist::join))
}

fn push_routes() -> Router<AppState> {
    Router::<AppState>::new()
        // Push notifications: the VAPID public key the browser subscribes
        // with, this device's subscription, a test send, and the daily cron
        // that reminds people their allowance reset unrefilled.
        .route("/api/push/key", get(push::key))
        .route("/api/push/subscribe", post(push::subscribe))
        .route("/api/push/unsubscribe", post(push::unsubscribe))
        .route("/api/push/test", post(push::test))
        .route("/api/cron/allowance-nudge", get(push::nudge))
}

fn shop_routes() -> Router<AppState> {
    Router::<AppState>::new()
        // The seller's shops and their catalogues. A shop id is part of every
        // product path, and ownership is checked on each one.
        .route("/api/shops", get(shops::list).post(shops::create))
        // The shops subscription: the plan's three prices and the account's
        // period, the invoice that pays for one, and the confirmation that
        // records it once the cluster says the invoice settled.
        .route("/api/subscription", get(subscription::status))
        .route(
            "/api/subscription/invoice",
            post(subscription::create_invoice),
        )
        .route("/api/subscription/confirm", post(subscription::confirm))
        .route("/api/shops/{id}", get(shops::get).patch(shops::update))
        // The customer page's look: its surface style, accent colour, typeface
        // and menu layout. Kept apart from the shop's details so saving a look
        // never touches pricing or a half-typed name.
        .route(
            "/api/shops/{id}/appearance",
            patch(shops::update_appearance),
        )
        // The customer's side: the menu anyone with the shop's code can read,
        // and the invoice a buyer prices from it for themselves. Neither asks
        // for an account — a buyer scanning a counter code has none — and
        // neither trusts the request with a price.
        .route("/api/shops/{id}/menu", get(shops::menu))
        .route("/api/shops/{id}/quote", post(shops::shop_quote))
        .route("/api/shops/{id}/invoice", post(shops::shop_invoice))
        // The payments this shop took: a share of the wallet's history, and the
        // same settlements as a file the seller can hand to a bookkeeper.
        .route(
            "/api/shops/{id}/transactions",
            get(wallet::shop_transactions),
        )
        .route(
            "/api/shops/{id}/transactions.csv",
            get(wallet::shop_transactions_csv),
        )
        // Plan 0023: a seller returns a settled shop payment from their own
        // wallet; the API records it once the transfer is confirmed on chain.
        .route("/api/shops/{id}/refunds", post(crate::refunds::refund))
        // A buyer's 1 to 5 stars for the shop, given with the paid invoice as
        // proof. No account, because a buyer scanning a counter code has none.
        .route("/api/shops/{id}/ratings", post(shops::rate))
        // A visitor's report about this shop — fraud, abuse, anything wrong. No
        // account, for the same reason as the rating: a buyer at the counter
        // has none.
        .route("/api/shops/{id}/reports", post(shops::report))
        // The buyer's own record of a payment: plain text to an address they
        // type after paying, built from the invoice's row rather than from the
        // request. No account, because a buyer scanning a counter code has none.
        .route("/api/shops/{id}/receipt", post(crate::receipts::receipt))
        .route("/api/shops/{id}/products", post(shops::create_product))
        .route(
            "/api/shops/{id}/categories",
            get(shops::categories).post(shops::add_category),
        )
        .route(
            "/api/shops/{id}/discounts",
            get(discounts::list_shop_discounts).post(discounts::create_shop_discount),
        )
        .route(
            "/api/shops/{id}/discounts/{discount_id}",
            patch(discounts::update_shop_discount).delete(discounts::delete_shop_discount),
        )
        .route(
            "/api/shops/{id}/categories/{name}",
            patch(shops::rename_category).delete(shops::delete_category),
        )
        .route(
            "/api/shops/{id}/products/{product_id}",
            get(shops::get_product)
                .patch(shops::update_product)
                .delete(shops::delete_product),
        )
        // A product's options: each variant is a row in the menu and a choice
        // on the payment page, priced by the default when it has no price.
        .route(
            "/api/shops/{id}/products/{product_id}/variants",
            post(shops::create_variant),
        )
        .route(
            "/api/shops/{id}/products/{product_id}/variants/{variant_id}",
            patch(shops::update_variant).delete(shops::delete_variant),
        )
        .route(
            "/api/shops/{id}/products/{product_id}/variants/{variant_id}/default",
            post(shops::set_default_variant),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    use std::path::PathBuf;

    /// The grouped routers merged into one app, over a fresh database.
    async fn test_app() -> (Router, PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "payvand-router-test-{}.db",
            crate::auth::random_id()
        ));
        let db = libsql::Builder::new_local(&path)
            .build()
            .await
            .expect("temp db");
        crate::db::migrate(&db).await.expect("migrate");
        let app = build_router(AppState {
            db: std::sync::Arc::new(db),
        });
        (app, path)
    }

    async fn get(app: &Router, uri: &str, origin: Option<&str>) -> axum::http::Response<Body> {
        let mut request = Request::builder().uri(uri);
        if let Some(origin) = origin {
            request = request.header(header::ORIGIN, origin);
        }
        app.clone()
            .oneshot(request.body(Body::empty()).expect("request"))
            .await
            .expect("response")
    }

    fn header_of_id(response: &axum::http::Response<Body>) -> Option<String> {
        header_of(response, HeaderName::from_static(REQUEST_ID_HEADER))
    }

    fn header_of(
        response: &axum::http::Response<Body>,
        name: header::HeaderName,
    ) -> Option<String> {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
    }

    /// The grouped routers still merge into one working app: a duplicate route
    /// would panic here rather than in production.
    #[tokio::test]
    async fn merged_routes_serve_public_endpoints() {
        let (app, path) = test_app().await;
        for uri in [
            "/health",
            "/api/health",
            "/",
            "/api/docs",
            "/api/openapi.json",
        ] {
            let response = get(&app, uri, None).await;
            assert_eq!(response.status(), StatusCode::OK, "{uri}");
        }
        std::fs::remove_file(path).expect("cleanup");
    }

    /// A page on another site gets no `Access-Control-Allow-Origin`, so the
    /// browser withholds the answer from it.
    #[tokio::test]
    async fn an_unlisted_origin_gets_no_cors_answer() {
        // `CORS_ALLOW_ANY` is a local convenience; this is about the default.
        if allow_any_origin() {
            return;
        }
        let (app, path) = test_app().await;
        let response = get(&app, "/health", Some("https://lookalike.example")).await;
        assert_eq!(
            header_of(&response, header::ACCESS_CONTROL_ALLOW_ORIGIN),
            None
        );
        std::fs::remove_file(path).expect("cleanup");
    }

    /// The dev server's origins are always allowed, so a checkout on a laptop
    /// works without a deployment setting.
    #[tokio::test]
    async fn the_local_dev_origin_is_allowed() {
        let (app, path) = test_app().await;
        for origin in DEV_ORIGINS {
            let response = get(&app, "/health", Some(origin)).await;
            assert_eq!(
                header_of(&response, header::ACCESS_CONTROL_ALLOW_ORIGIN),
                Some(origin.to_owned())
            );
        }
        std::fs::remove_file(path).expect("cleanup");
    }

    /// Every answer carries them, a refusal as much as a handler's.
    #[tokio::test]
    async fn every_answer_carries_the_security_headers() {
        let (app, path) = test_app().await;
        for uri in ["/health", "/nope"] {
            let response = get(&app, uri, None).await;
            assert_eq!(
                header_of(&response, header::X_CONTENT_TYPE_OPTIONS).as_deref(),
                Some("nosniff"),
                "{uri}"
            );
            assert_eq!(
                header_of(&response, header::REFERRER_POLICY).as_deref(),
                Some("strict-origin-when-cross-origin"),
                "{uri}"
            );
            assert_eq!(
                header_of(&response, header::STRICT_TRANSPORT_SECURITY).as_deref(),
                Some("max-age=31536000"),
                "{uri}"
            );
        }
        std::fs::remove_file(path).expect("cleanup");
    }

    /// Every response names its request: a caller that sent an id it can be
    /// trusted to have made keeps it, and anything else is replaced rather than
    /// echoed into a header and a log line.
    #[tokio::test]
    async fn every_response_carries_a_request_id() {
        let (app, path) = test_app().await;

        let first = header_of_id(&get(&app, "/health", None).await).expect("a minted id");
        assert_eq!(first.len(), 32, "an id is 16 random bytes in hex");
        let second = header_of_id(&get(&app, "/health", None).await).expect("a minted id");
        assert_ne!(first, second, "two requests do not share an id");

        let sent = |value: &'static str| {
            Request::builder()
                .uri("/health")
                .header(REQUEST_ID_HEADER, value)
                .body(Body::empty())
                .expect("request")
        };
        let response = app
            .clone()
            .oneshot(sent("trace-abc_123"))
            .await
            .expect("response");
        assert_eq!(header_of_id(&response).as_deref(), Some("trace-abc_123"));

        let response = app
            .clone()
            .oneshot(sent("not an id"))
            .await
            .expect("response");
        let replaced = header_of_id(&response).expect("an id");
        assert_ne!(replaced, "not an id");
        assert!(
            !replaced.contains(' '),
            "a value that is not an id reached the header: {replaced}"
        );

        std::fs::remove_file(path).expect("cleanup");
    }

    fn waitlist_post(body: String, declare_length: bool) -> Request<Body> {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/api/waitlist")
            .header(header::ORIGIN, DEV_ORIGINS[0])
            .header(header::CONTENT_TYPE, "application/json");
        if declare_length {
            request = request.header(header::CONTENT_LENGTH, body.len());
        }
        request.body(Body::from(body)).expect("request")
    }

    /// A huge body is refused whether or not it says how long it is, and the
    /// browser can still read the refusal.
    #[tokio::test]
    async fn an_oversized_body_is_refused() {
        let (app, path) = test_app().await;
        let huge = format!(r#"{{"email":"{}"}}"#, "a".repeat(MAX_BODY_BYTES));
        for declare_length in [true, false] {
            let response = app
                .clone()
                .oneshot(waitlist_post(huge.clone(), declare_length))
                .await
                .expect("response");
            assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
            assert!(header_of(&response, header::ACCESS_CONTROL_ALLOW_ORIGIN).is_some());
        }

        // Exactly at the limit still reaches the handler.
        let email = r#"{"email":"seller@example.com"}"#;
        let padded = format!("{email}{}", " ".repeat(MAX_BODY_BYTES - email.len()));
        let response = app
            .clone()
            .oneshot(waitlist_post(padded, true))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        std::fs::remove_file(path).expect("cleanup");
    }

    #[tokio::test]
    async fn an_overlong_address_is_refused() {
        let (app, path) = test_app().await;
        let fits = format!("/health?q={}", "a".repeat(MAX_URI_BYTES - 10));
        assert_eq!(get(&app, &fits, None).await.status(), StatusCode::OK);
        let response = get(&app, &format!("{fits}a"), None).await;
        assert_eq!(response.status(), StatusCode::URI_TOO_LONG);
        std::fs::remove_file(path).expect("cleanup");
    }

    /// The reference page cannot be put in a frame and read through.
    #[tokio::test]
    async fn the_docs_page_refuses_to_be_framed() {
        let (app, path) = test_app().await;
        let response = get(&app, "/api/docs", None).await;
        assert_eq!(
            header_of(&response, header::CONTENT_SECURITY_POLICY).as_deref(),
            Some("frame-ancestors 'none'")
        );
        std::fs::remove_file(path).expect("cleanup");
    }
}
