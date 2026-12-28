//! Sign In With Solana: everything the API refuses. The happy path is in
//! `link`.

use axum::extract::{Json as JsonExtractor, State as StateExtractor};

use crate::auth;
use crate::payments::ApiError;
use crate::wallet::fixtures::{
    bearer, issue_sign_in, signed_in, signup, test_state, wallet_fixture,
};
use crate::wallet::*;

/// Every way a sign-in can be wrong is refused: another key, another address,
/// another purpose, another domain, an unknown nonce, a lapsed one, and a host
/// that is not ours. A failed attempt spends its nonce.
#[tokio::test]
async fn sign_in_with_solana_refuses_what_it_did_not_issue() {
    let (state, _path) = test_state().await;
    let token = signup(&state, "siws-gates@example.com").await;
    let headers = bearer(&token);
    let (address, key) = wallet_fixture(22);
    let (other_address, other_key) = wallet_fixture(23);

    // A host that is not ours gets no fields at all.
    let foreign = sign_in_input(
        StateExtractor(state.clone()),
        JsonExtractor(SignInInputRequest {
            purpose: ChallengePurpose::Link,
            domain: "payvand.app.evil.example".into(),
        }),
    )
    .await;
    assert!(matches!(foreign, Err(ApiError::BadRequest(_))));

    let attempt = |request: WalletSignatureRequest| {
        link(
            StateExtractor(state.clone()),
            headers.clone(),
            JsonExtractor(request),
        )
    };

    // Another key signing as this address.
    let input = issue_sign_in(&state, ChallengePurpose::Link).await;
    let mut forged = signed_in(&input, &address, &other_key);
    forged.address = address.clone();
    assert!(matches!(
        attempt(forged).await,
        Err(ApiError::BadRequest(_))
    ));
    // That attempt spent the nonce: the right signature is now too late.
    assert!(matches!(
        attempt(signed_in(&input, &address, &key)).await,
        Err(ApiError::BadRequest(_))
    ));

    // A signature for one address, claimed for another.
    let input = issue_sign_in(&state, ChallengePurpose::Link).await;
    let mut swapped = signed_in(&input, &address, &key);
    swapped.address = other_address.clone();
    assert!(matches!(
        attempt(swapped).await,
        Err(ApiError::BadRequest(_))
    ));

    // A sign-in's fields used to link.
    let input = issue_sign_in(&state, ChallengePurpose::Signin).await;
    assert!(matches!(
        attempt(signed_in(&input, &address, &key)).await,
        Err(ApiError::BadRequest(_))
    ));

    // The issued nonce, signed under a lookalike's name.
    let input = issue_sign_in(&state, ChallengePurpose::Link).await;
    let lookalike = SignInInput {
        domain: "evil.example".into(),
        uri: "https://evil.example".into(),
        ..input.clone()
    };
    let mut phished = signed_in(&lookalike, &address, &key);
    phished.nonce = input.nonce.clone();
    assert!(matches!(
        attempt(phished).await,
        Err(ApiError::BadRequest(_))
    ));

    // A nonce nobody issued.
    let mut invented = signed_in(&input, &address, &key);
    invented.nonce = "not-a-nonce".into();
    assert!(matches!(
        attempt(invented).await,
        Err(ApiError::BadRequest(_))
    ));

    // A signature far longer than 64 bytes can be, refused before the nonce is
    // spent and before the slow base58 decode.
    let input = issue_sign_in(&state, ChallengePurpose::Link).await;
    let mut overlong = signed_in(&input, &address, &key);
    overlong.signature = "1".repeat(10_000);
    assert!(matches!(
        attempt(overlong).await,
        Err(ApiError::BadRequest(_))
    ));

    // A nonce past its five minutes.
    let input = issue_sign_in(&state, ChallengePurpose::Link).await;
    let connection = state.db.connect().expect("db");
    connection
        .execute(
            "UPDATE wallet_sign_in_requests SET expires_at = ?1 WHERE nonce = ?2",
            (auth::unix_now() - 1, input.nonce.clone()),
        )
        .await
        .expect("age the request");
    assert!(matches!(
        attempt(signed_in(&input, &address, &key)).await,
        Err(ApiError::BadRequest(_))
    ));

    // None of that linked anything.
    let user = auth::read_user(
        &connection,
        &auth::require_user(&state.db, &headers)
            .await
            .expect("user")
            .id,
    )
    .await
    .expect("read")
    .expect("user");
    assert_eq!(user.wallet, None);
}
