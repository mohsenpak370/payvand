//! Vercel Rust runtime entrypoint: mounts the shared router behind
//! `VercelLayer` so the whole API is served by one serverless function.
//!
//! `@vercel/rust` zero-config deploys `src/main.rs`; the local dev server
//! lives in `src/bin/server.rs` (`pnpm api` → `cargo run --bin server`).

use payvand_server::app;
use tower::ServiceBuilder;
use vercel_runtime::axum::VercelLayer;
use vercel_runtime::Error;

#[tokio::main]
async fn main() -> Result<(), Error> {
    // The same lines a local run writes: this binary has no other place to log
    // to, and the platform reads stderr.
    payvand_server::telemetry::init_logging();
    tracing::info!("[axum] entrypoint starting");
    // Held for the process's lifetime: dropping the guard flushes the transport.
    let _sentry = payvand_server::telemetry::init();
    let router = app().await;
    // Built either way: without a database it answers 503 on every route.
    tracing::info!("[axum] router built");
    let service = ServiceBuilder::new()
        .layer(VercelLayer::new())
        .service(router);

    tracing::info!("[axum] handing off to vercel_runtime");
    vercel_runtime::run(service).await
}
