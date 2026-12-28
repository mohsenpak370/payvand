//! Program id, currency registry, RPC client and endpoint allowlist.

use solana_commitment_config::CommitmentConfig;
use solana_pubkey::Pubkey;
use solana_rpc_client::nonblocking::rpc_client::RpcClient;
use std::str::FromStr;

use super::error::{bad, ApiError, ApiResult};

/// The stablecoins an invoice may be priced in, with the mint each one uses on
/// a given cluster. Circle issues both; the addresses come from Circle's own
/// published list, never from an invoice or a request.
pub fn mint_for(currency: &str, cluster: &str) -> Option<Pubkey> {
    let (mainnet, devnet) = match currency {
        "usdc" => (
            "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
            "4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU",
        ),
        // Circle publishes one EURC address per cluster; on devnet it is the
        // same one listed for testnet.
        "eurc" => (
            "HzwqbKZw8HxMN6bF2yFZNrht3c2iXXzpKcFu7uBEDKtr",
            "HzwqbKZw8HxMN6bF2yFZNrht3c2iXXzpKcFu7uBEDKtr",
        ),
        _ => return None,
    };
    let address = if matches!(cluster, "mainnet" | "mainnet-beta") {
        mainnet
    } else {
        devnet
    };
    Pubkey::from_str(address).ok()
}

/// The currency a mint is priced in, so a chain read can name it.
pub fn currency_for_mint(mint: &Pubkey, cluster: &str) -> Option<&'static str> {
    if mint_for("usdc", cluster).as_ref() == Some(mint) {
        return Some("usdc");
    }
    if mint_for("eurc", cluster).as_ref() == Some(mint) {
        return Some("eurc");
    }
    None
}

/// `declare_id!` of the program, as a pubkey.
pub(crate) fn program_id() -> ApiResult<Pubkey> {
    Pubkey::from_str(PAYVAND_PROGRAM_ID)
        .map_err(|error| ApiError::Internal(format!("bad program id: {error}")))
}

/// The client every invoice read goes through.
///
/// `RpcClient::new` reads at `finalized`, which trails the `confirmed` a wallet
/// waits for by a dozen seconds on mainnet: a payment the buyer could already see
/// in their wallet came back `pending` from this API, and the checkout had to
/// read the chain itself to cover the gap. `confirmed` is the same level the send
/// settled at, so the record catches up within a slot or two.
pub(crate) fn payment_rpc(endpoint: String) -> RpcClient {
    RpcClient::new_with_commitment(endpoint, CommitmentConfig::confirmed())
}

/// `declare_id!` of the program in `apps/contracts/programs/payvand` —
/// the sole owner of payment and budget accounts.
pub const PAYVAND_PROGRAM_ID: &str = "4grKZpw6G2zmxv62iKzr8vCJU2g3oAArpcJEeTFimq3J";

/// Cluster used when a status request omits `?cluster=`: `SOLANA_CLUSTER`
/// from the shared `.env`, falling back to devnet.
pub(crate) fn default_cluster() -> String {
    std::env::var("SOLANA_CLUSTER").unwrap_or_else(|_| "devnet".to_string())
}

/// The reassuring half of a URL: scheme, host and port, with any path, query
/// or userinfo dropped. Comparing these is what makes the allowlist airtight —
/// `https://api.devnet.solana.com@evil.example` has a different origin than the
/// host it pretends to be.
fn origin_of(raw: &str) -> Option<String> {
    let parsed = url::Url::parse(raw.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    Some(parsed.origin().ascii_serialization())
}

/// The cluster's own RPC: the public endpoint the platform has always used.
fn cluster_default(cluster: &str) -> Option<&'static str> {
    match cluster {
        "devnet" => Some("https://api.devnet.solana.com"),
        "testnet" => Some("https://api.testnet.solana.com"),
        "mainnet" | "mainnet-beta" => Some("https://api.mainnet-beta.solana.com"),
        "localnet" => Some("http://127.0.0.1:8899"),
        _ => None,
    }
}

/// The suffix a cluster's variables use: `SOLANA_RPC_URL_MAINNET` and friends.
/// An unknown cluster has none, so only the legacy variable can name it.
fn cluster_suffix(cluster: &str) -> Option<&'static str> {
    match cluster {
        "devnet" => Some("DEVNET"),
        "testnet" => Some("TESTNET"),
        "mainnet" | "mainnet-beta" => Some("MAINNET"),
        "localnet" => Some("LOCALNET"),
        _ => None,
    }
}

/// A non-empty environment value, trimmed.
fn env_url(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Reads a variable, or `None`. Taken as a parameter by the resolvers so the
/// precedence can be tested without writing to the process environment, which
/// every test thread shares.
type Lookup<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The operator's endpoint for one cluster, if they set one.
///
/// Per-cluster first, so a mainnet key is never handed to devnet reads (or the
/// other way round) just because one variable was set; then the legacy
/// `SOLANA_RPC_URL`, which predates the per-cluster names and still applies to
/// every cluster that has no variable of its own.
fn configured_url_with(lookup: Lookup<'_>, cluster: &str) -> Option<String> {
    if let Some(suffix) = cluster_suffix(cluster) {
        if let Some(url) = lookup(&format!("SOLANA_RPC_URL_{suffix}")) {
            return Some(url);
        }
    }
    lookup("SOLANA_RPC_URL")
}

/// The endpoint every read and write for `cluster` uses, before any
/// provider-level fallback: the operator's per-cluster URL, else the legacy
/// one, else the cluster's public endpoint.
fn rpc_url_with(lookup: Lookup<'_>, cluster: &str) -> ApiResult<String> {
    if let Some(url) = configured_url_with(lookup, cluster) {
        return Ok(url);
    }
    cluster_default(cluster).map(str::to_string).ok_or_else(|| {
        bad(format!(
            "unknown cluster {cluster:?}; add its RPC to ALLOWED_RPC_ENDPOINTS to use it"
        ))
    })
}

/// The endpoint that answers `cluster`'s calls when the configured one reports a
/// provider-level failure.
///
/// `SOLANA_RPC_FALLBACK_URL_<CLUSTER>` when set — it has to be an origin this
/// API already trusts, checked here rather than at send time, so a typo cannot
/// turn the safety net into a request to an arbitrary host — and the cluster's
/// own public endpoint otherwise. A fallback is never chosen as the primary.
fn fallback_url_with(lookup: Lookup<'_>, allowed: &[String], cluster: &str) -> ApiResult<String> {
    if let Some(suffix) = cluster_suffix(cluster) {
        if let Some(url) = lookup(&format!("SOLANA_RPC_FALLBACK_URL_{suffix}")) {
            let origin = origin_of(&url)
                .ok_or_else(|| bad("SOLANA_RPC_FALLBACK_URL must be an http(s) rpc url"))?;
            if !allowed.contains(&origin) {
                return Err(bad(
                    "SOLANA_RPC_FALLBACK_URL points at an RPC server this API does not allow.",
                ));
            }
            return Ok(url);
        }
    }
    cluster_default(cluster).map(str::to_string).ok_or_else(|| {
        bad(format!(
            "unknown cluster {cluster:?} has no fallback endpoint"
        ))
    })
}

pub(crate) fn rpc_url_for(cluster: &str) -> ApiResult<String> {
    rpc_url_with(&env_url, cluster)
}

pub(crate) fn fallback_rpc_url(cluster: &str) -> ApiResult<String> {
    fallback_url_with(&env_url, &allowed_origins(), cluster)
}

/// Origins this API is willing to speak JSON-RPC to.
///
/// The cluster defaults, plus whatever the operator configured: every per-cluster
/// variable, the legacy `SOLANA_RPC_URL`, every fallback variable and
/// `ALLOWED_RPC_ENDPOINTS` (a comma-separated list, for a local validator on an
/// unusual port or a second provider). Nothing else.
fn allowed_origins() -> Vec<String> {
    let mut origins = vec![
        "https://api.devnet.solana.com".to_string(),
        "https://api.testnet.solana.com".to_string(),
        "https://api.mainnet-beta.solana.com".to_string(),
        "http://127.0.0.1:8899".to_string(),
    ];
    for name in [
        "SOLANA_RPC_URL_MAINNET",
        "SOLANA_RPC_URL_DEVNET",
        "SOLANA_RPC_URL_TESTNET",
        "SOLANA_RPC_URL_LOCALNET",
        "SOLANA_RPC_URL",
        "SOLANA_RPC_FALLBACK_URL_MAINNET",
        "SOLANA_RPC_FALLBACK_URL_DEVNET",
        "SOLANA_RPC_FALLBACK_URL_TESTNET",
        "SOLANA_RPC_FALLBACK_URL_LOCALNET",
    ] {
        if let Some(url) = env_url(name) {
            origins.extend(origin_of(&url));
        }
    }
    if let Ok(list) = std::env::var("ALLOWED_RPC_ENDPOINTS") {
        origins.extend(list.split(',').filter_map(origin_of));
    }
    origins
}

/// The reassuring half of an endpoint, for a log line or an error an operator
/// reads: `https://solana-mainnet.g.alchemy.com/v2/<key>` becomes
/// `https://solana-mainnet.g.alchemy.com`.
///
/// A provider URL carries its API key in the path, and the point of logging it
/// is to know *which* provider was slow or refused — the key adds nothing and
/// would put a spendable credential in the log stream.
pub(crate) fn redact_endpoint(raw: &str) -> String {
    origin_of(raw).unwrap_or_else(|| raw.trim().to_string())
}

/// Both are stored on every invoice, and an allowed origin says nothing about
/// the path after it, so their lengths are bounded here for every caller.
const MAX_ENDPOINT_LEN: usize = 512;
const MAX_CLUSTER_LEN: usize = 32;

/// Explicit endpoint wins, then the cluster's configured URL, then the cluster
/// default.
///
/// The explicit one arrives inside a payment code written by a stranger, so it
/// is checked against the allowlist first: without that, `?endpoint=` would be
/// a request-forgery tool pointed at anything the function can reach — cloud
/// metadata, an internal admin port, a service on the same private network.
pub(crate) fn resolve_endpoint(endpoint: Option<&str>, cluster: &str) -> ApiResult<String> {
    if cluster.len() > MAX_CLUSTER_LEN {
        return Err(bad("That cluster name is too long."));
    }
    if let Some(endpoint) = endpoint {
        if endpoint.len() > MAX_ENDPOINT_LEN {
            return Err(bad("That RPC endpoint is too long."));
        }
        let origin =
            origin_of(endpoint).ok_or_else(|| bad("endpoint must be an http(s) rpc url"))?;
        if !allowed_origins().contains(&origin) {
            return Err(bad(
                "This payment code points at an RPC server this API does not allow.",
            ));
        }
        return Ok(endpoint.trim().to_string());
    }
    rpc_url_for(cluster)
}

#[cfg(test)]
mod tests;
