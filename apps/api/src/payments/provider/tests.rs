//! The classifier table, and the helper that asks a second endpoint.
//!
//! Every test here touches the process-wide breaker, so they take one lock: two
//! of them running at once would see each other's cooldowns.

use super::*;

/// An async mutex because every test below holds the guard across an `await`;
/// a `std` one would be held across a yield point, which clippy refuses and
/// which can block the test thread on itself. Tokio's does not poison, so a
/// test that panicked mid-transition leaves it usable.
static BREAKER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn lock() -> tokio::sync::MutexGuard<'static, ()> {
    let guard = BREAKER.lock().await;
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
    let _guard = lock().await;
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
    let _guard = lock().await;
    let asked = std::sync::Mutex::new(Vec::new());
    let call = |url: String| {
        asked.lock().unwrap().push(url);
        async move { Err::<(), _>("BlockhashNotFound".to_string()) }
    };

    let outcome = with_fallback("devnet", "https://primary.example/v2/key", call).await;

    assert_eq!(outcome.unwrap_err(), "BlockhashNotFound");
    assert_eq!(asked.lock().unwrap().len(), 1);
}

/// Both endpoints refusing is still a failure: the second answer is what the
/// caller gets, and the helper never turns it into an empty program, a settled
/// reading or a zero balance for an invoice nobody could read.
#[tokio::test]
async fn both_endpoints_failing_is_still_an_error() {
    let _guard = lock().await;
    let call = |url: String| async move {
        Err::<String, _>(format!("HTTP 429 Too Many Requests from {url}"))
    };

    let outcome = with_fallback("devnet", "https://primary.example/v2/key", call).await;

    assert!(outcome.is_err(), "two refusals must not become an answer");
}

/// While the breaker is open the primary is not asked at all, which is the
/// point of the cooldown: a burst behind a spent month costs no refused calls.
#[tokio::test]
async fn an_open_breaker_skips_the_primary() {
    let _guard = lock().await;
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
    let _guard = lock().await;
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

/// A send the provider refused is repeated with the very same bytes. The
/// signature is inside them, so the retry is one transaction rather than a
/// second one — which is what makes a fallback send safe to make at all.
#[tokio::test]
async fn a_refused_send_is_repeated_with_the_same_bytes() {
    let _guard = lock().await;
    let wire: Vec<u8> = vec![7, 1, 2, 3, 4, 5];
    let signature = Signature::default();
    let seen = std::sync::Mutex::new(Vec::new());

    let call = |url: String| {
        let sent = wire.clone();
        let primary = url.contains("primary");
        seen.lock().unwrap().push((primary, sent));
        async move {
            if primary {
                Err("error sending request: HTTP 429 Too Many Requests".to_string())
            } else {
                Ok(signature)
            }
        }
    };

    let sent = send_with_fallback("devnet", "https://primary.example/v2/key", signature, call)
        .await
        .unwrap();

    assert_eq!(sent, signature);
    let attempts = seen.lock().unwrap();
    // One attempt on each endpoint, and the bytes did not change between them.
    assert_eq!(attempts.len(), 2);
    assert!(
        attempts[0].0,
        "the first attempt is the configured endpoint"
    );
    assert!(!attempts[1].0, "the second is the fallback");
    assert_eq!(attempts[0].1, attempts[1].1);
    assert_eq!(attempts[0].1, wire);
}

/// The fallback answering "already processed" is the transaction having landed,
/// so the caller records it as sent instead of reporting a failure. One
/// signature is recorded, because there was only ever one transaction.
#[tokio::test]
async fn an_already_processed_send_counts_as_accepted() {
    let _guard = lock().await;
    let signature = Signature::default();
    let attempts = std::sync::Mutex::new(0);

    let call = |url: String| {
        *attempts.lock().unwrap() += 1;
        async move {
            if url.contains("primary") {
                Err("HTTP 429".to_string())
            } else {
                Err(
                    "RPC response error -32002: Transaction simulation failed: This transaction has already been processed"
                        .to_string(),
                )
            }
        }
    };

    let sent =
        send_with_fallback("devnet", "https://primary.example/v2/key", signature, call).await;

    assert_eq!(sent.unwrap(), signature);
    assert_eq!(*attempts.lock().unwrap(), 2);
}

/// A chain verdict on a send is final: the transaction was refused by the
/// program, so no other endpoint is asked and the caller keeps today's failure.
#[tokio::test]
async fn a_refused_transaction_is_not_sent_again() {
    let _guard = lock().await;
    let signature = Signature::default();
    let attempts = std::sync::Mutex::new(0);

    let call = |_url: String| {
        *attempts.lock().unwrap() += 1;
        async move {
            Err::<Signature, String>(
                "RPC response error -32002: Transaction simulation failed: InstructionError(0, Custom(5))"
                    .to_string(),
            )
        }
    };

    let sent = send_checking_landed(
        "devnet",
        "https://primary.example/v2/key",
        signature,
        call,
        |_| async { false },
    )
    .await;

    assert!(sent.is_err());
    assert_eq!(*attempts.lock().unwrap(), 1);
}

/// A send that comes back refused but had reached the cluster anyway (the
/// provider timed out after forwarding it, and the retry's preflight then ran
/// against the state it had already changed) is the transaction having landed.
/// Reporting a failure would tell the buyer to try again for something done.
#[tokio::test]
async fn a_refused_send_that_landed_anyway_counts_as_accepted() {
    let _guard = lock().await;
    let signature = Signature::default();
    let call = |url: String| async move {
        if url.contains("primary") {
            Err::<Signature, String>("operation timed out".to_string())
        } else {
            Err("RPC response error -32002: Transaction simulation failed: \
                 InstructionError(1, Custom(6003))"
                .to_string())
        }
    };
    let asked = std::sync::Mutex::new(Vec::new());

    let sent = send_checking_landed(
        "devnet",
        "https://primary.example/v2/key",
        signature,
        call,
        |known| {
            asked.lock().unwrap().push(known);
            async { true }
        },
    )
    .await;

    assert_eq!(sent.unwrap(), signature);
    assert_eq!(*asked.lock().unwrap(), vec![signature]);
}

/// While the breaker is open the public endpoint answers alone, and it paces far
/// harder than the provider. When it refuses too, the provider is asked once
/// more instead of failing the request: its own pacing has usually cleared, and
/// its success closes the breaker.
#[tokio::test]
async fn a_refusing_fallback_gives_the_primary_another_chance() {
    let _guard = lock().await;
    note_failure(
        "HTTP 429 Too Many Requests",
        "https://primary.example/v2/key",
    );
    let asked = std::sync::Mutex::new(Vec::new());
    let call = |url: String| {
        asked.lock().unwrap().push(url.clone());
        async move {
            if url.contains("primary") {
                Ok::<u8, String>(1)
            } else {
                Err("HTTP status client error (429 Too Many Requests)".to_string())
            }
        }
    };

    let answer = with_fallback("devnet", "https://primary.example/v2/key", call).await;

    assert_eq!(answer.unwrap(), 1);
    assert_eq!(
        *asked.lock().unwrap(),
        vec![
            "https://api.devnet.solana.com".to_string(),
            "https://primary.example/v2/key".to_string()
        ]
    );
    assert!(!provider_open(), "the primary answering closes the breaker");
}

/// A read the client reports as a missing account because the key was refused
/// is a provider failure, not the chain answering "no such account".
#[test]
fn a_refused_read_is_the_providers_failure_even_when_it_says_account_not_found() {
    let refused = "AccountNotFound: pubkey=8FdnWvwzEKaWHgB3nY7AZwmiKtwKDkHabDKg8x617Msy: \
                   HTTP status client error (401 Unauthorized) for url \
                   (https://solana-devnet.g.alchemy.com/v2/key)";
    assert!(is_provider_unavailable(refused));
    assert!(is_provider_unavailable(
        "HTTP status client error (429 Too Many Requests) for url (https://example/v2/key)"
    ));
    // The chain's own answer still is not a provider failure.
    assert!(!is_provider_unavailable("AccountNotFound"));
}

#[test]
fn an_already_processed_answer_is_recognised() {
    for answer in [
        "This transaction has already been processed",
        "signature has already been processed",
        "Transaction already processed",
    ] {
        assert!(already_processed(answer), "{answer}");
    }
    assert!(!already_processed("BlockhashNotFound"));
}

/// An exhausted month is not pacing: the cooldown has to outlast a request
/// burst, or the primary is re-probed every minute for the rest of the month.
#[tokio::test]
async fn exhaustion_waits_longer_than_pacing() {
    let _guard = lock().await;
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
