//! Sign In With Solana: how a wallet proves it is yours, for a link and for a
//! sign-in.
//!
//! It is the only proof the API accepts. A plain message signature cannot be
//! tied to a site: a wallet shows the text and signs it wherever it is asked,
//! so a lookalike page could relay Payvand's text and use the signature to sign
//! in as its owner. A sign-in names its domain in a field the wallet itself
//! compares with the page asking, and warns on a mismatch.
//!
//! It also fits a phone: the fields come before the address, so Android's
//! Mobile Wallet Adapter connects and signs in one visit, inside the one tap
//! Chrome allows to open an app.
//!
//! The server issues the sign-in fields first, without an address. The
//! wallet connects and signs the standard message built from them in the same
//! visit (`solana:signIn`), and adds its own address. The follow-up call names
//! the nonce. The server rebuilds the exact text from what it stored plus the
//! claimed address, and checks the signature over that text. A wallet that
//! changed any field, or signed for another domain, another purpose or another
//! address, does not verify. The nonce is single use, removed in the same
//! statement that reads it, and lives five minutes.
//!
//! The message carries no issue or expiry time. The server enforces both, and
//! a wallet that checks them against a phone clock running a few minutes off
//! would refuse a request that is still good.
//!
//! The text follows `createSignInMessageText` in `@solana/wallet-standard-util`,
//! the format the wallets build and the reference `verifySignIn` checks.

use axum::extract::{Json, State};
use serde::{Deserialize, Serialize};

use crate::auth;
use crate::payments::{self, ApiError, ApiResult};

use super::model::ChallengePurpose;

/// A sign-in is good for five minutes and works once.
pub const SIGN_IN_TTL_SECS: i64 = 300;

/// The SIWS message version. The only one there is.
pub const SIGN_IN_VERSION: &str = "1";

/// 64 bytes in base58 are never more characters than this. Checked before
/// decoding, whose cost grows with the square of the length.
const MAX_SIGNATURE_LEN: usize = 88;

/// Local dev servers, the same two the CORS layer lets in.
const DEV_ORIGINS: [&str; 2] = ["http://localhost:3000", "http://127.0.0.1:3000"];

/// `POST /api/auth/wallet/sign-in-input`: what the app is about to ask for, and
/// the host it is asking from.
#[derive(Debug, Deserialize)]
pub struct SignInInputRequest {
    pub purpose: ChallengePurpose,
    /// The page's `location.host`. A wallet warns when this does not match the
    /// page, so it has to be the real one, and it has to be ours.
    pub domain: String,
}

/// The fields of a `solana:signIn` request, named as the wallet standard names
/// them so the app can pass them on unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInInput {
    pub domain: String,
    pub statement: String,
    pub uri: String,
    pub version: String,
    pub nonce: String,
}

#[derive(Debug, Serialize)]
pub struct SignInInputResponse {
    pub purpose: ChallengePurpose,
    pub expires_at: i64,
    pub input: SignInInput,
}

/// The sentence the wallet shows above the fields. One line: the format ends a
/// statement at its first line break.
fn statement(purpose: ChallengePurpose) -> &'static str {
    match purpose {
        ChallengePurpose::Link => {
            "Link this wallet to your Payvand account. This signature only proves this wallet is yours. It authorises no transaction."
        }
        ChallengePurpose::Signin => {
            "Sign in to Payvand. This signature only proves this wallet is yours. It authorises no transaction."
        }
    }
}

/// The origin a sign-in may name, found by its host: the deployed web app, and
/// the local dev server only when the deployment is itself a local one.
/// Anything else is refused, so a lookalike site cannot get a sign-in issued
/// under its own name and have it accepted here.
fn origin_for_domain(domain: &str) -> Option<String> {
    allowed_origins(&auth::frontend_base_url())
        .into_iter()
        .find(|origin| host_of(origin).as_deref() == Some(domain))
}

/// The web app's own origin, plus the dev servers when that origin is one of
/// them. A production API never names `localhost` in a sign-in, so nothing a
/// wallet might treat leniently there can be signed for it.
fn allowed_origins(frontend: &str) -> Vec<String> {
    let mut origins = vec![frontend.to_string()];
    let local = DEV_ORIGINS
        .iter()
        .any(|dev| host_of(dev).is_some() && host_of(dev) == host_of(frontend));
    if local {
        origins.extend(DEV_ORIGINS.iter().map(|origin| (*origin).to_string()));
    }
    origins
}

/// `host[:port]` as a browser's `location.host` writes it: the port only when
/// it is not the scheme's default.
fn host_of(origin: &str) -> Option<String> {
    let url = url::Url::parse(origin).ok()?;
    let host = url.host_str()?;
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    })
}

fn input_for(purpose: ChallengePurpose, domain: String, uri: String, nonce: String) -> SignInInput {
    SignInInput {
        domain,
        statement: statement(purpose).to_string(),
        uri,
        version: SIGN_IN_VERSION.to_string(),
        nonce,
    }
}

/// The exact text a wallet signs for `input` and `address`, field for field as
/// `createSignInMessageText` writes it.
pub(super) fn message_text(input: &SignInInput, address: &str) -> String {
    format!(
        "{domain} wants you to sign in with your Solana account:\n\
         {address}\n\
         \n\
         {statement}\n\
         \n\
         URI: {uri}\n\
         Version: {version}\n\
         Nonce: {nonce}",
        domain = input.domain,
        statement = input.statement,
        uri = input.uri,
        version = input.version,
        nonce = input.nonce,
    )
}

/// Step 1: issue the fields of a sign-in, before any address is known.
pub async fn sign_in_input(
    State(state): State<crate::AppState>,
    Json(request): Json<SignInInputRequest>,
) -> ApiResult<Json<SignInInputResponse>> {
    let uri = origin_for_domain(&request.domain).ok_or_else(|| {
        ApiError::BadRequest("A wallet sign-in can only be asked for from Payvand itself.".into())
    })?;

    let connection = state.db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();
    let expires_at = now + SIGN_IN_TTL_SECS;
    let nonce = auth::random_id();

    connection
        .execute(
            "INSERT INTO wallet_sign_in_requests \
             (nonce, purpose, domain, uri, issued_at, expires_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (
                nonce.clone(),
                request.purpose.as_str().to_string(),
                request.domain.clone(),
                uri.clone(),
                now,
                expires_at,
            ),
        )
        .await
        .map_err(auth::internal)?;

    // Opportunistic cleanup of anything long expired.
    let _ = connection
        .execute(
            "DELETE FROM wallet_sign_in_requests WHERE expires_at <= ?1",
            [now],
        )
        .await;

    Ok(Json(SignInInputResponse {
        purpose: request.purpose,
        expires_at,
        input: input_for(request.purpose, request.domain, uri, nonce),
    }))
}

/// Takes the sign-in named by `nonce` out of the store, checks its purpose and
/// expiry, and verifies `signature` over the text rebuilt for `address`.
///
/// The row is read, then claimed by a `DELETE` that must remove exactly it, so
/// two calls with one nonce cannot both pass, and a failed attempt spends it
/// too. This avoids `DELETE … RETURNING`: on a remote (Hrana) connection a
/// writing statement read through a cursor leaves the stream closed on the
/// server, and the caller's next statement on `connection` fails with "stream
/// not found".
pub(super) async fn consume_sign_in(
    connection: &libsql::Connection,
    address: &str,
    purpose: ChallengePurpose,
    nonce: &str,
    signature: &str,
) -> ApiResult<()> {
    payments::parse_pubkey(address, "address")?;
    if signature.len() > MAX_SIGNATURE_LEN {
        return Err(ApiError::BadRequest("signature must be 64 bytes".into()));
    }
    let now = auth::unix_now();
    let spent =
        || ApiError::BadRequest("That request expired or was already used — start again.".into());

    let (stored_purpose, domain, uri, expires_at) = {
        let mut rows = connection
            .query(
                "SELECT purpose, domain, uri, expires_at FROM wallet_sign_in_requests \
                 WHERE nonce = ?1",
                [nonce],
            )
            .await
            .map_err(auth::internal)?;
        let row = rows
            .next()
            .await
            .map_err(auth::internal)?
            .ok_or_else(spent)?;
        let found: (String, String, String, i64) = (
            row.get(0).map_err(auth::internal)?,
            row.get(1).map_err(auth::internal)?,
            row.get(2).map_err(auth::internal)?,
            row.get(3).map_err(auth::internal)?,
        );
        found
    };

    let claimed = connection
        .execute(
            "DELETE FROM wallet_sign_in_requests WHERE nonce = ?1",
            [nonce],
        )
        .await
        .map_err(auth::internal)?;
    if claimed != 1 {
        return Err(spent());
    }

    if expires_at <= now {
        return Err(ApiError::BadRequest(
            "That request expired — start again.".into(),
        ));
    }

    let wanted = ChallengePurpose::parse(&stored_purpose)
        .ok_or_else(|| ApiError::Internal("unknown sign-in purpose".into()))?;
    if wanted != purpose {
        return Err(ApiError::BadRequest(
            "That signature was requested for a different purpose.".into(),
        ));
    }

    let input = input_for(wanted, domain, uri, nonce.to_string());
    verify_signature(address, &message_text(&input, address), signature)
}

/// Checks `signature` (base58, 64 bytes) over `message` for `address`.
fn verify_signature(address: &str, message: &str, signature: &str) -> ApiResult<()> {
    let pubkey = payments::parse_pubkey(address, "address")?;
    let bytes: [u8; 64] = bs58::decode(signature)
        .into_vec()
        .map_err(|_| ApiError::BadRequest("signature must be base58 encoded".into()))?
        .try_into()
        .map_err(|_| ApiError::BadRequest("signature must be 64 bytes".into()))?;

    let key = ed25519_dalek::VerifyingKey::from_bytes(&pubkey.to_bytes())
        .map_err(|_| ApiError::BadRequest("address is not a valid public key".into()))?;
    let signature = ed25519_dalek::Signature::from_bytes(&bytes);

    key.verify_strict(message.as_bytes(), &signature)
        .map_err(|_| ApiError::BadRequest("that signature does not match this wallet".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text is the one `createSignInMessageText` writes for the same
    /// fields. Copied from its output, so a change on either side shows here.
    #[test]
    fn the_text_matches_the_wallet_standard_format() {
        let input = SignInInput {
            domain: "payvand.app".into(),
            statement: "Sign in.".into(),
            uri: "https://payvand.app".into(),
            version: "1".into(),
            nonce: "abc123".into(),
        };
        assert_eq!(
            message_text(&input, "Addr111"),
            "payvand.app wants you to sign in with your Solana account:\n\
             Addr111\n\
             \n\
             Sign in.\n\
             \n\
             URI: https://payvand.app\n\
             Version: 1\n\
             Nonce: abc123"
        );
    }

    #[test]
    fn a_statement_is_one_line() {
        for purpose in [ChallengePurpose::Link, ChallengePurpose::Signin] {
            assert!(!statement(purpose).contains('\n'));
        }
    }

    #[test]
    fn a_host_is_written_as_location_host_writes_it() {
        assert_eq!(
            host_of("http://localhost:3000").as_deref(),
            Some("localhost:3000")
        );
        assert_eq!(
            host_of("https://payvand.app").as_deref(),
            Some("payvand.app")
        );
        assert_eq!(
            host_of("https://payvand.app:443").as_deref(),
            Some("payvand.app")
        );
    }

    #[test]
    fn a_deployed_app_does_not_accept_the_dev_hosts() {
        let deployed = allowed_origins("https://payvand.app");
        assert_eq!(deployed, vec!["https://payvand.app".to_string()]);

        let local = allowed_origins("http://localhost:3000");
        assert!(local.iter().any(|origin| origin == "http://127.0.0.1:3000"));
    }

    #[test]
    fn only_our_own_hosts_may_be_named() {
        assert_eq!(
            origin_for_domain("localhost:3000").as_deref(),
            Some("http://localhost:3000")
        );
        assert!(origin_for_domain("evil.example").is_none());
        assert!(origin_for_domain("localhost:3001").is_none());
        assert!(origin_for_domain("").is_none());
    }
}
