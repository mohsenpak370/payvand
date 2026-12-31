//! `GET` and `POST /api/faucet`.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;
use solana_sdk::instruction::Instruction;
use solana_sdk::signer::Signer;
use std::str::FromStr;

use crate::auth;
use crate::keypair_from_env;
use crate::payments::{self, bad, ApiError, ApiResult};
use crate::spl::{ata_for, create_ata_ix, sol_transfer_ix, token_transfer_ix};
use crate::{rate_limit, AppState};

use super::amounts::{
    hands_out, kids_daily_claims, sol_lamports, token_base_units, KIDS_TOKEN_BASE_UNITS,
};
use super::claims::{claimed, record, record_kids, release, release_kids, reserve, reserve_kids};
use super::send::send;

/// Account claims one address may try in an hour. The route's own limit is higher,
/// for a class of kids behind one address.
const ACCOUNT_TRIES_AN_HOUR: u32 = 6;

/// What the endpoint hands out, so the card can say the amounts without copying
/// them from the server's constants.
#[derive(Debug, Serialize)]
pub struct FaucetStatus {
    /// True when this account can claim right now.
    pub claimable: bool,
    pub claimed: bool,
    /// The wallet the tokens would go to, when one is linked.
    pub wallet: Option<String>,
    pub cluster: String,
    pub sol_lamports: u64,
    pub token_base_units: u64,
    /// Why `claimable` is false, when it is: linked wallet missing, already
    /// claimed, mainnet, or an unconfigured treasury.
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ClaimResponse {
    pub signature: String,
    pub sol_lamports: u64,
    pub token_base_units: u64,
}

/// The body of a kids claim. A kids wallet lives in the browser and has no
/// account, so the request names it, and the one stablecoin the child picked. The
/// account claim sends no body.
#[derive(Debug, Deserialize)]
pub struct KidsClaim {
    pub wallet: String,
    /// `usdc` or `eurc`.
    pub currency: String,
}

/// `GET /api/faucet` — whether this account can claim, and for how much.
pub async fn status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<FaucetStatus>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let cluster = payments::default_cluster();
    let claimed = claimed(&state, &user.id).await?;
    let treasury = keypair_from_env("FAUCET_KEYPAIR");
    let wallet = user.wallet.filter(|address| !address.trim().is_empty());

    let reason = if !hands_out(&cluster) {
        Some("Starter tokens are only for the devnet build of Payvand.".to_string())
    } else if treasury.is_none() {
        Some("Starter tokens are not configured on this server yet.".to_string())
    } else if claimed {
        Some("This account has already claimed its starter tokens.".to_string())
    } else if wallet.is_none() {
        Some("Link a wallet first, and the tokens go straight to it.".to_string())
    } else {
        None
    };

    Ok(Json(FaucetStatus {
        claimable: reason.is_none(),
        claimed,
        wallet,
        cluster,
        sol_lamports: sol_lamports(),
        token_base_units: token_base_units(),
        reason,
    }))
}

/// `POST /api/faucet` — sends the starter tokens to the linked wallet, once.
///
/// The row is reserved before anything is sent: two taps in the same second are
/// one claim, and a claim that the cluster never accepted is released so the
/// person can try again.
///
/// A body naming a wallet is a kids claim (plan 0035): once per wallet, with no
/// account, and only while `KIDS_FAUCET_DAILY_CLAIMS` allows it.
pub async fn claim(
    State(state): State<AppState>,
    headers: HeaderMap,
    kids: Option<Json<KidsClaim>>,
) -> ApiResult<Json<ClaimResponse>> {
    if let Some(Json(kids)) = kids {
        return claim_for_kids(&state, &kids, kids_daily_claims()).await;
    }
    // One claim per account is the rule below; this is the floor under a script
    // that retries, and it keeps the treasury from being probed.
    rate_limit::hit(
        &state.db,
        "faucet-account",
        &rate_limit::caller(&headers),
        ACCOUNT_TRIES_AN_HOUR,
        rate_limit::HOUR,
    )
    .await?;
    let user = auth::require_user(&state.db, &headers).await?;
    let cluster = payments::default_cluster();
    if !hands_out(&cluster) {
        return Err(ApiError::Forbidden(
            "Starter tokens are only for the devnet build of Payvand.".into(),
        ));
    }
    // A deployment without a treasury is a misconfiguration, not the caller's
    // problem: the card never offers the button in that case, so this is the
    // guard behind it, logged where an operator will see it.
    let treasury = keypair_from_env("FAUCET_KEYPAIR").ok_or_else(|| {
        ApiError::Internal("FAUCET_KEYPAIR is not set, so no claim can be sent.".into())
    })?;
    let wallet_address = user
        .wallet
        .clone()
        .filter(|address| !address.trim().is_empty())
        .ok_or_else(|| bad("Link a wallet first, and the tokens go straight to it."))?;
    let wallet = Pubkey::from_str(wallet_address.trim())
        .map_err(|_| bad("The linked wallet is not a valid Solana address."))?;

    reserve(&state, &user.id, &wallet_address, &cluster).await?;

    let sol = sol_lamports();
    let tokens = token_base_units();
    let mut instructions = vec![sol_transfer_ix(&treasury.pubkey(), &wallet, sol)];
    for currency in ["usdc", "eurc"] {
        if let Some(mint) = payments::mint_for(currency, &cluster) {
            instructions.extend(token_grant(&treasury.pubkey(), &wallet, &mint, tokens));
        }
    }
    let signature = match send(&cluster, &treasury, instructions).await {
        Ok(signature) => signature,
        Err(error) => {
            // Nothing landed, so the claim is not spent.
            release(&state, &user.id).await;
            return Err(error);
        }
    };

    record(&state, &user.id, &signature).await?;
    crate::progress::airdrop_received(&state.db, &user.id).await;
    Ok(Json(ClaimResponse {
        signature,
        sol_lamports: sol,
        token_base_units: tokens,
    }))
}

/// The claim of a wallet with no account behind it: 10 of the picked stablecoin
/// from the same treasury. The page allows one per device; here it is one per
/// wallet, and the daily cap stands where the account did.
pub(super) async fn claim_for_kids(
    state: &AppState,
    claim: &KidsClaim,
    daily_cap: u64,
) -> ApiResult<Json<ClaimResponse>> {
    let cluster = payments::default_cluster();
    if !hands_out(&cluster) || daily_cap == 0 {
        return Err(ApiError::Forbidden(
            "Kids test money is not available here.".into(),
        ));
    }
    let wallet = Pubkey::from_str(claim.wallet.trim())
        .map_err(|_| bad("This is not a valid Solana address."))?;
    let currency = claim.currency.as_str();
    let mint = payments::mint_for(currency, &cluster).ok_or_else(|| bad("Pick USDC or EURC."))?;
    let treasury = keypair_from_env("FAUCET_KEYPAIR").ok_or_else(|| {
        ApiError::Internal("FAUCET_KEYPAIR is not set, so no claim can be sent.".into())
    })?;
    // The parsed key, not the text it came in: one wallet is one row.
    let address = wallet.to_string();
    reserve_kids(
        state,
        &address,
        &cluster,
        currency,
        daily_cap,
        auth::unix_now(),
    )
    .await?;

    let grant = token_grant(&treasury.pubkey(), &wallet, &mint, KIDS_TOKEN_BASE_UNITS);
    let signature = match send(&cluster, &treasury, grant.to_vec()).await {
        Ok(signature) => signature,
        Err(error) => {
            release_kids(state, &address).await;
            return Err(error);
        }
    };
    record_kids(state, &address, &signature).await?;
    Ok(Json(ClaimResponse {
        signature,
        sol_lamports: 0,
        token_base_units: KIDS_TOKEN_BASE_UNITS,
    }))
}

/// Opens the wallet's token account, if it has none, and fills it. The treasury
/// pays that account's rent, which is why a claim is one transaction: the tokens
/// arrive and the account exists when it lands.
pub(super) fn token_grant(
    sender: &Pubkey,
    wallet: &Pubkey,
    mint: &Pubkey,
    tokens: u64,
) -> [Instruction; 2] {
    [
        create_ata_ix(sender, wallet, mint),
        token_transfer_ix(
            &ata_for(sender, mint),
            &ata_for(wallet, mint),
            sender,
            tokens,
        ),
    ]
}
