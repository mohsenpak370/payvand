//! Axum router shared by the local server and the Vercel function.

pub mod admin;
pub mod auth;
pub mod badge_nft;
pub mod config;
pub mod db;
pub mod discounts;
pub mod email;
pub mod faucet;
mod format;
pub mod notifications;
pub mod payments;
pub mod progress;
pub mod push;
mod push_budget;
pub mod push_payments;
pub mod rate_limit;
pub mod receipts;
pub mod refunds;
pub mod reusable;
pub mod shops;
pub mod solana_pay;
mod spl;
pub mod sponsor;
pub mod subscription;
pub mod telemetry;
pub mod waitlist;
pub mod wallet;

mod handlers;
mod router;
mod throttle;

#[cfg(test)]
mod tests;

pub use router::build_router;

use axum::Router;
use libsql::Database;
use solana_sdk::signer::keypair::Keypair;
use std::sync::Arc;
use std::time::Duration;

/// How many times reaching the database is tried before the API gives up and
/// comes up answering 503. A cold start can lose a race with the network; two
/// short waits are cheaper than a dead deployment.
const REACH_ATTEMPTS: u32 = 3;

/// The wait after the first failed attempt, growing by the attempt number:
/// 250 ms, then 500 ms. A database that is really down is reported in under a
/// second.
const RETRY_BACKOFF: Duration = Duration::from_millis(250);

/// Everything a handler needs. The database handle is shared; libSQL opens
/// connections from it cheaply.
#[derive(Clone)]
pub struct AppState {
    pub db: db::SharedDb,
}

/// A server-held keypair from the environment: the solana CLI's JSON array of
/// 64 bytes, or the same bytes base58 encoded. Absent or unreadable is `None`,
/// never a panic — a misconfigured variable disables a feature instead of
/// taking the API down.
pub(crate) fn keypair_from_env(name: &str) -> Option<Keypair> {
    let raw = std::env::var(name).ok()?;
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.starts_with('[') {
        let bytes: Vec<u8> = serde_json::from_str(raw).ok()?;
        return Keypair::try_from(bytes.as_slice()).ok();
    }
    // Decoded here rather than with `from_base58_string`, which panics on a
    // malformed secret.
    let bytes = bs58::decode(raw).into_vec().ok()?;
    Keypair::try_from(bytes.as_slice()).ok()
}

/// Opens the database, runs the idempotent migrations and builds the router.
///
/// A database that cannot be reached is retried, and if it still cannot be
/// reached the API comes up answering 503 on every route: the process is up,
/// and what it says is true. A migration that fails once the database answers
/// is a schema bug, and still panics before anything is served.
pub async fn app() -> Router {
    let Some(database) = open_reachable().await else {
        tracing::warn!("[db] no database: every route will answer 503");
        return router::unavailable_router();
    };
    db::migrate(&database)
        .await
        .expect("the database answers but could not be migrated");
    build_router(AppState {
        db: Arc::new(database),
    })
}

/// Opens the database and proves it answers, retrying a few times.
///
/// libSQL opens lazily: `open()` and even `connect()` return without touching
/// the network, and a refused host only shows up on a statement. So the proof
/// is one `SELECT 1`, which is also what makes the 503 worth sending — the
/// process really is up and the dependency really is not.
async fn open_reachable() -> Option<Database> {
    for attempt in 1..=REACH_ATTEMPTS {
        match reachable_once().await {
            Ok(database) => return Some(database),
            Err(error) => {
                tracing::warn!(attempt, attempts = REACH_ATTEMPTS, %error, "[db] the database did not answer");
                if attempt < REACH_ATTEMPTS {
                    tokio::time::sleep(RETRY_BACKOFF * attempt).await;
                }
            }
        }
    }
    None
}

async fn reachable_once() -> Result<Database, db::DbError> {
    let database = db::open().await?;
    let connection = database.connect()?;
    // Stepped, not just prepared: a lazy cursor would prove nothing.
    let mut rows = connection.query("SELECT 1", ()).await?;
    if rows.next().await?.is_none() {
        return Err(db::DbError::new(
            "the database answered nothing to SELECT 1",
        ));
    }
    Ok(database)
}
