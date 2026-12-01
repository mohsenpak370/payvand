//! The classifier table, and the helper that asks a second endpoint.
//!
//! Every test here touches the process-wide breaker, so they take one lock: two
//! of them running at once would see each other's cooldowns.

use super::*;

static BREAKER: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    let guard = BREAKER.lock().unwrap_or_else(|poison| poison.into_inner());
    // A test that panicked mid-transition leaves the breaker open; every test
    // starts from closed so it measures its own calls, not the previous one's.
    OPEN_UNTIL.store(0, Ordering::Relaxed);
    ANNOUNCED.store(false, Ordering::Relaxed);
    guard
}

/// What each kind of failure means. The chain's answers must never be retried
/// elsewhere: a failed instruction is a failed instruction everywhere, and on a
/// send the retry could only confuse an outcome the cluster already decided.
#[test]
fn only_provider_failures_are_worth_another_endpoint() {
    let provider = [
        "error sending request: status 429 Too Many Requests",
        "HTTP 429",
        "rate limit exceeded",
        "provider is at capacity",
        "monthly compute units exceeded",
        "no credits remaining this month",
        "403 Forbidden",
        "401 Unauthorized",
        "operation timed out",
        "connection refused",
        "503 Service Unavailable",
        "502 Bad Gateway",
    ];
    for message in provider {
        assert!(
            is_provider_unavailable(message),
            "{message} should fall back"
        );
    }

    let chain = [
        "RPC response error -32002: Transaction simulation failed: InstructionError(0, Custom(5))",
        "BlockhashNotFound",
        "Transaction already processed",
        "signature has already been processed",
        "Invalid params: expected a string, got null",
        "custom program error: 0x1771",
        "insufficient funds for rent",
        "AccountNotFound",
        "Transaction signature verification failure",
    ];
    for message in chain {
        assert!(
            !is_provider_unavailable(message),
            "{message} is the chain's answer, not the provider's"
        );
    }
}

/// The same call, made twice, with the second endpoint answering: what a
/// checkout sees when the primary is paced.
#[tokio::test]
async fn a_refused_call_is_answered_by_the_fallback() {
    let _guard = lock();
    let asked = std::sync::Mutex::new(Vec::new());
    let call = |url: String| {
        asked.lock().unwrap().push(url.clone());
        async move {
            if url.contains("primary") {
                Err("HTTP 429 Too Many Requests".to_string())
            } else {
                Ok("accounts".to_string())
            }
        }
    };

    let answer = with_fallback("devnet", "https://primary.example/v2/key", call)
        .await
        .unwrap();

    assert_eq!(answer, "accounts");
    assert_eq!(
        *asked.lock().unwrap(),
        vec![
            "https://primary.example/v2/key".to_string(),
            "https://api.devnet.solana.com".to_string()
        ]
    );
}

/// A chain answer is final: no second request, and the caller sees the error the
/// cluster gave.
#[tokio::test]
async fn a_chain_error_is_not_retried_elsewhere() {
    let _guard = lock();
    let asked = std::sync::Mutex::new(Vec::new());
    let call = |url: String| {
        asked.lock().unwrap().push(url);
        async move { Err::<(), _>("BlockhashNotFound".to_string()) }
    };

    let outcome = with_fallback("devnet", "https://primary.example/v2/key", call).await;

    assert_eq!(outcome.unwrap_err(), "BlockhashNotFound");
    assert_eq!(asked.lock().unwrap().len(), 1);
}

/// While the breaker is open the primary is not asked at all, which is the
/// point of the cooldown: a burst behind a spent month costs no refused calls.
#[tokio::test]
async fn an_open_breaker_skips_the_primary() {
    let _guard = lock();
    note_failure(
        "HTTP 429 Too Many Requests",
        "https://primary.example/v2/key",
    );
    assert!(provider_open());

    let asked = std::sync::Mutex::new(Vec::new());
    let call = |url: String| {
        asked.lock().unwrap().push(url);
        async move { Ok::<u8, String>(1) }
    };
    with_fallback("devnet", "https://primary.example/v2/key", call)
        .await
        .unwrap();

    assert_eq!(
        *asked.lock().unwrap(),
        vec!["https://api.devnet.solana.com".to_string()]
    );
}

/// A success closes it again, so the next request goes back to the configured
/// provider instead of living on the fallback for the rest of the month.
#[tokio::test]
async fn a_success_closes_the_breaker() {
    let _guard = lock();
    note_failure(
        "monthly compute units exceeded",
        "https://primary.example/v2/key",
    );
    assert!(provider_open());

    note_success("https://primary.example/v2/key");
    assert!(!provider_open());

    let asked = std::sync::Mutex::new(Vec::new());
    let call = |url: String| {
        asked.lock().unwrap().push(url);
        async move { Ok::<u8, String>(1) }
    };
    with_fallback("devnet", "https://primary.example/v2/key", call)
        .await
        .unwrap();
    assert_eq!(
        *asked.lock().unwrap(),
        vec!["https://primary.example/v2/key".to_string()]
    );
}

/// An exhausted month is not pacing: the cooldown has to outlast a request
/// burst, or the primary is re-probed every minute for the rest of the month.
#[test]
fn exhaustion_waits_longer_than_pacing() {
    let _guard = lock();
    note_failure("no credits remaining", "https://primary.example/v2/key");
    let quota = OPEN_UNTIL.load(Ordering::Relaxed) - crate::auth::unix_now();
    assert!(
        quota > THROUGHPUT_COOLDOWN_SECS,
        "expected the long cooldown"
    );

    note_failure(
        "HTTP 429 Too Many Requests",
        "https://primary.example/v2/key",
    );
    let pacing = OPEN_UNTIL.load(Ordering::Relaxed) - crate::auth::unix_now();
    assert!(pacing <= THROUGHPUT_COOLDOWN_SECS);
}
