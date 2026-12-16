//! Shared by the wallet tests: a migrated database, signed-in accounts and
//! deterministic wallets.

use axum::extract::{Json as JsonExtractor, State as StateExtractor};
use axum::http::HeaderMap;
use ed25519_dalek::{Signer, SigningKey};

use crate::auth;

pub(super) async fn test_state() -> (crate::AppState, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("payvand-wallet-test-{}.db", auth::random_id()));
    let db = libsql::Builder::new_local(&path)
        .build()
        .await
        .expect("temp db");
    crate::db::migrate(&db).await.expect("migrate");
    (
        crate::AppState {
            db: std::sync::Arc::new(db),
        },
        path,
    )
}

pub(super) fn bearer(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        axum::http::header::AUTHORIZATION,
        format!("Bearer {token}").parse().expect("header value"),
    );
    headers
}

pub(super) async fn signup(state: &crate::AppState, email: &str) -> String {
    crate::auth::signup(
        StateExtractor(state.clone()),
        JsonExtractor(crate::auth::SignupRequest {
            email: email.to_string(),
            password: "correct horse battery staple".into(),
        }),
    )
    .await
    .expect("signup")
    .0
    .token
}

/// A deterministic wallet: address in base58, key ready to sign.
pub(super) fn wallet_fixture(seed: u8) -> (String, SigningKey) {
    let key = SigningKey::from_bytes(&[seed; 32]);
    let address = bs58::encode(key.verifying_key().to_bytes()).into_string();
    (address, key)
}

pub(super) fn sign_base58(key: &SigningKey, message: &str) -> String {
    bs58::encode(key.sign(message.as_bytes()).to_bytes()).into_string()
}

/// Issues Sign In With Solana fields from the local dev host, as the app does
/// before it opens the wallet.
pub(super) async fn issue_sign_in(
    state: &crate::AppState,
    purpose: super::ChallengePurpose,
) -> super::SignInInput {
    super::sign_in_input(
        StateExtractor(state.clone()),
        JsonExtractor(super::SignInInputRequest {
            purpose,
            domain: "localhost:3000".into(),
        }),
    )
    .await
    .expect("sign-in input")
    .0
    .input
}

/// The request a wallet's `solana:signIn` answer becomes: the address it
/// signed as, its signature over the standard text, and the nonce.
pub(super) fn signed_in(
    input: &super::SignInInput,
    address: &str,
    key: &SigningKey,
) -> super::WalletSignatureRequest {
    super::WalletSignatureRequest {
        address: address.to_string(),
        signature: sign_base58(key, &super::sign_in::message_text(input, address)),
        nonce: input.nonce.clone(),
    }
}
