//! Plan 0030: the installed app's allowance key, approved from the wallet's own
//! browser through a ticket.

use axum::extract::{Json as JsonExtractor, Path as PathExtractor, State as StateExtractor};

use crate::payments::ApiError;
use crate::wallet::fixtures::{bearer, signup, test_state, wallet_fixture};
use crate::wallet::*;

fn request(session_key: &str) -> AllowanceTicketRequest {
    AllowanceTicketRequest {
        session_key: session_key.to_string(),
        currency: "usdc".into(),
        limit: 50.0,
        intent: "save".into(),
    }
}

async fn link_directly(state: &crate::AppState, email: &str, wallet: &str) {
    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "UPDATE users SET wallet = ?1 WHERE email = ?2",
            (wallet.to_string(), email.to_string()),
        )
        .await
        .expect("link");
}

/// The app names its key; the wallet's browser reads it with the ticket alone,
/// learns which wallet must sign, and closes it once. It cannot be read again.
#[tokio::test]
async fn an_allowance_ticket_is_read_by_the_wallet_browser_and_closed_once() {
    let (state, path) = test_state().await;
    let token = signup(&state, "pwa-buyer@example.com").await;
    let (wallet, _) = wallet_fixture(31);
    let (session_key, _) = wallet_fixture(32);
    link_directly(&state, "pwa-buyer@example.com", &wallet).await;

    let ticket = allowance_ticket_issue(
        StateExtractor(state.clone()),
        bearer(&token),
        JsonExtractor(request(&session_key)),
    )
    .await
    .expect("ticket")
    .0
    .ticket;

    let read = allowance_ticket_read(StateExtractor(state.clone()), PathExtractor(ticket.clone()))
        .await
        .expect("read")
        .0;
    assert_eq!(read.session_key, session_key);
    assert_eq!(read.wallet, wallet, "only the linked wallet may sign");
    assert_eq!(read.currency, "usdc");
    assert_eq!(read.intent, "save");
    assert!((read.limit - 50.0).abs() < f64::EPSILON);

    let _closed =
        allowance_ticket_done(StateExtractor(state.clone()), PathExtractor(ticket.clone()))
            .await
            .expect("done");
    let again =
        allowance_ticket_done(StateExtractor(state.clone()), PathExtractor(ticket.clone())).await;
    assert!(matches!(again, Err(ApiError::NotFound(_))));
    let reread = allowance_ticket_read(StateExtractor(state.clone()), PathExtractor(ticket)).await;
    assert!(matches!(reread, Err(ApiError::NotFound(_))));

    let _ = std::fs::remove_file(path);
}

/// No ticket without an account, without a linked wallet, or for a request the
/// budget page could never make.
#[tokio::test]
async fn an_allowance_ticket_is_refused_when_it_could_not_be_approved() {
    let (state, path) = test_state().await;
    let token = signup(&state, "no-wallet@example.com").await;
    let (session_key, _) = wallet_fixture(33);

    let anonymous = allowance_ticket_issue(
        StateExtractor(state.clone()),
        axum::http::HeaderMap::new(),
        JsonExtractor(request(&session_key)),
    )
    .await;
    assert!(matches!(anonymous, Err(ApiError::Unauthorized)));

    let unlinked = allowance_ticket_issue(
        StateExtractor(state.clone()),
        bearer(&token),
        JsonExtractor(request(&session_key)),
    )
    .await;
    assert!(matches!(unlinked, Err(ApiError::BadRequest(_))));

    let (wallet, _) = wallet_fixture(34);
    link_directly(&state, "no-wallet@example.com", &wallet).await;
    let bad = [
        AllowanceTicketRequest {
            session_key: "not-an-address".into(),
            ..request(&session_key)
        },
        AllowanceTicketRequest {
            currency: "doge".into(),
            ..request(&session_key)
        },
        AllowanceTicketRequest {
            intent: "withdraw".into(),
            ..request(&session_key)
        },
        AllowanceTicketRequest {
            limit: 0.0,
            ..request(&session_key)
        },
        AllowanceTicketRequest {
            limit: f64::NAN,
            ..request(&session_key)
        },
    ];
    for body in bad {
        let refused = allowance_ticket_issue(
            StateExtractor(state.clone()),
            bearer(&token),
            JsonExtractor(body),
        )
        .await;
        assert!(matches!(refused, Err(ApiError::BadRequest(_))));
    }

    let _ = std::fs::remove_file(path);
}

/// A wallet unlinked after the ticket was issued has nobody to sign for.
#[tokio::test]
async fn an_allowance_ticket_dies_with_the_link() {
    let (state, path) = test_state().await;
    let token = signup(&state, "unlinks@example.com").await;
    let (wallet, _) = wallet_fixture(35);
    let (session_key, _) = wallet_fixture(36);
    link_directly(&state, "unlinks@example.com", &wallet).await;

    let ticket = allowance_ticket_issue(
        StateExtractor(state.clone()),
        bearer(&token),
        JsonExtractor(request(&session_key)),
    )
    .await
    .expect("ticket")
    .0
    .ticket;

    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "UPDATE users SET wallet = NULL WHERE email = 'unlinks@example.com'",
            (),
        )
        .await
        .expect("unlink");

    let read = allowance_ticket_read(StateExtractor(state.clone()), PathExtractor(ticket)).await;
    assert!(matches!(read, Err(ApiError::NotFound(_))));

    let _ = std::fs::remove_file(path);
}

/// A ticket names the wallet linked when it was issued. Swapping in another
/// wallet since does not hand the approval to it.
#[tokio::test]
async fn an_allowance_ticket_is_not_moved_to_a_wallet_linked_after_it() {
    let (state, path) = test_state().await;
    let token = signup(&state, "relinks@example.com").await;
    let (wallet, _) = wallet_fixture(39);
    let (other, _) = wallet_fixture(40);
    let (session_key, _) = wallet_fixture(41);
    link_directly(&state, "relinks@example.com", &wallet).await;

    let ticket = allowance_ticket_issue(
        StateExtractor(state.clone()),
        bearer(&token),
        JsonExtractor(request(&session_key)),
    )
    .await
    .expect("ticket")
    .0
    .ticket;

    link_directly(&state, "relinks@example.com", &other).await;
    let read = allowance_ticket_read(StateExtractor(state.clone()), PathExtractor(ticket)).await;
    assert!(matches!(read, Err(ApiError::NotFound(_))));

    let _ = std::fs::remove_file(path);
}

/// A ticket past its ten minutes can be neither read nor closed, and the next
/// issue sweeps it away.
#[tokio::test]
async fn an_expired_allowance_ticket_is_gone() {
    let (state, path) = test_state().await;
    let token = signup(&state, "slow@example.com").await;
    let (wallet, _) = wallet_fixture(37);
    let (session_key, _) = wallet_fixture(38);
    link_directly(&state, "slow@example.com", &wallet).await;

    let ticket = allowance_ticket_issue(
        StateExtractor(state.clone()),
        bearer(&token),
        JsonExtractor(request(&session_key)),
    )
    .await
    .expect("ticket")
    .0
    .ticket;

    let connection = state.db.connect().expect("connect");
    connection
        .execute(
            "UPDATE allowance_tickets SET created_at = created_at - ?1 WHERE ticket = ?2",
            (ALLOWANCE_TICKET_TTL_SECS, ticket.clone()),
        )
        .await
        .expect("age");

    let read =
        allowance_ticket_read(StateExtractor(state.clone()), PathExtractor(ticket.clone())).await;
    assert!(matches!(read, Err(ApiError::NotFound(_))));
    let closed =
        allowance_ticket_done(StateExtractor(state.clone()), PathExtractor(ticket.clone())).await;
    assert!(matches!(closed, Err(ApiError::NotFound(_))));

    let _next = allowance_ticket_issue(
        StateExtractor(state.clone()),
        bearer(&token),
        JsonExtractor(request(&session_key)),
    )
    .await
    .expect("another ticket");
    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM allowance_tickets WHERE ticket = ?1",
            [ticket.as_str()],
        )
        .await
        .expect("count");
    let left: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("a row")
        .get(0)
        .expect("count");
    assert_eq!(left, 0, "the sweep removes an expired ticket");

    let _ = std::fs::remove_file(path);
}
