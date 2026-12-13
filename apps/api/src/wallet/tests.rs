//! The challenge, link, sign-in and unlink routes end to end.

use axum::extract::{Json as JsonExtractor, Query as QueryExtractor, State as StateExtractor};
use axum::http::HeaderMap;

use super::fixtures::{bearer, sign_base58, signup, test_state, wallet_fixture};
use super::transactions::page_of;
use super::*;
use crate::auth;
use crate::payments::ApiError;

/// A page is the merged list cut at an offset: two pages in a row never repeat
/// a row or skip one, and the last page holds what is left.
#[test]
fn a_page_is_the_merged_list_cut_at_an_offset() {
    let all: Vec<u32> = (0..10).rev().collect();
    assert_eq!(page_of(all.clone(), 4, 0), vec![9, 8, 7, 6]);
    assert_eq!(page_of(all.clone(), 4, 4), vec![5, 4, 3, 2]);
    assert_eq!(page_of(all.clone(), 4, 8), vec![1, 0]);
    assert!(
        page_of(all, 4, 10).is_empty(),
        "past the end is an empty page, not the first one again"
    );
}

#[tokio::test]
async fn wallet_link_signin_and_gates() {
    let (state, path) = test_state().await;
    let token = signup(&state, "wallet-owner@example.com").await;
    let headers = bearer(&token);
    let (address, key) = wallet_fixture(7);
    let (stranger_address, stranger_key) = wallet_fixture(9);

    // 1. Challenge issues stored text for the requested purpose.
    let issued = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address.clone(),
            purpose: ChallengePurpose::Link,
        }),
    )
    .await
    .expect("challenge")
    .0;
    assert!(issued.message.contains(&address));
    assert_eq!(issued.purpose, ChallengePurpose::Link);

    // 2. A signature from the wrong key must not link.
    let wrong = sign_base58(&stranger_key, &issued.message);
    let rejected = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: wrong,
        }),
    )
    .await;
    assert!(matches!(rejected, Err(ApiError::BadRequest(_))));

    // 3. The right key links the wallet to this account.
    let good = sign_base58(&key, &issued.message);
    let linked = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: good.clone(),
        }),
    )
    .await
    .expect("link");
    let wallet: Option<String> = linked
        .0
        .get("user")
        .and_then(|user| user.get("wallet"))
        .and_then(|value| value.as_str())
        .map(str::to_string);
    assert_eq!(wallet.as_deref(), Some(address.as_str()));

    // 4. The challenge is consumed: the same signature cannot replay.
    let replay = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: good,
        }),
    )
    .await;
    assert!(matches!(replay, Err(ApiError::BadRequest(_))));

    // 5. Wallet sign-in opens a session for the linked account.
    let signin_challenge = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address.clone(),
            purpose: ChallengePurpose::Signin,
        }),
    )
    .await
    .expect("signin challenge")
    .0;
    let session = signin(
        StateExtractor(state.clone()),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: sign_base58(&key, &signin_challenge.message),
        }),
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
    let orphan_challenge = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: stranger_address.clone(),
            purpose: ChallengePurpose::Signin,
        }),
    )
    .await
    .expect("orphan challenge")
    .0;
    let orphan = signin(
        StateExtractor(state.clone()),
        JsonExtractor(WalletSignatureRequest {
            address: stranger_address.clone(),
            signature: sign_base58(&stranger_key, &orphan_challenge.message),
        }),
    )
    .await;
    assert!(matches!(orphan, Err(ApiError::BadRequest(_))));

    // 7. A challenge issued for sign-in cannot be used to link (purpose).
    let signin_only = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address.clone(),
            purpose: ChallengePurpose::Signin,
        }),
    )
    .await
    .expect("sign-in-only challenge")
    .0;
    let misused = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: sign_base58(&key, &signin_only.message),
        }),
    )
    .await;
    assert!(matches!(misused, Err(ApiError::BadRequest(_))));

    // 8. Anonymous callers cannot link or list transactions.
    let anonymous_link = link(
        StateExtractor(state.clone()),
        HeaderMap::new(),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: sign_base58(&key, &issued.message),
        }),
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
    let switch_challenge = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address2.clone(),
            purpose: ChallengePurpose::Link,
        }),
    )
    .await
    .expect("switch challenge")
    .0;
    let switched = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(WalletSignatureRequest {
            address: address2.clone(),
            signature: sign_base58(&key2, &switch_challenge.message),
        }),
    )
    .await
    .expect("switch");
    let new_wallet: Option<String> = switched
        .0
        .get("user")
        .and_then(|user| user.get("wallet"))
        .and_then(|value| value.as_str())
        .map(str::to_string);
    assert_eq!(new_wallet.as_deref(), Some(address2.as_str()));

    let old_still_works = {
        let issued = challenge(
            StateExtractor(state.clone()),
            JsonExtractor(ChallengeRequest {
                address: address.clone(),
                purpose: ChallengePurpose::Signin,
            }),
        )
        .await
        .expect("old wallet challenge")
        .0;
        signin(
            StateExtractor(state.clone()),
            JsonExtractor(WalletSignatureRequest {
                address: address.clone(),
                signature: sign_base58(&key, &issued.message),
            }),
        )
        .await
    };
    assert!(matches!(old_still_works, Err(ApiError::BadRequest(_))));

    // 11. Unlink detaches the wallet; anonymous callers cannot. The allowance
    // read is cached, so this wallet is marked as looked at with none found and
    // the unlink asks no cluster.
    let cluster = crate::payments::default_cluster();
    let endpoint = crate::payments::resolve_endpoint(None, &cluster).expect("endpoint");
    crate::payments::mark_allowance_checked(&state.db, &address, &cluster, &endpoint).await;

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

#[tokio::test]
async fn expired_challenges_are_refused() {
    let (state, path) = test_state().await;
    let (address, key) = wallet_fixture(3);

    let _issued = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address.clone(),
            purpose: ChallengePurpose::Signin,
        }),
    )
    .await
    .expect("challenge");

    // Age the row past its expiry, exactly as time would.
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "UPDATE wallet_challenges SET expires_at = ?1 WHERE address = ?2",
            (auth::unix_now() - 1, address.as_str()),
        )
        .await
        .expect("age");

    let expired = signin(
        StateExtractor(state.clone()),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: sign_base58(&key, "anything"),
        }),
    )
    .await;
    assert!(matches!(expired, Err(ApiError::BadRequest(_))));

    let _ = std::fs::remove_file(path);
}

/// A wallet belongs to one account: proving it from a second account is a 409.
#[tokio::test]
async fn a_wallet_linked_to_another_account_is_a_conflict() {
    let (state, path) = test_state().await;
    let first = signup(&state, "first-holder@example.com").await;
    let second = signup(&state, "second-holder@example.com").await;
    let (address, key) = wallet_fixture(11);

    let issued = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address.clone(),
            purpose: ChallengePurpose::Link,
        }),
    )
    .await
    .expect("challenge")
    .0;
    let linked = link(
        StateExtractor(state.clone()),
        bearer(&first),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: sign_base58(&key, &issued.message),
        }),
    )
    .await
    .expect("the first account links the wallet");
    assert_eq!(linked.0["user"]["wallet"].as_str(), Some(address.as_str()));

    let issued = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address.clone(),
            purpose: ChallengePurpose::Link,
        }),
    )
    .await
    .expect("challenge")
    .0;
    let refused = link(
        StateExtractor(state.clone()),
        bearer(&second),
        JsonExtractor(WalletSignatureRequest {
            address,
            signature: sign_base58(&key, &issued.message),
        }),
    )
    .await;
    assert!(
        matches!(refused, Err(ApiError::Conflict(_))),
        "a wallet already linked to an account must answer 409"
    );

    let _ = std::fs::remove_file(path);
}

/// A wallet whose allowance is known cannot be detached, even when the request
/// does not come from the profile page. The stored session key answers this
/// without asking the cluster.
#[tokio::test]
async fn a_wallet_with_an_allowance_cannot_be_unlinked() {
    let (state, path) = test_state().await;
    let token = signup(&state, "allowance-owner@example.com").await;
    let headers = bearer(&token);
    let (address, key) = wallet_fixture(13);
    let (session_key, _) = wallet_fixture(14);

    let issued = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address.clone(),
            purpose: ChallengePurpose::Link,
        }),
    )
    .await
    .expect("challenge")
    .0;
    let _ = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(WalletSignatureRequest {
            address: address.clone(),
            signature: sign_base58(&key, &issued.message),
        }),
    )
    .await
    .expect("link");

    let cluster = crate::payments::default_cluster();
    let endpoint = crate::payments::resolve_endpoint(None, &cluster).expect("endpoint");
    crate::payments::remember_session_key(&state.db, &session_key, &address, &cluster, &endpoint)
        .await;

    match unlink(StateExtractor(state.clone()), headers.clone()).await {
        Err(ApiError::Conflict(message)) => {
            assert_eq!(message, crate::wallet::account::UNLINK_BLOCKED)
        }
        other => panic!("expected a refusal, got {other:?}"),
    }

    // The wallet stays attached, so the person can still sign in and close it.
    let connection = state.db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT wallet FROM users WHERE wallet = ?1",
            [address.as_str()],
        )
        .await
        .expect("read");
    assert!(
        rows.next().await.expect("row").is_some(),
        "a refused unlink leaves the wallet linked"
    );

    let _ = std::fs::remove_file(path);
}

/// The wallet's own browser opens with no session, so the profile's ticket
/// stands in for it: one signature links the wallet to that account, and the
/// ticket never works twice.
#[tokio::test]
async fn a_ticket_links_a_wallet_from_the_wallets_own_browser() {
    let (state, path) = test_state().await;
    let token = signup(&state, "ticket-holder@example.com").await;
    let (address, key) = wallet_fixture(17);

    // 1. The signed-in profile asks for a ticket.
    let ticket = issue_ticket(StateExtractor(state.clone()), bearer(&token))
        .await
        .expect("ticket")
        .0
        .ticket;

    // 2. The wallet's browser signs the challenge and offers the ticket.
    let issued = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: address.clone(),
            purpose: ChallengePurpose::Link,
        }),
    )
    .await
    .expect("challenge")
    .0;
    let _linked = link_with_ticket(
        StateExtractor(state.clone()),
        JsonExtractor(TicketLinkRequest {
            ticket: ticket.clone(),
            address: address.clone(),
            signature: sign_base58(&key, &issued.message),
        }),
    )
    .await
    .expect("the ticket links the wallet");

    let me = auth::me(StateExtractor(state.clone()), bearer(&token))
        .await
        .expect("me")
        .0;
    assert_eq!(me.wallet.as_deref(), Some(address.as_str()));

    // 3. The same ticket cannot link a second wallet.
    let (other, other_key) = wallet_fixture(18);
    let issued = challenge(
        StateExtractor(state.clone()),
        JsonExtractor(ChallengeRequest {
            address: other.clone(),
            purpose: ChallengePurpose::Link,
        }),
    )
    .await
    .expect("challenge")
    .0;
    let replay = link_with_ticket(
        StateExtractor(state.clone()),
        JsonExtractor(TicketLinkRequest {
            ticket,
            address: other,
            signature: sign_base58(&other_key, &issued.message),
        }),
    )
    .await;
    assert!(
        matches!(replay, Err(ApiError::BadRequest(_))),
        "a used ticket must be refused"
    );

    let _ = std::fs::remove_file(path);
}

/// Plan 0022, Phase 2: the app reads its answer once, and only with the token it
/// kept. The secrets never sit in the row, and the answer waits sealed.
#[tokio::test]
async fn a_wallet_session_is_read_once_by_its_own_app() {
    use super::model::SessionAnswerRequest;
    use super::sessions::{answer, create, poll, POLL_HEADER};
    use axum::extract::Path as PathExtractor;

    let (state, _path) = test_state().await;

    let created = create(StateExtractor(state.clone()), HeaderMap::new())
        .await
        .expect("create")
        .0;
    assert_ne!(created.poll_token, created.answer_key);

    // The row holds digests and nothing else the caller gave it.
    let connection = state.db.connect().expect("db");
    let (poll_hash, answer_hash, stored_answer) = {
        let mut rows = connection
            .query(
                "SELECT poll_hash, answer_hash, answer FROM wallet_sessions WHERE id = ?1",
                [created.id.clone()],
            )
            .await
            .expect("query");
        let row = rows.next().await.expect("next").expect("row");
        (
            row.get::<String>(0).expect("poll"),
            row.get::<String>(1).expect("answer"),
            row.get::<Option<String>>(2).expect("answer"),
        )
    };
    assert_ne!(poll_hash, created.poll_token);
    assert_ne!(answer_hash, created.answer_key);
    assert_eq!(stored_answer, None);

    let poll_with = |token: &str| {
        let mut map = HeaderMap::new();
        map.insert(POLL_HEADER, token.parse().expect("header"));
        map
    };

    // A wrong token cannot read a pending session.
    let refused = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        poll_with("not-the-token"),
    )
    .await;
    assert!(matches!(refused, Err(ApiError::NotFound(_))));

    // A wrong answer key writes nothing.
    let mismatched = answer(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        JsonExtractor(SessionAnswerRequest {
            key: "not-the-key".into(),
            answer: "?data=x".into(),
        }),
    )
    .await;
    assert!(matches!(mismatched, Err(ApiError::NotFound(_))));
    let still_pending = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        poll_with(&created.poll_token),
    )
    .await
    .expect("poll")
    .0;
    assert_eq!(still_pending.state, "pending");

    // The right key stores it, once.
    let _ = answer(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        JsonExtractor(SessionAnswerRequest {
            key: created.answer_key.clone(),
            answer: "?data=sealed&nonce=n".into(),
        }),
    )
    .await
    .expect("answer");
    let twice = answer(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        JsonExtractor(SessionAnswerRequest {
            key: created.answer_key.clone(),
            answer: "?data=other".into(),
        }),
    )
    .await;
    assert!(
        matches!(twice, Err(ApiError::Conflict(_))),
        "a second answer must not replace the first"
    );

    // The app reads it once.
    let read = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        poll_with(&created.poll_token),
    )
    .await
    .expect("poll")
    .0;
    assert_eq!(read.state, "answered");
    assert_eq!(read.answer.as_deref(), Some("?data=sealed&nonce=n"));

    // And not again.
    let again = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        poll_with(&created.poll_token),
    )
    .await;
    assert!(matches!(again, Err(ApiError::Conflict(_))));
}

/// A session past its ten minutes is gone, and so is its row.
#[tokio::test]
async fn an_expired_wallet_session_is_gone() {
    use super::sessions::{create, poll, POLL_HEADER};
    use axum::extract::Path as PathExtractor;

    let (state, _path) = test_state().await;
    let created = create(StateExtractor(state.clone()), HeaderMap::new())
        .await
        .expect("create")
        .0;

    let connection = state.db.connect().expect("db");
    connection
        .execute(
            "UPDATE wallet_sessions SET expires_at = ?1 WHERE id = ?2",
            (auth::unix_now() - 1, created.id.clone()),
        )
        .await
        .expect("age the session");

    let mut headers = HeaderMap::new();
    headers.insert(POLL_HEADER, created.poll_token.parse().expect("header"));
    let gone = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        headers,
    )
    .await;
    assert!(matches!(gone, Err(ApiError::NotFound(_))));

    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM wallet_sessions WHERE id = ?1",
            [created.id],
        )
        .await
        .expect("count");
    let row = rows.next().await.expect("next").expect("row");
    assert_eq!(row.get::<i64>(0).expect("count"), 0);
}
