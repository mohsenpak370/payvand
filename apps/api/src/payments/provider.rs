//! When the RPC provider is the problem, and what to do about it.
//!
//! A provider's failures are the ones another endpoint can answer: a rate
//! limit, a refusal, a month of compute units already spent, a connection that
//! never opened. The chain's answers are not: an instruction that failed, a
//! blockhash the node never saw, a request it rejected. Falling back on those
//! would hide a real failure behind a second round trip — and on a send it would
//! suggest the transaction was not accepted when the cluster had a verdict.
//!
//! The fallback is transport-level only. The configured endpoint stays the
//! identity a payment code, a cache key and a `settled_payments` row record;
//! the fallback merely *answers* the request (`plans/0013-alchemy-rpc.md`).

use std::fmt::Display;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

use solana_signature::Signature;

use super::config::{fallback_rpc_url, redact_endpoint};

/// How long the primary is skipped after a throughput refusal. Short enough
/// that a paced burst resumes on its own, long enough that a burst of buyers
/// does not each pay a refused round trip.
const THROUGHPUT_COOLDOWN_SECS: i64 = 60;

/// How long it is skipped after a refusal that will not clear by itself: a
/// forbidden key, or a month whose compute units are gone.
const QUOTA_COOLDOWN_SECS: i64 = 15 * 60;

/// The instant (unix seconds) the primary may be tried again. `0` is closed.
static OPEN_UNTIL: AtomicI64 = AtomicI64::new(0);

/// Whether the process has already said it is falling back, so the transition is
/// logged once instead of on every request behind it.
static ANNOUNCED: AtomicBool = AtomicBool::new(false);

/// Answers the chain gave, which another endpoint would give again.
///
/// `already processed` belongs here and not with the provider failures: a
/// resend that finds the transaction there is an acceptance, not a refusal, and
/// the caller decides what it means.
const CHAIN_MARKERS: &[&str] = &[
    "instructionerror",
    "blockhashnotfound",
    "alreadyprocessed",
    "already been processed",
    "already been confirmed",
    "invalid param",
    "custom program error",
    "insufficient funds",
    "accountnotfound",
    "invalidsignature",
];

/// Refusals that name the provider rather than the chain.
const PROVIDER_MARKERS: &[&str] = &[
    "429",
    "too many requests",
    "rate limit",
    "rate-limit",
    "capacity",
    "quota",
    "compute units",
    "credit",
    "403",
    "forbidden",
    "unauthorized",
    "401",
    "timed out",
    "timeout",
    "error sending request",
    "connection refused",
    "connection reset",
    "dns error",
    "502",
    "503",
    "504",
    "service unavailable",
    "bad gateway",
];

/// A message with every URL's path removed, so an error's own text can be
/// logged: a transport error quotes the URL it failed to reach, and a provider's
/// URL carries its API key.
pub(crate) fn redact_urls(text: &str) -> String {
    text.split_whitespace()
        .map(redact_url_in_word)
        .collect::<Vec<_>>()
        .join(" ")
}

/// One whitespace-separated token, with any URL inside it reduced to its
/// origin. Errors wrap URLs in brackets, so the URL rarely fills the token.
fn redact_url_in_word(word: &str) -> String {
    let Some(start) = word.find("http") else {
        return word.to_string();
    };
    let rest = &word[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || matches!(c, ')' | '>' | '"' | '\'' | ','))
        .unwrap_or(rest.len());
    format!(
        "{}{}{}",
        &word[..start],
        redact_endpoint(&rest[..end]),
        &rest[end..]
    )
}

/// Whether a send's refusal means the bytes are already on the cluster.
///
/// The same signed transaction sent twice is one transaction, so this is an
/// acceptance: the fallback answering it has nothing left to do.
pub(crate) fn already_processed(message: &str) -> bool {
    let message = message.to_lowercase();
    [
        "already been processed",
        "already processed",
        "alreadyprocessed",
        "already been confirmed",
    ]
    .iter()
    .any(|marker| message.contains(marker))
}

/// Sends the bytes as they were signed: once, and again on the fallback when the
/// provider refused the first attempt.
///
/// The bytes carry their own signature, so the retry is the *same* transaction
/// rather than a second one — nothing here rebuilds, re-signs or re-quotes — and
/// an "already processed" answer, from either endpoint, is that transaction
/// having landed. `known` is the signature the bytes were signed with, which is
/// what such an answer means.
pub(crate) async fn send_with_fallback<F, Fut>(
    cluster: &str,
    endpoint: &str,
    known: Signature,
    call: F,
) -> Result<Signature, String>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<Signature, String>>,
{
    match with_fallback(cluster, endpoint, call).await {
        Ok(signature) => Ok(signature),
        Err(reason) if already_processed(&reason) => Ok(known),
        Err(reason) => Err(reason),
    }
}

/// Whether the other endpoint can plausibly fix this failure.
pub(crate) fn is_provider_unavailable(message: &str) -> bool {
    let message = message.to_lowercase();
    // A transport failure the client then *describes* as a missing account is
    // still the provider's: an HTTP status in the text means the request never
    // reached the chain's answer. Without this, a 401 from a key that ran out
    // reads as `AccountNotFound` and no fallback is ever tried — the failure a
    // live forced-failure run against a bad key found.
    if message.contains("http status client error")
        || message.contains("http status server error")
        || message.contains("error sending request")
        || message.contains("error decoding response body")
    {
        return true;
    }
    // A chain answer wins over any provider-looking word inside it: a program's
    // own error text is free to say anything, including "rate limit".
    if CHAIN_MARKERS.iter().any(|marker| message.contains(marker)) {
        return false;
    }
    PROVIDER_MARKERS
        .iter()
        .any(|marker| message.contains(marker))
}

/// Whether a refusal is a spent allowance rather than pacing: the cooldown for
/// the first is long, because waiting a minute does not bring the month back.
fn is_exhaustion(message: &str) -> bool {
    let message = message.to_lowercase();
    [
        "monthly",
        "quota",
        "credit",
        "compute units",
        "403",
        "forbidden",
        "unauthorized",
    ]
    .iter()
    .any(|marker| message.contains(marker))
}

/// Whether the primary is currently being skipped.
pub(crate) fn provider_open() -> bool {
    OPEN_UNTIL.load(Ordering::Relaxed) > crate::auth::unix_now()
}

/// Whether the endpoint is this machine's own validator.
fn is_local(endpoint: &str) -> bool {
    url::Url::parse(endpoint.trim())
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_ascii_lowercase))
        .is_some_and(|host| matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1" | "[::1]"))
}

/// Records a provider failure and opens the breaker for the matching cooldown.
fn note_failure(message: &str, endpoint: &str) {
    let cooldown = if is_exhaustion(message) {
        QUOTA_COOLDOWN_SECS
    } else {
        THROUGHPUT_COOLDOWN_SECS
    };
    OPEN_UNTIL.store(crate::auth::unix_now() + cooldown, Ordering::Relaxed);
    if !ANNOUNCED.swap(true, Ordering::Relaxed) {
        // The origin, never the URL, and the class of refusal rather than its
        // text: a provider's path carries its key, and its message can quote
        // the request it refused.
        tracing::warn!(
            provider = %redact_endpoint(endpoint),
            cooldown_secs = cooldown,
            reason = if is_exhaustion(message) { "exhausted" } else { "pacing" },
            "rpc provider falling back"
        );
    }
}

/// Records that the primary answered, closing the breaker if it was open.
fn note_success(endpoint: &str) {
    OPEN_UNTIL.store(0, Ordering::Relaxed);
    if ANNOUNCED.swap(false, Ordering::Relaxed) {
        tracing::info!(
            provider = %redact_endpoint(endpoint),
            "rpc provider recovered"
        );
    }
}

/// Runs one chain call against `endpoint`, and again against the cluster's
/// fallback when the provider — not the chain — refused it.
///
/// The call is a closure taking the URL, so the *same* call is made twice
/// instead of two versions of it drifting apart. While the breaker is open the
/// primary is skipped outright, which is what keeps a spent month from costing
/// every request a refused round trip.
pub(crate) async fn with_fallback<T, E, F, Fut>(
    cluster: &str,
    endpoint: &str,
    call: F,
) -> Result<T, E>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Result<T, E>>,
    E: Display,
{
    // A validator on this machine is the whole cluster: a public endpoint does
    // not hold its accounts, so "falling back" would ask a different chain and
    // answer with someone else's ledger. Localnet never falls back — which is
    // also what keeps the stub-chain tests talking to their own stub.
    let fallback = if is_local(endpoint) || cluster == "localnet" {
        None
    } else {
        fallback_rpc_url(cluster).ok().filter(|url| url != endpoint)
    };

    if !provider_open() {
        match call(endpoint.to_string()).await {
            Ok(value) => {
                note_success(endpoint);
                return Ok(value);
            }
            Err(error) => {
                // Anything the chain said is the answer, and a provider
                // failure with nowhere to go is reported as it is today.
                if fallback.is_none() || !is_provider_unavailable(&error.to_string()) {
                    return Err(error);
                }
                note_failure(&error.to_string(), endpoint);
            }
        }
    }

    let Some(fallback) = fallback else {
        // No fallback configured for this cluster: the primary stays the only
        // endpoint even while its breaker is open, because "skip it" is only
        // useful when something else can answer.
        return call(endpoint.to_string()).await;
    };
    call(fallback).await
}

#[cfg(test)]
mod tests;
