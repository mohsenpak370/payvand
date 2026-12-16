//! One wallet per account, and when a linked wallet may be detached.

use axum::extract::{Json as JsonExtractor, State as StateExtractor};

use crate::payments::ApiError;
use crate::wallet::fixtures::{
    bearer, issue_sign_in, signed_in, signup, test_state, wallet_fixture,
};
use crate::wallet::*;

/// A wallet belongs to one account: proving it from a second account is a 409.
#[tokio::test]
async fn a_wallet_linked_to_another_account_is_a_conflict() {
    let (state, path) = test_state().await;
    let first = signup(&state, "first-holder@example.com").await;
    let second = signup(&state, "second-holder@example.com").await;
    let (address, key) = wallet_fixture(11);

    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let linked = link(
        StateExtractor(state.clone()),
        bearer(&first),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await
    .expect("the first account links the wallet");
    assert_eq!(linked.0["user"]["wallet"].as_str(), Some(address.as_str()));

    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let refused = link(
        StateExtractor(state.clone()),
        bearer(&second),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await;
    assert!(
        matches!(refused, Err(ApiError::Conflict(_))),
        "a wallet already linked to an account must answer 409"
    );

    let _ = std::fs::remove_file(path);
}

/// A wallet whose allowance was closed can be detached: a stored session key
/// no longer blocks once the cluster shows no budget for it.
#[tokio::test]
async fn a_wallet_whose_allowance_was_closed_can_be_unlinked() {
    let (state, path) = test_state().await;
    let token = signup(&state, "allowance-owner@example.com").await;
    let headers = bearer(&token);
    let (address, key) = wallet_fixture(13);
    let (session_key, _) = wallet_fixture(14);

    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let _ = link(
        StateExtractor(state.clone()),
        headers.clone(),
        JsonExtractor(signed_in(&issued, &address, &key)),
    )
    .await
    .expect("link");

    let cluster = crate::payments::default_cluster();
    let endpoint = crate::payments::resolve_endpoint(None, &cluster).expect("endpoint");
    crate::payments::remember_session_key(&state.db, &session_key, &address, &cluster, &endpoint)
        .await;

    let removed = unlink(StateExtractor(state.clone()), headers.clone())
        .await
        .expect("unlink");
    assert!(removed.0["user"]["wallet"].is_null());

    let connection = state.db.connect().expect("connect");
    let mut rows = connection
        .query(
            "SELECT wallet FROM users WHERE wallet = ?1",
            [address.as_str()],
        )
        .await
        .expect("read");
    assert!(
        rows.next().await.expect("row").is_none(),
        "an allowed unlink detaches the wallet"
    );

    let _ = std::fs::remove_file(path);
}
