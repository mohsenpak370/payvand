//! Linking from the wallet's own browser, which has no session of this app.

use axum::extract::{Json as JsonExtractor, State as StateExtractor};

use crate::auth;
use crate::payments::ApiError;
use crate::wallet::fixtures::{
    bearer, issue_sign_in, signed_in, signup, test_state, wallet_fixture,
};
use crate::wallet::*;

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

    // 2. The wallet's browser signs in and offers the ticket.
    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let _linked = link_with_ticket(
        StateExtractor(state.clone()),
        JsonExtractor({
            let proof = signed_in(&issued, &address, &key);
            TicketLinkRequest {
                ticket: ticket.clone(),
                address: proof.address,
                signature: proof.signature,
                nonce: proof.nonce,
            }
        }),
    )
    .await
    .expect("the ticket links the wallet");

    let me = auth::me(StateExtractor(state.clone()), bearer(&token))
        .await
        .expect("me")
        .0;
    assert_eq!(me.wallet.as_deref(), Some(address.as_str()));
    let progress = crate::progress::read(&state.db, &me.id)
        .await
        .expect("progress");
    assert_eq!(
        progress.xp, 20,
        "a ticket link awards the wallet_linked progress"
    );
    assert!(progress
        .badges
        .iter()
        .any(|badge| badge.key == "wallet_ready" && badge.earned));

    // 3. The same ticket cannot link a second wallet.
    let (other, other_key) = wallet_fixture(18);
    let issued = issue_sign_in(&state, ChallengePurpose::Link).await;
    let replay = link_with_ticket(
        StateExtractor(state.clone()),
        JsonExtractor({
            let proof = signed_in(&issued, &other, &other_key);
            TicketLinkRequest {
                ticket,
                address: proof.address,
                signature: proof.signature,
                nonce: proof.nonce,
            }
        }),
    )
    .await;
    assert!(
        matches!(replay, Err(ApiError::BadRequest(_))),
        "a used ticket must be refused"
    );

    let _ = std::fs::remove_file(path);
}
