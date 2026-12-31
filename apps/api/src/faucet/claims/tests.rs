use std::sync::Arc;

use super::super::amounts::KIDS_TOKEN_BASE_UNITS;
use super::super::handler::{claim_for_kids, token_grant, KidsClaim};
use super::*;

/// 2026-01-01 00:00:00 UTC.
const DAY: i64 = 1_767_225_600;

async fn test_state() -> (AppState, std::path::PathBuf) {
    let path =
        std::env::temp_dir().join(format!("payvand-kids-faucet-test-{}.db", auth::random_id()));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    (AppState { db: Arc::new(db) }, path)
}

#[tokio::test]
async fn a_kids_wallet_claims_once_ever() {
    let (state, path) = test_state().await;
    reserve_kids(&state, "A", "devnet", "usdc", 5, DAY)
        .await
        .expect("first claim");
    record_kids(&state, "A", "sig").await.expect("record");
    // A recorded claim is not given back, the same day or a later one.
    release_kids(&state, "A").await;
    for now in [DAY + 1, DAY + 10 * 86_400] {
        assert!(matches!(
            reserve_kids(&state, "A", "devnet", "usdc", 5, now).await,
            Err(ApiError::Conflict(_))
        ));
    }
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn the_daily_cap_holds_until_the_next_utc_day() {
    let (state, path) = test_state().await;
    for wallet in ["A", "B"] {
        reserve_kids(&state, wallet, "devnet", "usdc", 2, DAY)
            .await
            .expect("under the cap");
    }
    assert!(matches!(
        reserve_kids(&state, "C", "devnet", "usdc", 2, DAY + 86_399).await,
        Err(ApiError::KidsDailyLimit)
    ));
    // A send that failed gives its slot back.
    release_kids(&state, "B").await;
    reserve_kids(&state, "C", "devnet", "usdc", 2, DAY + 86_399)
        .await
        .expect("the released slot");
    reserve_kids(&state, "D", "devnet", "usdc", 2, DAY + 86_400)
        .await
        .expect("a new day");
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn claims_racing_for_the_last_slot_take_it_once() {
    let (state, path) = test_state().await;
    let (first, second) = tokio::join!(
        reserve_kids(&state, "A", "devnet", "usdc", 1, DAY),
        reserve_kids(&state, "B", "devnet", "usdc", 1, DAY)
    );
    assert!(!(first.is_ok() && second.is_ok()), "both took one slot");
    let connection = state.db.connect().expect("connect");
    let mut rows = connection
        .query("SELECT COUNT(*) FROM kids_faucet_claims", ())
        .await
        .expect("count");
    let count: i64 = rows
        .next()
        .await
        .expect("row")
        .expect("row")
        .get(0)
        .expect("n");
    assert!(count <= 1);
    let _ = std::fs::remove_file(path);
}

fn kids_claim(wallet: &str, currency: &str) -> KidsClaim {
    KidsClaim {
        wallet: wallet.into(),
        currency: currency.into(),
    }
}

#[tokio::test]
async fn kids_claims_are_closed_at_zero_and_refuse_what_they_cannot_send() {
    let (state, path) = test_state().await;
    let wallet = "9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin";
    assert!(matches!(
        claim_for_kids(&state, &kids_claim(wallet, "usdc"), 0).await,
        Err(ApiError::Forbidden(_))
    ));
    for refused in [
        kids_claim("not a wallet", "usdc"),
        kids_claim(wallet, "sol"),
        kids_claim(wallet, ""),
    ] {
        assert!(matches!(
            claim_for_kids(&state, &refused, 5).await,
            Err(ApiError::BadRequest(_))
        ));
    }
    let _ = std::fs::remove_file(path);
}

/// Runs the real grant against devnet without a key and without sending it:
/// proves the treasury holds both tokens and the network accepts the transfer.
/// `KIDS_TREASURY=<address> cargo test --lib devnet_would_accept -- --ignored`
#[tokio::test]
#[ignore = "reads devnet"]
async fn devnet_would_accept_a_kids_grant() {
    use solana_rpc_client_api::config::RpcSimulateTransactionConfig;
    use solana_sdk::signer::Signer;

    let treasury: solana_pubkey::Pubkey = std::env::var("KIDS_TREASURY")
        .expect("KIDS_TREASURY")
        .parse()
        .expect("an address");
    let rpc = solana_rpc_client::nonblocking::rpc_client::RpcClient::new(
        "https://api.devnet.solana.com".to_string(),
    );
    for currency in ["usdc", "eurc"] {
        let wallet = solana_sdk::signer::keypair::Keypair::new().pubkey();
        let mint = crate::payments::mint_for(currency, "devnet").expect("mint");
        let message = solana_sdk::message::Message::new(
            &token_grant(&treasury, &wallet, &mint, KIDS_TOKEN_BASE_UNITS),
            Some(&treasury),
        );
        let result = rpc
            .simulate_transaction_with_config(
                &solana_sdk::transaction::Transaction::new_unsigned(message),
                RpcSimulateTransactionConfig {
                    sig_verify: false,
                    replace_recent_blockhash: true,
                    ..RpcSimulateTransactionConfig::default()
                },
            )
            .await
            .expect("devnet answers")
            .value;
        assert!(
            result.err.is_none(),
            "{currency}: {:?} {:?}",
            result.err,
            result.logs
        );
    }
}

/// The account claim sends no body, so it still answers "sign in" rather than
/// falling into the kids path, and a kids body needs no session to be read. The
/// coin is a bad one, so the test can never send anything.
#[tokio::test]
async fn the_body_decides_which_claim_a_request_is() {
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use tower::ServiceExt;

    let (state, path) = test_state().await;
    let app = crate::build_router(state);
    let account = Request::post("/api/faucet")
        .body(Body::empty())
        .expect("request");
    let kids = Request::post("/api/faucet")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"wallet":"x","currency":"sol"}"#))
        .expect("request");
    let account = app.clone().oneshot(account).await.expect("answer");
    assert_eq!(account.status(), StatusCode::UNAUTHORIZED);
    // Refused for what it asks, not for a missing session.
    let kids = app.oneshot(kids).await.expect("answer");
    assert_eq!(kids.status(), StatusCode::BAD_REQUEST);
    let _ = std::fs::remove_file(path);
}

/// A class shares one address, so kids get 40 tries an hour there, while account
/// claims keep their 6. The bad coin means nothing can be sent.
#[tokio::test]
async fn a_class_behind_one_address_has_room_and_account_claims_keep_their_limit() {
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use tower::ServiceExt;

    let (state, path) = test_state().await;
    let app = crate::build_router(state);
    let send = |kids: bool| {
        let request = Request::post("/api/faucet").header("x-forwarded-for", "203.0.113.7");
        let request = if kids {
            request
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"wallet":"x","currency":"sol"}"#))
        } else {
            request.body(Body::empty())
        };
        let app = app.clone();
        async move {
            let answer = app.oneshot(request.expect("request")).await;
            answer.expect("answer").status()
        }
    };
    for _ in 0..6 {
        assert_eq!(send(false).await, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(send(false).await, StatusCode::TOO_MANY_REQUESTS);
    // Seven of the address's forty are used; the other thirty-three are open.
    for _ in 0..33 {
        assert_eq!(send(true).await, StatusCode::BAD_REQUEST);
    }
    assert_eq!(send(true).await, StatusCode::TOO_MANY_REQUESTS);
    let _ = std::fs::remove_file(path);
}
