use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use solana_commitment_config::CommitmentConfig;
use solana_rpc_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::instruction::{AccountMeta, Instruction};
use solana_sdk::signer::keypair::Keypair;
use solana_sdk::signer::Signer;
use solana_sdk::transaction::Transaction;
use std::sync::Arc;
use tower::ServiceExt;

use super::claims::{
    claimed, confirm, minted_since, release, reserve, Claim, Reservation, IN_FLIGHT_SECS,
};
use super::mint::{full_space, holder_account, mint_instructions, mint_keypair, token_2022};
use super::names::badge_name;
use crate::progress::BADGES;

const CLAIM: Claim<'static> = Claim {
    user_id: "user-1",
    badge: "first_sale",
    cluster: "devnet",
};

async fn temp_db() -> (libsql::Database, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "payvand-badge-nft-test-{}.db",
        crate::auth::random_id()
    ));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    db.connect()
        .expect("connect")
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES ('user-1', 'one@example.com', 'x', NULL, 1)",
            (),
        )
        .await
        .expect("user");
    (db, path)
}

/// The token and the app must call a badge the same thing.
#[test]
fn every_badge_has_the_name_the_app_shows() {
    let locale =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/i18n/locales/en.json");
    let en: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(locale).expect("en.json")).expect("json");
    for badge in BADGES {
        assert_eq!(
            badge_name(badge.key),
            en["profile"]["progress"]["badges"][badge.key]["name"].as_str(),
            "{}",
            badge.key
        );
    }
    assert_eq!(badge_name("nope"), None);
}

#[test]
fn a_badge_always_has_the_same_mint_and_shares_it_with_nothing() {
    let authority = Keypair::new();
    let mint = |cluster: &str, user: &str, badge: &str| {
        mint_keypair(&authority, cluster, user, badge).pubkey()
    };
    let first = mint("devnet", "user-1", "first_sale");
    assert_eq!(first, mint("devnet", "user-1", "first_sale"));
    for other in [
        mint("mainnet-beta", "user-1", "first_sale"),
        mint("devnet", "user-2", "first_sale"),
        mint("devnet", "user-1", "first_payment"),
        // The parts cannot run into each other.
        mint("devnet", "user-1f", "irst_sale"),
        mint_keypair(&Keypair::new(), "devnet", "user-1", "first_sale").pubkey(),
    ] {
        assert_ne!(first, other);
    }
}

#[tokio::test]
async fn a_claim_is_reserved_once_and_a_lost_one_is_retried() {
    let (db, path) = temp_db().await;
    let at = |now: i64| reserve(&db, CLAIM, "wallet", "mint", now);

    assert_eq!(at(1_000).await.expect("first"), Reservation::Granted);
    assert_eq!(at(1_001).await.expect("double tap"), Reservation::InFlight);
    assert!(claimed(&db, "user-1", "devnet")
        .await
        .expect("read")
        .is_empty());
    // Old enough that the transaction either landed or never will. Only one
    // request takes it over.
    let later = 1_000 + IN_FLIGHT_SECS;
    assert_eq!(at(later).await.expect("lost"), Reservation::Granted);
    assert_eq!(at(later).await.expect("again"), Reservation::InFlight);

    confirm(&db, CLAIM).await.expect("confirm");
    let answer = Reservation::Claimed("mint".into());
    assert_eq!(at(later * 2).await.expect("claimed"), answer);
    let minted = |since: i64| minted_since(&db, "devnet", since);
    assert_eq!(minted(later - 1).await.expect("count"), 1);
    assert_eq!(minted(later).await.expect("count"), 0);
    // A claimed badge cannot be given back.
    release(&db, CLAIM).await.expect("release");
    assert_eq!(at(later * 2).await.expect("still claimed"), answer);
    // Another cluster is another token.
    let elsewhere = Claim {
        cluster: "localnet",
        ..CLAIM
    };
    let other = reserve(&db, elsewhere, "wallet", "mint-2", 1).await;
    assert_eq!(other.expect("elsewhere"), Reservation::Granted);
    release(&db, elsewhere).await.expect("release");
    let other = reserve(&db, elsewhere, "wallet", "mint-2", 1).await;
    assert_eq!(other.expect("free again"), Reservation::Granted);

    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn the_routes_need_an_account_and_a_known_badge() {
    let (db, path) = temp_db().await;
    let state = crate::AppState { db: Arc::new(db) };
    let connection = state.db.connect().expect("connect");
    let token = crate::auth::issue_session(&connection, "user-1")
        .await
        .expect("session");
    let send = |method: &str, path: &str, signed_in: bool| {
        let mut request = Request::builder().method(method).uri(path);
        if signed_in {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let router = crate::build_router(state.clone());
        let request = request.body(Body::empty()).expect("request");
        async move { router.oneshot(request).await.expect("response") }
    };
    let list = "/api/me/badge-nfts";
    let one = "/api/me/badge-nfts/first_sale";

    assert_eq!(
        send("GET", list, false).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send("POST", one, false).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let unknown = send("POST", "/api/me/badge-nfts/nope", true).await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    // Not earned, and no key set in tests either: refused both ways.
    assert_eq!(
        send("POST", one, true).await.status(),
        StatusCode::FORBIDDEN
    );

    let response = send("GET", list, true).await;
    let bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("body");
    let body: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(body["wallet_linked"], false);
    assert_eq!(body["claimed"], serde_json::json!([]));

    let _ = std::fs::remove_file(path);
}

/// Needs a validator: `solana-test-validator -r`, then
/// `cargo test a_real_validator -- --ignored`.
#[tokio::test]
#[ignore = "needs a local validator"]
async fn a_real_validator_mints_a_badge_that_cannot_be_moved() {
    let rpc = RpcClient::new_with_commitment(
        "http://127.0.0.1:8899".to_string(),
        CommitmentConfig::confirmed(),
    );
    let authority = Keypair::new();
    let holder = Keypair::new();
    let stranger = Keypair::new();
    for key in [&authority, &holder] {
        let signature = rpc
            .request_airdrop(&key.pubkey(), 1_000_000_000)
            .await
            .expect("airdrop");
        while !rpc.confirm_transaction(&signature).await.expect("status") {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
    }

    // The longest name there is, with a long address.
    let name = BADGES
        .iter()
        .filter_map(|badge| badge_name(badge.key))
        .max_by_key(|name| name.len())
        .expect("a name");
    let uri = "https://payvand-app.vercel.app/nft/badge/airdrop_received.json";
    let mint = mint_keypair(&authority, "localnet", "user-1", "first_sale");
    let rent = rpc
        .get_minimum_balance_for_rent_exemption(full_space(name, uri) as usize)
        .await
        .expect("rent");
    let instructions = mint_instructions(
        &authority.pubkey(),
        &mint.pubkey(),
        &holder.pubkey(),
        name,
        uri,
        rent,
    );
    let signers = [&mint];
    let submit = || crate::faucet::submit("localnet", &authority, &signers, &instructions);
    let sent = submit().await.expect("sent");
    assert!(
        matches!(sent, crate::faucet::Submitted::Landed(_)),
        "{sent:?}"
    );

    // The size this server works out is the size the program made it.
    let account = rpc.get_account(&mint.pubkey()).await.expect("mint");
    assert_eq!(account.owner, token_2022());
    assert_eq!(account.data.len() as u64, full_space(name, uri));
    assert_eq!(account.lamports, rent);
    // No mint authority is left, and there is one token.
    assert_eq!(&account.data[..4], &[0; 4]);
    assert_eq!(&account.data[36..44], &1u64.to_le_bytes());

    // A second mint of the same badge is refused by the chain itself.
    let again = submit().await.expect("answered");
    assert_eq!(again, crate::faucet::Submitted::Failed);

    // TransferChecked to someone else, signed by the holder.
    let from = holder_account(&holder.pubkey(), &mint.pubkey());
    let to = holder_account(&stranger.pubkey(), &mint.pubkey());
    let open = Instruction {
        program_id: crate::spl::ata_program(),
        accounts: vec![
            AccountMeta::new(holder.pubkey(), true),
            AccountMeta::new(to, false),
            AccountMeta::new_readonly(stranger.pubkey(), false),
            AccountMeta::new_readonly(mint.pubkey(), false),
            AccountMeta::new_readonly(crate::spl::system_program(), false),
            AccountMeta::new_readonly(token_2022(), false),
        ],
        data: vec![1],
    };
    let mut data = vec![12];
    data.extend_from_slice(&1u64.to_le_bytes());
    data.push(0);
    let transfer = Instruction {
        program_id: token_2022(),
        accounts: vec![
            AccountMeta::new(from, false),
            AccountMeta::new_readonly(mint.pubkey(), false),
            AccountMeta::new(to, false),
            AccountMeta::new_readonly(holder.pubkey(), true),
        ],
        data,
    };
    let blockhash = rpc.get_latest_blockhash().await.expect("blockhash");
    let refused = rpc
        .simulate_transaction(&Transaction::new_signed_with_payer(
            &[open, transfer],
            Some(&holder.pubkey()),
            &[&holder],
            blockhash,
        ))
        .await
        .expect("simulated")
        .value;
    // TokenError::NonTransferable
    let reason = format!("{:?}", refused.err.expect("refused"));
    assert!(reason.contains("Custom(37)"), "{reason} {:?}", refused.logs);
}
