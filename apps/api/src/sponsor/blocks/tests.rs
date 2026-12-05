use super::super::store::{record_signed, set_outcome, Outcome, SignedBy};
use super::*;

async fn test_state() -> (AppState, std::path::PathBuf) {
    use std::sync::Arc;
    let path = std::env::temp_dir().join(format!("payvand-blocks-test-{}.db", auth::random_id()));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    (AppState { db: Arc::new(db) }, path)
}

/// A settle signed for `by`, resolved as `outcome`.
async fn settle(state: &AppState, by: SignedBy<'_>, outcome: Outcome) {
    let signature = auth::random_id();
    record_signed(state, &by, "wallet", "devnet", 1_000_000, &signature)
        .await
        .expect("record");
    set_outcome(state, &signature, outcome)
        .await
        .expect("outcome");
}

fn anonymous(caller: &str) -> SignedBy<'_> {
    SignedBy {
        user_id: None,
        caller: Some(caller),
    }
}

fn account<'a>(user: &'a str, caller: &'a str) -> SignedBy<'a> {
    SignedBy {
        user_id: Some(user),
        caller: Some(caller),
    }
}

/// Ends a pause early, as if its time had passed: the failures so far move two
/// minutes back and the pause ends one minute ago — the shape it has in real
/// life, where a pause always ends after the failures that caused it.
async fn expire(state: &AppState, key: &str) {
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "UPDATE sponsored_settlements SET created_at = ?1",
            [auth::unix_now() - 120],
        )
        .await
        .expect("age the failures");
    connection
        .execute(
            "UPDATE sponsor_blocks SET blocked_until = ?2 WHERE key = ?1",
            (key.to_string(), auth::unix_now() - 60),
        )
        .await
        .expect("expire");
}

#[test]
fn an_accounts_pause_doubles_up_to_a_day() {
    let minutes: Vec<i64> = (1..=8)
        .map(|strike| account_pause_secs(strike) / 60)
        .collect();
    assert_eq!(minutes, vec![30, 60, 120, 240, 480, 960, 1440, 1440]);
}

#[test]
fn strikes_are_forgotten_after_thirty_days_without_one() {
    let now = 100 * 24 * 3600;
    assert_eq!(next_strikes(0, 0, now), 1);
    assert_eq!(next_strikes(3, now - 24 * 3600, now), 4);
    assert_eq!(
        next_strikes(3, now - STRIKES_FORGOTTEN_AFTER_SECS - 1, now),
        1
    );
}

#[test]
fn an_address_is_never_stored_as_itself() {
    let key = caller_key("203.0.113.7");
    assert!(key.starts_with("ip:"));
    assert!(!key.contains("203.0.113.7"));
    assert_eq!(
        key,
        caller_key("203.0.113.7"),
        "the same address, the same key"
    );
    assert_ne!(key, caller_key("203.0.113.8"));
}

/// Not signed in: three failures in the hour pause the address for an hour —
/// and only failures count, so payments that worked or were abandoned never
/// add up to a pause.
#[tokio::test]
async fn three_failures_pause_an_address_that_is_not_signed_in() {
    let (state, path) = test_state().await;
    let ip = caller_key("198.51.100.1");
    for _ in 0..20 {
        settle(&state, anonymous(&ip), Outcome::Landed).await;
        settle(&state, anonymous(&ip), Outcome::Expired).await;
    }
    for _ in 0..2 {
        settle(&state, anonymous(&ip), Outcome::Failed).await;
        assert_eq!(
            after_failure(&state, None, Some(&ip))
                .await
                .expect("charge"),
            None
        );
    }
    assert_eq!(current_pause(&state, None, &ip).await.expect("read"), None);

    settle(&state, anonymous(&ip), Outcome::Failed).await;
    let pause = after_failure(&state, None, Some(&ip))
        .await
        .expect("charge")
        .expect("paused at the third");
    assert_eq!(pause.who, Who::Anonymous);
    assert!((pause.until - auth::unix_now() - ANONYMOUS_PAUSE_SECS).abs() <= 2);
    assert_eq!(
        current_pause(&state, None, &ip).await.expect("read"),
        Some(pause)
    );

    // Another address is not paused, and neither is anyone signed in from
    // this one: an account is judged by its own failures, which is what lets
    // creating one lift the pause.
    assert_eq!(
        current_pause(&state, None, &caller_key("198.51.100.2"))
            .await
            .expect("read"),
        None
    );
    assert_eq!(
        current_pause(&state, Some("user-1"), &ip)
            .await
            .expect("read"),
        None
    );
    assert!(explanation(&pause).contains("Sign in or create a free Payvand account"));

    let _ = std::fs::remove_file(path);
}

/// Signed in: five failures in the hour pause the account for 30 minutes, a
/// signed-in user's failures are never charged to the address they called
/// from, and every further pause doubles.
#[tokio::test]
async fn an_accounts_pause_starts_at_five_and_grows() {
    let (state, path) = test_state().await;
    let ip = caller_key("192.0.2.9");
    for _ in 0..4 {
        settle(&state, account("user-1", &ip), Outcome::Failed).await;
        assert_eq!(
            after_failure(&state, Some("user-1"), Some(&ip))
                .await
                .expect("charge"),
            None
        );
    }
    settle(&state, account("user-1", &ip), Outcome::Failed).await;
    let first = after_failure(&state, Some("user-1"), Some(&ip))
        .await
        .expect("charge")
        .expect("paused at the fifth");
    assert_eq!(first.who, Who::Account);
    assert!((first.until - auth::unix_now() - ACCOUNT_FIRST_PAUSE_SECS).abs() <= 2);
    assert_eq!(
        current_pause(&state, None, &ip).await.expect("read"),
        None,
        "the address an account called from is not charged for it"
    );

    // The pause ends; the failures that caused it do not count again.
    expire(&state, "user:user-1").await;
    settle(&state, account("user-1", &ip), Outcome::Failed).await;
    assert_eq!(
        after_failure(&state, Some("user-1"), Some(&ip))
            .await
            .expect("charge"),
        None
    );

    // Five new ones: the second pause, twice as long.
    for _ in 0..4 {
        settle(&state, account("user-1", &ip), Outcome::Failed).await;
    }
    let second = after_failure(&state, Some("user-1"), Some(&ip))
        .await
        .expect("charge")
        .expect("paused again");
    assert!((second.until - auth::unix_now() - 2 * ACCOUNT_FIRST_PAUSE_SECS).abs() <= 2);
    assert!(explanation(&second).contains("the pause gets longer"));

    let _ = std::fs::remove_file(path);
}

/// What the header will say is the seconds left, and never less than zero.
#[test]
fn a_pause_names_the_seconds_left() {
    let pause = Pause {
        who: Who::Anonymous,
        until: auth::unix_now() + 90,
    };
    assert!((88..=90).contains(&pause.retry_after()));

    let over = Pause {
        who: Who::Account,
        until: auth::unix_now() - 5,
    };
    assert_eq!(over.retry_after(), 0);
}
