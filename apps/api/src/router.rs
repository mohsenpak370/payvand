//! Route table: grouped by area, with the shared middleware applied once.

use axum::extract::Request;
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use sentry_tower::{NewSentryLayer, SentryHttpLayer};
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::AppState;
use crate::{
    admin, auth, config, discounts, faucet, handlers, push, reusable, shops, solana_pay, sponsor,
    subscription, waitlist, wallet,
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
    "/api/auth/wallet/challenge",
    "/api/auth/wallet/link",
    "/api/auth/wallet/signin",
    "/api/auth/wallet/unlink",
    "/api/me/transactions",
    "/api/config",
    "/api/payments",
    "/api/payments/watch",
    "/api/payments/{id}",
    "/api/reusable",
    "/api/reusable/{id}/invoice",
    "/api/solana-pay/icon.svg",
    "/api/solana-pay/{token}",
    "/api/sponsor",
    "/api/sponsor/prepare",
    "/api/sponsor/settle",
    "/api/sponsor/budget/prepare",
    "/api/sponsor/budget/settle",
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
    "/api/admin/shops",
    "/api/admin/shops/{id}",
    "/api/admin/products",
    "/api/admin/products/{id}",
    "/api/admin/discounts",
    "/api/admin/discounts/{id}",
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
    "/api/shops/{id}/menu",
    "/api/shops/{id}/invoice",
    "/api/shops/{id}/transactions",
    "/api/shops/{id}/transactions.csv",
    "/api/shops/{id}/receipt",
    "/api/shops/{id}/products",
    "/api/shops/{id}/categories",
    "/api/shops/{id}/categories/{name}",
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
        // headers that let the browser read it.
        .layer(axum::middleware::from_fn(crate::throttle::throttle))
        .layer(cors_layer())
        .layer(TraceLayer::new_for_http())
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
        .layer(axum::middleware::from_fn(security_headers))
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
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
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
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/wallet/challenge", post(wallet::challenge))
        .route("/api/auth/wallet/link", post(wallet::link))
        .route("/api/auth/wallet/signin", post(wallet::signin))
        .route("/api/auth/wallet/unlink", post(wallet::unlink))
        .route("/api/me/transactions", get(wallet::transactions))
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
}

fn reusable_routes() -> Router<AppState> {
    Router::<AppState>::new()
        // A code anyone can pay, as often as they like. The seller stores the
        // offer once; every visit mints a fresh one-time invoice from it, so two
        // payers never share an address the chain can only settle once.
        .route("/api/reusable", get(reusable::list).post(reusable::create))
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
        // The relayer that pays a token invoice's network fee and record rents
        // for a buyer who holds only the token. `info` is what the checkout
        // asks before it builds anything; `settle` signs only a message it has
        // rebuilt byte for byte.
        .route("/api/sponsor", get(sponsor::info))
        .route("/api/sponsor/prepare", post(sponsor::prepare))
        .route("/api/sponsor/settle", post(sponsor::settle))
        .route("/api/sponsor/budget/prepare", post(sponsor::prepare_budget))
        .route("/api/sponsor/budget/settle", post(sponsor::settle_budget))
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
        // Records: the seller-owned rows, read and corrected the way a
        // database console would.
        .route("/api/admin/shops", get(admin::list_shops))
        .route(
            "/api/admin/shops/{id}",
            patch(admin::update_shop).delete(admin::delete_shop),
        )
        .route("/api/admin/products", get(admin::list_products))
        .route(
            "/api/admin/products/{id}",
            patch(admin::update_product).delete(admin::delete_product),
        )
        .route("/api/admin/discounts", get(admin::list_codes))
        .route("/api/admin/discounts/{id}", delete(admin::delete_code))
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
        // The customer's side: the menu anyone with the shop's code can read,
        // and the invoice a buyer prices from it for themselves. Neither asks
        // for an account — a buyer scanning a counter code has none — and
        // neither trusts the request with a price.
        .route("/api/shops/{id}/menu", get(shops::menu))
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
            "/api/shops/{id}/categories/{name}",
            delete(shops::delete_category),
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
