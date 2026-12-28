//! `GET /api/me/badge-nfts` and `POST /api/me/badge-nfts/{badge}`.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Serialize;
use solana_commitment_config::CommitmentConfig;
use solana_pubkey::Pubkey;
use solana_rpc_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::signer::keypair::Keypair;
use solana_sdk::signer::Signer;

use crate::auth;
use crate::faucet::{hands_out, submit, Submitted};
use crate::keypair_from_env;
use crate::payments::{self, bad, ApiError, ApiResult};
use crate::sponsor::cap_from_env;

use super::claims::{claimed, confirm, minted_since, release, reserve, Claim, Reservation};
use super::mint::{full_space, mint_instructions, mint_keypair};
use super::names::badge_name;

/// Where a token's picture and description are served when this deployment is
/// not given a public address: what is written on chain outlives a dev server.
const PUBLIC_SITE: &str = "https://payvand-app.vercel.app";

/// The most NFTs handed out in a day, for everyone together, unless
/// `BADGE_NFT_DAILY_TOTAL` says otherwise. Accounts are free to make and some
/// badges take a minute to earn, while every mint costs the platform its rent.
const DAILY_TOTAL: u32 = 200;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct BadgeNft {
    pub badge: String,
    pub mint: String,
}

#[derive(Debug, Serialize)]
pub struct BadgeNftStatus {
    /// Whether this deployment hands out badge NFTs at all.
    pub available: bool,
    pub wallet_linked: bool,
    pub cluster: String,
    pub claimed: Vec<BadgeNft>,
}

/// The key that pays for the mints and signs them. The faucet's treasury is
/// test money, so it can stand in; on a real chain only the named key will do.
fn authority(cluster: &str) -> Option<Keypair> {
    keypair_from_env("BADGE_NFT_KEYPAIR").or_else(|| {
        hands_out(cluster)
            .then(|| keypair_from_env("FAUCET_KEYPAIR"))
            .flatten()
    })
}

fn metadata_uri(badge: &str) -> String {
    let base = auth::frontend_base_url();
    let base = if base.starts_with("https://") {
        base.as_str()
    } else {
        PUBLIC_SITE
    };
    format!("{base}/nft/badge/{badge}.json")
}

fn wallet_of(user: &auth::User) -> Option<&str> {
    user.wallet
        .as_deref()
        .map(str::trim)
        .filter(|wallet| !wallet.is_empty())
}

pub async fn status(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<BadgeNftStatus>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let cluster = payments::default_cluster();
    let claimed = claimed(&state.db, &user.id, &cluster)
        .await?
        .into_iter()
        .map(|(badge, mint)| BadgeNft { badge, mint })
        .collect();
    Ok(Json(BadgeNftStatus {
        available: authority(&cluster).is_some(),
        wallet_linked: wallet_of(&user).is_some(),
        cluster,
        claimed,
    }))
}

/// Mints the NFT of a badge this account has earned into its linked wallet.
/// Claiming one it already has answers with that one.
pub async fn claim(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(badge): Path<String>,
) -> ApiResult<Json<BadgeNft>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let name = badge_name(&badge).ok_or_else(|| ApiError::NotFound("No such badge.".into()))?;
    let cluster = payments::default_cluster();
    let authority = authority(&cluster).ok_or_else(|| {
        ApiError::Forbidden("Badge NFTs are not available on this server yet.".into())
    })?;
    let earned = crate::progress::read(&state.db, &user.id)
        .await?
        .badges
        .iter()
        .any(|known| known.key == badge && known.earned);
    if !earned {
        return Err(ApiError::Forbidden("Earn this badge first.".into()));
    }
    let wallet_address = wallet_of(&user)
        .ok_or_else(|| bad("Link a wallet first, and the NFT goes straight to it."))?;
    let wallet = payments::parse_pubkey(wallet_address, "wallet")?;
    crate::rate_limit::hit(
        &state.db,
        "badge-nft",
        &user.id,
        30,
        crate::rate_limit::HOUR,
    )
    .await?;

    let now = auth::unix_now();
    let cap = cap_from_env("BADGE_NFT_DAILY_TOTAL", DAILY_TOTAL);
    if minted_since(&state.db, &cluster, now - 86_400).await? >= i64::from(cap) {
        return Err(ApiError::too_many(
            "All of today's badge NFTs have been claimed. Try again tomorrow.",
        ));
    }

    let key = mint_keypair(&authority, &cluster, &user.id, &badge);
    let mint = key.pubkey();
    let answer = |mint: String| {
        Json(BadgeNft {
            badge: badge.clone(),
            mint,
        })
    };
    let entry = Claim {
        user_id: &user.id,
        badge: &badge,
        cluster: &cluster,
    };
    match reserve(&state.db, entry, wallet_address, &mint.to_string(), now).await? {
        Reservation::Granted => {}
        Reservation::Claimed(mint) => return Ok(answer(mint)),
        Reservation::InFlight => {
            return Err(ApiError::Conflict(
                "This NFT is already on its way. Check again in two minutes.".into(),
            ))
        }
    }

    let uri = metadata_uri(&badge);
    let sent = async {
        let lamports = rent(&cluster, full_space(name, &uri)).await?;
        let instructions =
            mint_instructions(&authority.pubkey(), &mint, &wallet, name, &uri, lamports);
        submit(&cluster, &authority, &[&key], &instructions).await
    }
    .await;
    let landed = match &sent {
        Ok(Submitted::Landed(_)) => true,
        // Refused is also what a second mint gets, when an earlier one landed
        // and its answer was lost.
        Ok(Submitted::Failed) => exists(&cluster, &mint).await?,
        // Kept reserved: it may still land, and the next try finds it.
        Ok(Submitted::Unseen(_)) => {
            return Err(ApiError::Conflict(
                "The network has not confirmed this NFT yet. Check again in two minutes.".into(),
            ))
        }
        Err(_) => false,
    };
    if landed {
        confirm(&state.db, entry).await?;
        return Ok(answer(mint.to_string()));
    }
    release(&state.db, entry).await?;
    Err(sent
        .err()
        .unwrap_or_else(|| ApiError::Internal("The badge NFT could not be minted.".into())))
}

fn unanswered(reason: String) -> ApiError {
    tracing::warn!(reason = %payments::redact_urls(&reason), "badge NFT read failed");
    ApiError::Internal("The cluster did not answer. Try again.".into())
}

async fn rent(cluster: &str, space: u64) -> ApiResult<u64> {
    let endpoint = payments::resolve_endpoint(None, cluster)?;
    payments::with_fallback(cluster, &endpoint, |url| async move {
        RpcClient::new_with_commitment(url, CommitmentConfig::confirmed())
            .get_minimum_balance_for_rent_exemption(space as usize)
            .await
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(unanswered)
}

async fn exists(cluster: &str, mint: &Pubkey) -> ApiResult<bool> {
    let endpoint = payments::resolve_endpoint(None, cluster)?;
    let mint = *mint;
    payments::with_fallback(cluster, &endpoint, |url| async move {
        RpcClient::new_with_commitment(url, CommitmentConfig::confirmed())
            .get_multiple_accounts(&[mint])
            .await
            .map(|accounts| accounts.into_iter().flatten().next().is_some())
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(unanswered)
}
