//! Linking and signing in with a wallet, end to end: the proof, the gates
//! around both, switching wallets and unlinking.

use axum::extract::{Json as JsonExtractor, Query as QueryExtractor, State as StateExtractor};
use axum::http::HeaderMap;

use crate::auth;
use crate::payments::ApiError;
use crate::wallet::fixtures::{
    bearer, issue_sign_in, signed_in, signup, test_state, wallet_fixture,
};
use crate::wallet::*;

#[tokio::test]
async fn wallet_link_signin_and_gates() {
    let (state, path) = test_state().await;
    let token = signup(&state, "wallet-owner@example.com").await;
    let headers = bearer(&token);
    let (address, key) = wallet_fixture(7);
    let (stranger_address, stranger_key) = wallet_fixture(9);

    // 1. The fields name our own host, the standard's version, and no time:
    //    the server keeps the expiry, so a phone clock cannot refuse it.
    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    assert_eq!(issued.domain, "localhost:3000");
    assert_eq!(issued.uri, "http://localhost:3000");
    assert_eq!(issued.version, "1");

    // 2. A signature from the wrong key must not link.
    let mut wrong = signed_in(&issued, &address, &stranger_key);
    wrong.address = address.clone();
    let rejected = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(wrong),
    )
    .await;
    assert!(matches!(rejected, Err(ApiError::BadRequest(_))));

    // 3. The right key links the wallet to this account. The failed attempt
    //    spent the first nonce, so the wallet signs fresh fields.
    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let good = signed_in(&issued, &address, &key);
    let linked = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(good),
    )
    .await
    .expect("link");
    assert_eq!(linked.0["user"]["wallet"].as_str(), Some(address.as_str()));

    // 4. The nonce is consumed: the same signature cannot replay.
    let replay = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await;
    assert!(matches!(replay, Err(ApiError::BadRequest(_))));

    // 5. Wallet sign-in opens a session for the linked account.
    let issued = issue_sign_in(&state, ChallengePurpose::Signin).await;
    let session = signin(
        StateExtractor(state.clone()),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await
    .expect("wallet signin")
    .0;
    assert_eq!(session.user.wallet.as_deref(), Some(address.as_str()));
    let me = auth::require_user(&state.db, &bearer(&session.token))
        .await
        .expect("session works");
    assert_eq!(me.id, session.user.id);

    // 6. An unlinked wallet gets a clear refusal, not a session.
    let issued = issue_sign_in(&state, ChallengePurpose::Signin).await;
    let orphan = signin(
        StateExtractor(state.clone()),
        JsonExtractor(signed_in(&issued, &stranger_address, &stranger_key)),
    )
    .await;
    assert!(matches!(orphan, Err(ApiError::BadRequest(_))));

    // 7. Fields issued for sign-in cannot be used to link (purpose).
    let issued = issue_sign_in(&state, ChallengePurpose::Signin).await;
    let misused = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await;
    assert!(matches!(misused, Err(ApiError::BadRequest(_))));

    // 8. Anonymous callers cannot link or list transactions.
    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let anonymous_link = link(
        StateExtractor(state.clone()),
        HeaderMap::new(),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await;
    assert!(matches!(anonymous_link, Err(ApiError::Unauthorized)));

    // 9. A signed-in account with no linked wallet is refused the feed
    //    before any RPC happens.
    let stranger_token = signup(&state, "no-wallet@example.com").await;
    let feed = transactions(
        StateExtractor(state.clone()),
        bearer(&stranger_token),
        QueryExtractor(FeedQuery {
            scan: None,
            limit: None,
            offset: None,
        }),
    )
    .await;
    assert!(matches!(feed, Err(ApiError::BadRequest(_))));

    // 10. Switching: linking a different wallet replaces the first one,
    //     and the old wallet can no longer open a session.
    let (address2, key2) = wallet_fixture(11);
    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let switched = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(signed_in(&issued, &address2, &key2)),
    )
    .await
    .expect("switch");
    assert_eq!(
        switched.0["user"]["wallet"].as_str(),
        Some(address2.as_str())
    );

    let issued = issue_sign_in(&state, ChallengePurpose::Signin).await;
    let old_still_works = signin(
        StateExtractor(state.clone()),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await;
    assert!(matches!(old_still_works, Err(ApiError::BadRequest(_))));

    // 11. Unlink detaches the wallet; anonymous callers cannot. The wallet has
    // no allowance, so the on-chain check passes and the unlink goes through.
    let anon_unlink = unlink(StateExtractor(state.clone()), HeaderMap::new()).await;
    assert!(matches!(anon_unlink, Err(ApiError::Unauthorized)));
    let removed = unlink(StateExtractor(state.clone()), headers.clone())
        .await
        .expect("unlink");
    assert!(removed.0["user"]["wallet"].is_null());
    let unlink_again = unlink(StateExtractor(state.clone()), headers.clone()).await;
    assert!(matches!(unlink_again, Err(ApiError::BadRequest(_))));

    let _ = std::fs::remove_file(path);
}

/// Linking a wallet awards `wallet_linked` (+20) once per account: unlink and
/// relink adds nothing.
#[tokio::test]
async fn linking_a_wallet_earns_progress_once_even_after_relink() {
    let (state, path) = test_state().await;
    let token = signup(&state, "progress-link@example.com").await;
    let headers = bearer(&token);
    let me = auth::require_user(&state.db, &headers)
        .await
        .expect("account");
    let (address, key) = wallet_fixture(23);

    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let _ = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await
    .expect("first link");

    let progress = crate::progress::read(&state.db, &me.id)
        .await
        .expect("progress");
    assert_eq!(progress.xp, 20);
    let wallet_ready = progress
        .badges
        .iter()
        .find(|badge| badge.key == "wallet_ready")
        .expect("badge");
    assert!(wallet_ready.earned);

    let _ = unlink(StateExtractor(state.clone()), headers.clone())
        .await
        .expect("unlink");
    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let _ = link(
        StateExtractor(state.clone()),
        headers,
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await
    .expect("relink");

    let progress = crate::progress::read(&state.db, &me.id)
        .await
        .expect("progress after relink");
    assert_eq!(progress.xp, 20, "relinking awards no second event");
    let connection = state.db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM progress_events WHERE user_id = ?1 AND kind = 'wallet_linked'",
            [me.id.clone()],
        )
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("count")
        .get(0)
        .expect("value");
    assert_eq!(count, 1);

    let _ = std::fs::remove_file(path);
}

/// A progress write that fails is logged and swallowed: the link still lands.
#[tokio::test]
async fn a_progress_failure_does_not_fail_a_wallet_link() {
    let (state, path) = test_state().await;
    let token = signup(&state, "progress-fail@example.com").await;
    let headers = bearer(&token);
    let (address, key) = wallet_fixture(29);
    {
        let connection = state.db.connect().expect("connect");
        connection
            .execute(
                "CREATE TRIGGER refuse_progress BEFORE INSERT ON progress_events \
                 BEGIN SELECT RAISE(ABORT, 'blocked'); END",
                (),
            )
            .await
            .expect("trigger");
    }

    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let linked = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await;
    assert!(
        linked.is_ok(),
        "a failed progress write must not fail the link"
    );
    let me = auth::me(StateExtractor(state.clone()), headers)
        .await
        .expect("me")
        .0;
    assert_eq!(me.wallet.as_deref(), Some(address.as_str()));

    let _ = std::fs::remove_file(path);
}
