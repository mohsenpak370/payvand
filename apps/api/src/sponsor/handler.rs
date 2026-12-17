//! `GET /api/sponsor`, `POST /api/sponsor/prepare` and `POST /api/sponsor/settle`.
//!
//! The relayer signs first. `prepare` builds the settle from the invoice's
//! fields, signs it as fee payer and hands it to the page; the buyer's wallet
//! then signs a transaction that is complete except for its own signature, which
//! is the case a wallet can simulate and preview as the price it is. `settle`
//! takes that transaction back, checks it is byte for byte the one the relayer
//! signed, and sends it. See `docs/payment-costs.md`.

use axum::extract::{Json, Query, State};
use axum::http::HeaderMap;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use solana_sdk::hash::Hash;
use solana_sdk::message::VersionedMessage;
use solana_sdk::pubkey::Pubkey;
use solana_sdk::signature::{Keypair, Signature};
use solana_sdk::signer::Signer;
use solana_sdk::transaction::VersionedTransaction;

use crate::auth;
use crate::payments::{bad, resolve_endpoint, ApiError, ApiResult};
use crate::AppState;

use super::blocks::{after_failure, caller_key, current_pause, paused, Pause};
use super::budget_message::{expected_budget_message, expected_close_message};
use super::diagnostics::{first_difference, logged, mint_label, shape};
use super::message::{expected_message, legacy_message, message_bytes};
use super::model::{
    BudgetFields, BudgetPrepareRequest, BudgetPrepareResponse, BudgetSettleRequest,
    BudgetSettleResponse, CloseFields, ClosePrepareRequest, ClosePrepareResponse,
    CloseSettleRequest, CloseSettleResponse, InfoQuery, InfoResponse, PrepareRequest,
    PrepareResponse, SettleRequest, SettleResponse,
};
use super::params::{BudgetParams, CloseParams, Params};
use super::relayer::{cap_from_env, sponsor_keypair, unavailable, SPONSORED_LAMPORTS};
use super::store::{
    allowance_count, allowance_was_signed, in_flight, losses, mark_submitted, prune_allowances,
    record_signed, record_signed_allowance, set_outcome, unresolved, was_signed, Outcome, Pending,
    SignedBy, CLOSES, LOSS_PER_FAILURE, OPENS,
};

/// The relayer's deployment-wide limits. None of them counts a payment that
/// worked: a settle that lands refunds the relayer in the same transaction, so
/// it costs nothing. Losses are answered per caller (`blocks.rs`); these bound
/// what is still in flight, and stop the relayer altogether only in an
/// emergency. See `docs/payment-costs.md`, "Limits".
struct Limits {
    /// Settles one wallet may have in flight (signed, not yet resolvable).
    in_flight_per_wallet: i64,
    /// Settles the whole deployment may have in flight.
    in_flight_total: i64,
    /// The emergency stop: lamports the relayer may lose in a rolling day
    /// across every caller before it pays for nobody. The per-caller pauses
    /// answer an ordinary abuser long before this; only many callers at once
    /// reach it, and it is logged as an error when it trips.
    daily_loss_lamports: i64,
}

fn limits() -> Limits {
    Limits {
        in_flight_per_wallet: i64::from(cap_from_env("SPONSOR_IN_FLIGHT_PER_WALLET", 3)),
        in_flight_total: i64::from(cap_from_env("SPONSOR_IN_FLIGHT_TOTAL", 500)),
        daily_loss_lamports: i64::from(cap_from_env("SPONSOR_DAILY_LOSS_LAMPORTS", 50_000_000)),
    }
}

/// Who is asking, as the limits see them: the account when signed in, and the
/// hashed address either way.
struct Caller {
    user_id: Option<String>,
    key: String,
}

impl Caller {
    async fn of(state: &AppState, headers: &HeaderMap) -> (Self, Option<auth::User>) {
        let user = auth::optional_user(&state.db, headers).await;
        (
            Caller {
                user_id: user.as_ref().map(|user| user.id.clone()),
                key: caller_key(&crate::rate_limit::caller(headers)),
            },
            user,
        )
    }

    fn signer(&self) -> SignedBy<'_> {
        SignedBy {
            user_id: self.user_id.as_deref(),
            caller: Some(&self.key),
        }
    }

    async fn pause(&self, state: &AppState) -> ApiResult<Option<Pause>> {
        current_pause(state, self.user_id.as_deref(), &self.key).await
    }
}

/// What the client needs before it builds anything: whether the relayer will pay
/// for this wallet, which address it pays from, and — when this caller is paused
/// — why and until when, so the page can say so. Readable without a session,
/// because the buyer may not have one; with no wallet named at all it answers
/// for the deployment.
pub async fn info(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<InfoQuery>,
) -> ApiResult<Json<InfoResponse>> {
    let (caller, user) = Caller::of(&state, &headers).await;
    let sponsor = sponsor_keypair();
    let wallet = query
        .wallet
        .as_deref()
        .map(str::trim)
        .filter(|wallet| !wallet.is_empty())
        .map(str::to_owned)
        .or_else(|| user.and_then(|user| user.wallet));
    let pause = caller.pause(&state).await?;
    let available = sponsor.is_some()
        && pause.is_none()
        && check_limits(&state, wallet.as_deref()).await.is_ok();
    let open_available = match wallet.as_deref() {
        Some(wallet) => open_allowed(&state, wallet).await.unwrap_or(false),
        None => false,
    };
    let close_available = match wallet.as_deref() {
        Some(wallet) => close_allowed(&state, wallet).await.unwrap_or(false),
        None => false,
    };
    Ok(Json(InfoResponse {
        available,
        open_available,
        close_available,
        address: sponsor.as_ref().map(|key| key.pubkey().to_string()),
        needs_lamports: SPONSORED_LAMPORTS,
        paused: pause.map(|pause| pause.who),
        paused_until: pause.map(|pause| pause.until),
    }))
}

/// Asks the cluster what became of settles that can no longer land, records
/// it, and pauses whoever the failures belong to once they reach their limit.
/// Best effort and bounded: one status batch per cluster, at most 256 settles a
/// call; whatever is left is counted as lost (by the emergency stop) until a
/// later call resolves it, and pauses nobody until then.
async fn resolve_outcomes(state: &AppState) {
    let pending = match unresolved(state, 256).await {
        Ok(pending) => pending,
        Err(error) => {
            tracing::warn!(
                ?error,
                "sponsored settles could not be listed for resolution"
            );
            return;
        }
    };
    let mut by_cluster: std::collections::HashMap<String, Vec<(Signature, Pending)>> =
        std::collections::HashMap::new();
    for settle in pending {
        if let Ok(signature) = settle.signature.parse::<Signature>() {
            by_cluster
                .entry(settle.cluster.clone())
                .or_default()
                .push((signature, settle));
        }
    }
    for (cluster, settles) in by_cluster {
        let Ok(endpoint) = resolve_endpoint(None, &cluster) else {
            continue;
        };
        let signatures: Vec<Signature> = settles.iter().map(|(signature, _)| *signature).collect();
        let rpc = solana_rpc_client::nonblocking::rpc_client::RpcClient::new(endpoint);
        let statuses = match rpc.get_signature_statuses_with_history(&signatures).await {
            Ok(statuses) => statuses.value,
            Err(error) => {
                tracing::info!(%error, %cluster, "sponsored settle outcomes were not readable");
                continue;
            }
        };
        for ((signature, settle), status) in settles.iter().zip(statuses) {
            // Past its blockhash's life, a settle the cluster has no record of
            // can never land: the buyer never sent it.
            let outcome = match status {
                None => Outcome::Expired,
                Some(status) if status.err.is_some() => Outcome::Failed,
                Some(_) => Outcome::Landed,
            };
            if set_outcome(state, &signature.to_string(), outcome)
                .await
                .is_err()
            {
                continue;
            }
            if outcome == Outcome::Failed {
                tracing::warn!(%signature, %cluster, "a relayer-signed settle failed on chain");
                if let Err(error) =
                    after_failure(state, settle.user_id.as_deref(), settle.caller.as_deref()).await
                {
                    tracing::warn!(?error, "a failure could not be charged to its caller");
                }
            }
        }
    }
}

/// The limits, checked before the relayer signs anything: once it has, the
/// transaction can reach the cluster without us. `None` checks only the
/// deployment-wide ones.
async fn check_limits(state: &AppState, wallet: Option<&str>) -> ApiResult<()> {
    let limits = limits();
    let lost = losses(state, None).await? * LOSS_PER_FAILURE;
    if lost >= limits.daily_loss_lamports {
        tracing::error!(
            lost,
            limit = limits.daily_loss_lamports,
            "the relayer's daily loss limit is reached: it pays for nobody until it rolls over"
        );
        // The log line is only read by whoever is already watching; this is the
        // condition that stops every sponsored payment until the day rolls over.
        crate::telemetry::report_emergency(
            "the relayer's daily loss limit is reached: it pays for nobody until it rolls over",
        );
        return Err(unavailable());
    }
    if in_flight(state, None).await? >= limits.in_flight_total {
        return Err(ApiError::too_many(
            "Payvand is paying for many payments right now. Try again in a minute.",
        ));
    }
    let Some(wallet) = wallet else {
        return Ok(());
    };
    if in_flight(state, Some(wallet)).await? >= limits.in_flight_per_wallet {
        return Err(ApiError::too_many(
            "This wallet has other payments waiting to be signed. Finish or close them, or try again in a few minutes.",
        ));
    }
    Ok(())
}

/// The settle run as a dry run before the relayer signs it. Without signatures
/// (the cluster is told not to check them), at the blockhash it will carry:
/// a settle that would fail now — the buyer lacks the price, the invoice is
/// already paid, the treasury cannot refund — is refused here, before there is
/// anything for anyone to send and fail.
/// Answers `Ok(None)` when the simulation passed, `Ok(Some(reason))` when the
/// program would refuse it, and `Err(reason)` when the cluster did not answer at
/// all — a transport failure, which is the only kind the fallback may retry.
async fn dry_run(endpoint: &str, message: &VersionedMessage) -> Result<Option<String>, String> {
    use solana_rpc_client_api::config::RpcSimulateTransactionConfig;
    let signers = usize::from(message.header().num_required_signatures);
    let transaction = VersionedTransaction {
        signatures: vec![Signature::default(); signers],
        message: message.clone(),
    };
    let rpc = solana_rpc_client::nonblocking::rpc_client::RpcClient::new(endpoint.to_owned());
    let result = rpc
        .simulate_transaction_with_config(
            &transaction,
            RpcSimulateTransactionConfig {
                sig_verify: false,
                replace_recent_blockhash: false,
                commitment: Some(solana_commitment_config::CommitmentConfig::confirmed()),
                ..RpcSimulateTransactionConfig::default()
            },
        )
        .await
        .map_err(|error| error.to_string())?;
    let Some(error) = result.value.err else {
        return Ok(None);
    };
    // The program's own words, when it said any: `InvoiceTooSmall`,
    // `AlreadySettled`, an SPL "insufficient funds".
    let reason = result
        .value
        .logs
        .unwrap_or_default()
        .into_iter()
        .rev()
        .find(|line| line.contains("Error") || line.contains("insufficient"))
        .unwrap_or_else(|| format!("{error:?}"));
    Ok(Some(reason))
}

/// The dry run with the cluster's fallback behind it. A provider that refuses
/// the simulation is retried on the public endpoint; a refusal the program
/// itself made is the buyer's sentence and is never retried anywhere.
async fn dry_run_with_fallback(
    cluster: &str,
    endpoint: &str,
    message: &VersionedMessage,
) -> ApiResult<()> {
    let message = message.clone();
    let outcome = crate::payments::with_fallback(cluster, endpoint, |url| {
        let message = message.clone();
        async move { dry_run(&url, &message).await }
    })
    .await;
    match outcome {
        Err(reason) => {
            tracing::info!(
                reason = %crate::payments::redact_urls(&reason),
                "a sponsored settle's dry run did not answer"
            );
            Err(ApiError::Internal(
                "The network did not answer. Try again.".into(),
            ))
        }
        Ok(Some(reason)) => {
            tracing::info!(%reason, "a sponsored settle failed its dry run");
            Err(bad(format!(
                "This payment would be refused by the network, so it was not sent: {reason}"
            )))
        }
        Ok(None) => Ok(()),
    }
}

/// Signs `message` as the relayer and records the signature before it leaves
/// this process. The buyer's slot is left empty for the wallet.
async fn sign_and_record(
    state: &AppState,
    signer: SignedBy<'_>,
    sponsor: &Keypair,
    params: &Params,
    cluster: &str,
    message: VersionedMessage,
) -> ApiResult<(VersionedTransaction, Signature)> {
    let signature = sponsor.sign_message(&message_bytes(&message)?);
    record_signed(
        state,
        &signer,
        &params.buyer.to_string(),
        cluster,
        params.amount,
        &signature.to_string(),
    )
    .await?;
    Ok((
        VersionedTransaction {
            signatures: vec![signature, Signature::default()],
            message,
        },
        signature,
    ))
}

/// The blockhash the settle will carry, read through the cluster's fallback:
/// a provider that refuses reads is exactly the case the fallback exists for,
/// and a settle that cannot be built is a checkout that cannot pay.
async fn latest_blockhash(cluster: &str, endpoint: &str) -> ApiResult<Hash> {
    crate::payments::with_fallback(cluster, endpoint, |url| async move {
        solana_rpc_client::nonblocking::rpc_client::RpcClient::new(url)
            .get_latest_blockhash()
            .await
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|reason| {
        // The provider's own words, with the endpoint's path redacted: it names
        // the key.
        tracing::info!(
            reason = %crate::payments::redact_urls(&reason),
            "latest blockhash unavailable for a sponsored settle"
        );
        ApiError::Internal("The network did not return a blockhash. Try again.".into())
    })
}

fn read_params(fields: &super::model::SettleFields) -> ApiResult<Params> {
    // A request naming nonsense is a bad request rather than somebody's spend.
    // The refusal is logged — the caller gets a sentence, and the fields an
    // operator needs to tell a client bug from a probing caller stay here.
    Params::read(fields).map_err(|error| {
        tracing::warn!(
            %error,
            cluster = %logged(&fields.cluster),
            buyer = %logged(&fields.buyer),
            seller = %logged(&fields.seller),
            reference = %logged(&fields.reference),
            mint = %logged(&fields.mint),
            amount = fields.amount,
            memo_len = fields.memo.len(),
            "a sponsored settle named an invoice that cannot exist"
        );
        error
    })
}

/// `POST /api/sponsor/prepare` — the settle for an invoice, built here and
/// signed by the relayer as fee payer.
///
/// No session and no buyer signature: the buyer may have scanned a printed code
/// and own no account, and the transaction this returns cannot do anything until
/// the buyer's wallet signs it. What the relayer risks by signing first is the
/// fee of a transaction that then fails on chain, which nothing refunds. The dry
/// run refuses a settle that would fail now, and the limits bound the rest —
/// none of them counts a payment that worked.
pub async fn prepare(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<PrepareRequest>,
) -> ApiResult<Json<PrepareResponse>> {
    let (caller, _) = Caller::of(&state, &headers).await;
    let sponsor = sponsor_keypair().ok_or_else(unavailable)?;
    let params = read_params(&request)?;
    resolve_outcomes(&state).await;
    // A caller whose payments keep failing after they were signed is paused,
    // and told why; nothing is signed for them until the pause ends.
    if let Some(pause) = caller.pause(&state).await? {
        return Err(paused(&pause));
    }
    check_limits(&state, Some(&params.buyer.to_string())).await?;

    let endpoint = resolve_endpoint(request.endpoint.as_deref(), &request.cluster)?;
    let blockhash = latest_blockhash(&request.cluster, &endpoint).await?;
    let message = expected_message(&params, &sponsor.pubkey(), blockhash)?;
    dry_run_with_fallback(&request.cluster, &endpoint, &message).await?;
    let (transaction, signature) = sign_and_record(
        &state,
        caller.signer(),
        &sponsor,
        &params,
        &request.cluster,
        message,
    )
    .await?;
    let wire = bincode::serialize(&transaction)
        .map_err(|_| ApiError::Internal("the settle could not be serialized".into()))?;
    Ok(Json(PrepareResponse {
        transaction: STANDARD.encode(wire),
        signature: signature.to_string(),
    }))
}

/// `POST /api/sponsor/settle` — sends a prepared settle once the buyer signed.
///
/// Only a transaction whose message is byte for byte the one `prepare` built for
/// the same fields, carrying the relayer's signature from `prepare` and a valid
/// buyer signature, is sent. Anything else — a wallet that changed the message,
/// a different invoice, a transaction the relayer never signed — is refused
/// here rather than by the cluster.
pub async fn settle(
    State(state): State<AppState>,
    Json(request): Json<SettleRequest>,
) -> ApiResult<Json<SettleResponse>> {
    let sponsor = sponsor_keypair().ok_or_else(unavailable)?;
    let fields = &request.fields;
    let params = read_params(fields)?;
    let wallet = params.buyer.to_string();

    let wire = STANDARD
        .decode(request.transaction.trim())
        .map_err(|error| {
            tracing::warn!(
                %error,
                cluster = %logged(&fields.cluster),
                buyer = %params.buyer,
                bytes = request.transaction.len(),
                "a sponsored settle's transaction was not base64"
            );
            bad("That transaction is not valid base64.")
        })?;
    let transaction: VersionedTransaction = bincode::deserialize(&wire).map_err(|error| {
        tracing::warn!(
            %error,
            cluster = %logged(&fields.cluster),
            buyer = %params.buyer,
            bytes = wire.len(),
            "a sponsored settle's transaction could not be decoded"
        );
        bad("That transaction could not be read.")
    })?;
    let relayer_signature = check_prepared(&params, &sponsor, &transaction, &fields.cluster)?;
    // `prepare` recorded every signature it handed out; one it did not is a
    // settle this relayer never agreed to.
    if !was_signed(&state, &relayer_signature.to_string()).await? {
        return Err(bad("This settle was not prepared by this relayer."));
    }

    // A person pays once or twice a minute at most. Keyed by the wallet only
    // now that the wallet's own signature proves the caller holds it.
    crate::rate_limit::hit(
        &state.db,
        "sponsor-wallet",
        &wallet,
        6,
        crate::rate_limit::MINUTE,
    )
    .await?;

    let endpoint = resolve_endpoint(fields.endpoint.as_deref(), &fields.cluster)?;
    // The relayer's signature is in the bytes, so a refused send can be repeated
    // on the fallback as the very same transaction: it cannot become a second
    // payment, and "already processed" means this one landed.
    let known = transaction
        .signatures
        .first()
        .copied()
        .unwrap_or(relayer_signature);
    let send = |url: String| {
        let transaction = transaction.clone();
        async move {
            solana_rpc_client::nonblocking::rpc_client::RpcClient::new_with_commitment(
                url,
                solana_commitment_config::CommitmentConfig::confirmed(),
            )
            .send_transaction(&transaction)
            .await
            .map_err(|error| error.to_string())
        }
    };
    let sent =
        match crate::payments::send_with_fallback(&fields.cluster, &endpoint, known, send).await {
            Ok(signature) => signature,
            Err(reason) => {
                // The reason is logged with every URL reduced to its origin,
                // because a provider's URL carries its key and a transport error
                // quotes it. The buyer gets a fixed sentence: an internal error is
                // not theirs to read, and it can quote an address, a program log
                // or a key.
                tracing::warn!(
                    reason = %crate::payments::redact_urls(&reason),
                    cluster = %logged(&fields.cluster),
                    endpoint = %crate::payments::redact_endpoint(&endpoint),
                    buyer = %params.buyer,
                    seller = %params.seller,
                    amount = params.amount,
                    mint = %mint_label(&params),
                    sponsor_signature = %relayer_signature,
                    "the cluster refused a sponsored settle"
                );
                return Err(ApiError::BadRequest(
                    "The sponsored payment was not accepted. Try again in a moment.".into(),
                ));
            }
        };
    mark_submitted(&state, &sent.to_string()).await?;

    Ok(Json(SettleResponse {
        signature: sent.to_string(),
    }))
}

/// The allowance the relayer pays for, per wallet per rolling day, and for the
/// whole deployment.
///
/// An open's fee is never refunded, so unlike a settle it is a real spend; these
/// are deliberately small numbers, and the margin of one ordinary payment covers
/// many of them. They exist so a loop of open/close (or a script on throwaway
/// wallets) cannot drain the relayer through what looks like onboarding.
struct AllowanceLimits {
    per_wallet: i64,
    total: i64,
}

/// The per-wallet open cap has room for every currency's allowance three times
/// over (SOL, USDC and EURC are three opens on their own): a prepare counts
/// whether or not it is sent, so a cap of three sent the third currency to the
/// wallet-paid path after a single retry.
fn open_limits() -> AllowanceLimits {
    AllowanceLimits {
        per_wallet: i64::from(cap_from_env("SPONSOR_OPEN_DAILY_PER_WALLET", 9)),
        total: i64::from(cap_from_env("SPONSOR_OPEN_DAILY_TOTAL", 200)),
    }
}

/// A close has its own small caps: it returns the buyer's own deposit, so it is
/// offered as a courtesy rather than a payment cost, and a loop of open/close or
/// a script on throwaway wallets must not turn that into a drain.
fn close_limits() -> AllowanceLimits {
    AllowanceLimits {
        per_wallet: i64::from(cap_from_env("SPONSOR_CLOSE_DAILY_PER_WALLET", 3)),
        total: i64::from(cap_from_env("SPONSOR_CLOSE_DAILY_TOTAL", 200)),
    }
}

fn read_budget_params(fields: &BudgetFields) -> ApiResult<BudgetParams> {
    BudgetParams::read(fields).map_err(|error| {
        tracing::warn!(
            %error,
            cluster = %logged(&fields.cluster),
            buyer = %logged(&fields.buyer),
            session_key = %logged(&fields.session_key),
            mint = %logged(&fields.mint),
            monthly_limit = fields.monthly_limit,
            restart = fields.restart,
            memo_len = fields.memo.len(),
            "a sponsored allowance named something the program would refuse"
        );
        error
    })
}

/// Whether the relayer can still pay an open for this wallet today, asked
/// without the warnings `check_open_limits` logs. A page that quotes a covered
/// fee reads this: `available` covers settles, and a settle cap is not an open
/// cap, so a quote built on it alone would promise the platform's fee and then
/// charge the wallet the moment `prepare` answers 429.
async fn allowance_allowed(
    state: &AppState,
    table: &'static str,
    limits: &AllowanceLimits,
    wallet: &str,
) -> ApiResult<bool> {
    Ok(allowance_count(state, table, None).await? < limits.total
        && allowance_count(state, table, Some(wallet)).await? < limits.per_wallet)
}

async fn open_allowed(state: &AppState, wallet: &str) -> ApiResult<bool> {
    allowance_allowed(state, OPENS, &open_limits(), wallet).await
}

/// Whether the relayer can still pay a close for this wallet today, asked
/// without the warnings `check_close_limits` logs.
async fn close_allowed(state: &AppState, wallet: &str) -> ApiResult<bool> {
    allowance_allowed(state, CLOSES, &close_limits(), wallet).await
}

/// The daily cap check both allowance kinds share, with the sentence each says
/// when it is reached.
async fn check_allowance_limits(
    state: &AppState,
    table: &'static str,
    limits: &AllowanceLimits,
    wallet: &str,
    what: (&str, &str),
) -> ApiResult<()> {
    prune_allowances(state, table).await;
    let (total_message, wallet_message) = what;
    if allowance_count(state, table, None).await? >= limits.total {
        tracing::warn!(
            wallet,
            limit = limits.total,
            %table,
            "the deployment-wide sponsored-allowance cap is reached"
        );
        return Err(ApiError::too_many(total_message.to_owned()));
    }
    if allowance_count(state, table, Some(wallet)).await? >= limits.per_wallet {
        return Err(ApiError::too_many(wallet_message.to_owned()));
    }
    Ok(())
}

async fn check_open_limits(state: &AppState, wallet: &str) -> ApiResult<()> {
    check_allowance_limits(
        state,
        OPENS,
        &open_limits(),
        wallet,
        (
            "Payvand is setting up many allowances right now. Pay the network fee from your own wallet and try again.",
            "This wallet has set up its allowance several times today. Pay the network fee from your own wallet and try again.",
        ),
    )
    .await
}

async fn check_close_limits(state: &AppState, wallet: &str) -> ApiResult<()> {
    check_allowance_limits(
        state,
        CLOSES,
        &close_limits(),
        wallet,
        (
            "Payvand is closing many allowances right now. Pay the network fee from your own wallet and try again.",
            "This wallet has closed its allowance several times today. Pay the network fee from your own wallet and try again.",
        ),
    )
    .await
}

/// The two allowance transactions the relayer pays for. They share every check
/// and every refusal, and differ only in what the words call them.
#[derive(Clone, Copy)]
enum AllowanceKind {
    Open,
    Close,
}

impl AllowanceKind {
    /// The noun a sentence uses: "a sponsored allowance", "a sponsored close".
    fn noun(self) -> &'static str {
        match self {
            AllowanceKind::Open => "allowance",
            AllowanceKind::Close => "close",
        }
    }

    /// What the transaction is: "the allowance transaction", "the close".
    fn subject(self) -> &'static str {
        match self {
            AllowanceKind::Open => "allowance transaction",
            AllowanceKind::Close => "close",
        }
    }
}

/// Decodes a prepared allowance the buyer sent back, and refuses bytes that are
/// not one with the words both kinds share.
fn decode_allowance(
    kind: AllowanceKind,
    transaction: &str,
    cluster: &str,
    buyer: &Pubkey,
) -> ApiResult<VersionedTransaction> {
    let wire = STANDARD.decode(transaction.trim()).map_err(|error| {
        tracing::warn!(
            %error,
            cluster = %logged(cluster),
            buyer = %buyer,
            bytes = transaction.len(),
            "{}",
            format!("a sponsored {}'s transaction was not base64", kind.noun())
        );
        bad("That transaction is not valid base64.")
    })?;
    bincode::deserialize(&wire).map_err(|error| {
        tracing::warn!(
            %error,
            cluster = %logged(cluster),
            buyer = %buyer,
            bytes = wire.len(),
            "{}",
            format!("a sponsored {}'s transaction could not be decoded", kind.noun())
        );
        bad("That transaction could not be read.")
    })
}

/// Whether `transaction` is the allowance the relayer prepared, fully signed:
/// its message is byte for byte `expected` at its own blockhash, the first
/// signature is the relayer's over exactly those bytes, and the wallet's
/// verifies. Returns the relayer's signature, which is the transaction's id and
/// the key `prepare` recorded it under.
fn check_allowance_prepared(
    kind: AllowanceKind,
    expected: VersionedMessage,
    sponsor: &Keypair,
    transaction: &VersionedTransaction,
    cluster: &str,
    buyer: &Pubkey,
    memo_len: usize,
) -> ApiResult<Signature> {
    if transaction.signatures.len() != 2 {
        return Err(bad(format!(
            "A sponsored {} carries the relayer's and the wallet's signatures.",
            kind.noun()
        )));
    }
    let ours = message_bytes(&expected)?;
    let theirs = message_bytes(&transaction.message)?;
    if ours != theirs {
        tracing::warn!(
            cluster = %logged(cluster),
            buyer = %buyer,
            memo_len,
            first_difference = ?first_difference(&ours, &theirs),
            "{}",
            format!(
                "a sponsored {} was not the transaction the relayer prepared",
                kind.noun()
            )
        );
        return Err(bad(format!(
            "This is not the {} Payvand prepared. If your wallet changed it (for example by adding a priority fee), turn that off and try again.",
            kind.subject()
        )));
    }
    let relayer_signature = sponsor.sign_message(&ours);
    if transaction.signatures[0] != relayer_signature {
        return Err(bad(format!(
            "This {} was not prepared by this relayer.",
            kind.subject()
        )));
    }
    let verified = transaction.verify_with_results();
    if verified.len() != 2 || !verified.iter().all(|ok| *ok) {
        return Err(bad(
            "The wallet's signature does not match this transaction.",
        ));
    }
    Ok(relayer_signature)
}

/// Sends a prepared allowance with the cluster's fallback behind it. The bytes
/// are the relayer's own, so a retry is the same transaction and cannot become a
/// second open or close.
async fn send_allowance(
    kind: AllowanceKind,
    cluster: &str,
    endpoint: &str,
    buyer: &Pubkey,
    transaction: &VersionedTransaction,
    relayer_signature: Signature,
) -> ApiResult<Signature> {
    let known = transaction
        .signatures
        .first()
        .copied()
        .unwrap_or(relayer_signature);
    let send = |url: String| {
        let transaction = transaction.clone();
        async move {
            solana_rpc_client::nonblocking::rpc_client::RpcClient::new_with_commitment(
                url,
                solana_commitment_config::CommitmentConfig::confirmed(),
            )
            .send_transaction(&transaction)
            .await
            .map_err(|error| error.to_string())
        }
    };
    match crate::payments::send_with_fallback(cluster, endpoint, known, send).await {
        Ok(signature) => Ok(signature),
        Err(reason) => {
            tracing::warn!(
                reason = %crate::payments::redact_urls(&reason),
                cluster = %logged(cluster),
                endpoint = %crate::payments::redact_endpoint(endpoint),
                buyer = %buyer,
                sponsor_signature = %relayer_signature,
                "{}",
                format!("the cluster refused a sponsored {}", kind.noun())
            );
            Err(ApiError::BadRequest(format!(
                "The sponsored {} was not accepted. Try again in a moment.",
                kind.noun()
            )))
        }
    }
}

/// Signs the allowance message as fee payer and records it, so `settle` only ever
/// sends a transaction this relayer agreed to.
async fn sign_and_record_open(
    state: &AppState,
    signer: SignedBy<'_>,
    sponsor: &Keypair,
    params: &BudgetParams,
    cluster: &str,
    message: VersionedMessage,
) -> ApiResult<(VersionedTransaction, Signature)> {
    let signature = sponsor.sign_message(&message_bytes(&message)?);
    record_signed_allowance(
        state,
        OPENS,
        &signer,
        &params.buyer.to_string(),
        cluster,
        &signature.to_string(),
    )
    .await?;
    Ok((
        VersionedTransaction {
            signatures: vec![signature, Signature::default()],
            message,
        },
        signature,
    ))
}

/// `POST /api/sponsor/budget/prepare` — this allowance's transaction, built here
/// and signed by the relayer as fee payer.
///
/// Payvand pays the network fee of setting an allowance up; the deposit, the
/// account rent and the session key's float stay the buyer's, and the close
/// stays theirs to pay. The transaction can do nothing until the buyer's wallet
/// signs it, and the dry run refuses one that would fail now, so the relayer's
/// spend is bounded by the daily open caps rather than by trust.
pub async fn prepare_budget(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<BudgetPrepareRequest>,
) -> ApiResult<Json<BudgetPrepareResponse>> {
    let (caller, _) = Caller::of(&state, &headers).await;
    let sponsor = sponsor_keypair().ok_or_else(unavailable)?;
    let params = read_budget_params(&request)?;
    // A caller whose payments keep failing is not offered a free allowance
    // either; the pause is about them, not about one instruction.
    if let Some(pause) = caller.pause(&state).await? {
        return Err(paused(&pause));
    }
    check_open_limits(&state, &params.buyer.to_string()).await?;

    let endpoint = resolve_endpoint(request.endpoint.as_deref(), &request.cluster)?;
    let blockhash = latest_blockhash(&request.cluster, &endpoint).await?;
    let message = expected_budget_message(&params, &sponsor.pubkey(), blockhash)?;
    // The buyer's own deposit is what a dry run checks: an allowance they cannot
    // fund is refused here, before the relayer signs anything.
    dry_run_with_fallback(&request.cluster, &endpoint, &message).await?;
    let (transaction, signature) = sign_and_record_open(
        &state,
        caller.signer(),
        &sponsor,
        &params,
        &request.cluster,
        message,
    )
    .await?;
    let wire = bincode::serialize(&transaction)
        .map_err(|_| ApiError::Internal("the allowance could not be serialized".into()))?;
    Ok(Json(BudgetPrepareResponse {
        transaction: STANDARD.encode(wire),
        signature: signature.to_string(),
    }))
}

/// `POST /api/sponsor/budget/settle` — sends a prepared allowance once the buyer
/// signed. Only a transaction whose message is byte for byte the one `prepare`
/// built for the same fields, carrying the relayer's signature from `prepare`
/// and a valid buyer signature, is sent.
pub async fn settle_budget(
    State(state): State<AppState>,
    Json(request): Json<BudgetSettleRequest>,
) -> ApiResult<Json<BudgetSettleResponse>> {
    let sponsor = sponsor_keypair().ok_or_else(unavailable)?;
    let fields = &request.fields;
    let params = read_budget_params(fields)?;
    let wallet = params.buyer.to_string();

    let kind = AllowanceKind::Open;
    let transaction = decode_allowance(kind, &request.transaction, &fields.cluster, &params.buyer)?;
    let relayer_signature =
        check_budget_prepared(&params, &sponsor, &transaction, &fields.cluster)?;
    if !allowance_was_signed(&state, OPENS, &relayer_signature.to_string()).await? {
        return Err(bad(format!(
            "This {} was not prepared by this relayer.",
            kind.subject()
        )));
    }

    crate::rate_limit::hit(
        &state.db,
        "sponsor-budget-wallet",
        &wallet,
        6,
        crate::rate_limit::MINUTE,
    )
    .await?;

    let endpoint = resolve_endpoint(fields.endpoint.as_deref(), &fields.cluster)?;
    let sent = send_allowance(
        kind,
        &fields.cluster,
        &endpoint,
        &params.buyer,
        &transaction,
        relayer_signature,
    )
    .await?;

    Ok(Json(BudgetSettleResponse {
        signature: sent.to_string(),
    }))
}

/// Whether `transaction` is the allowance the relayer prepared for `params`,
/// fully signed. The shared check does the work; this names the message.
pub(super) fn check_budget_prepared(
    params: &BudgetParams,
    sponsor: &Keypair,
    transaction: &VersionedTransaction,
    cluster: &str,
) -> ApiResult<Signature> {
    let expected = expected_budget_message(
        params,
        &sponsor.pubkey(),
        *transaction.message.recent_blockhash(),
    )?;
    check_allowance_prepared(
        AllowanceKind::Open,
        expected,
        sponsor,
        transaction,
        cluster,
        &params.buyer,
        params.memo.len(),
    )
}

fn read_close_params(fields: &CloseFields) -> ApiResult<CloseParams> {
    CloseParams::read(fields).map_err(|error| {
        tracing::warn!(
            %error,
            cluster = %logged(&fields.cluster),
            buyer = %logged(&fields.buyer),
            mint = %logged(&fields.mint),
            mints = fields.mints.len(),
            memo_len = fields.memo.len(),
            "a sponsored close named something the program would refuse"
        );
        error
    })
}

/// Signs the close as fee payer and records it, so its `settle` only ever sends
/// a transaction this relayer agreed to.
async fn sign_and_record_close(
    state: &AppState,
    signer: SignedBy<'_>,
    sponsor: &Keypair,
    params: &CloseParams,
    cluster: &str,
    message: VersionedMessage,
) -> ApiResult<(VersionedTransaction, Signature)> {
    let signature = sponsor.sign_message(&message_bytes(&message)?);
    record_signed_allowance(
        state,
        CLOSES,
        &signer,
        &params.buyer.to_string(),
        cluster,
        &signature.to_string(),
    )
    .await?;
    Ok((
        VersionedTransaction {
            signatures: vec![signature, Signature::default()],
            message,
        },
        signature,
    ))
}

/// `POST /api/sponsor/budget/close/prepare` — this close built here and signed
/// by the relayer as fee payer.
///
/// Closing hands the buyer their own pot and rent back, so the network fee is the
/// only cost, and Payvand pays it. The transaction can do nothing until the
/// buyer's wallet signs it, and the dry run refuses a close that would fail now
/// (no allowance, wrong mint), so the relayer's spend is bounded by the daily
/// close caps rather than by trust.
pub async fn prepare_budget_close(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<ClosePrepareRequest>,
) -> ApiResult<Json<ClosePrepareResponse>> {
    let (caller, _) = Caller::of(&state, &headers).await;
    let sponsor = sponsor_keypair().ok_or_else(unavailable)?;
    let params = read_close_params(&request)?;
    // A caller whose payments keep failing is not offered a free close either.
    if let Some(pause) = caller.pause(&state).await? {
        return Err(paused(&pause));
    }
    check_close_limits(&state, &params.buyer.to_string()).await?;

    let endpoint = resolve_endpoint(request.endpoint.as_deref(), &request.cluster)?;
    let blockhash = latest_blockhash(&request.cluster, &endpoint).await?;
    let message = expected_close_message(&params, &sponsor.pubkey(), blockhash)?;
    dry_run_with_fallback(&request.cluster, &endpoint, &message).await?;
    let (transaction, signature) = sign_and_record_close(
        &state,
        caller.signer(),
        &sponsor,
        &params,
        &request.cluster,
        message,
    )
    .await?;
    let wire = bincode::serialize(&transaction)
        .map_err(|_| ApiError::Internal("the close could not be serialized".into()))?;
    Ok(Json(ClosePrepareResponse {
        transaction: STANDARD.encode(wire),
        signature: signature.to_string(),
    }))
}

/// `POST /api/sponsor/budget/close/settle` — sends a prepared close once the
/// buyer signed. Only a transaction whose message is byte for byte the one
/// `prepare` built for the same fields, carrying the relayer's signature from
/// `prepare` and a valid buyer signature, is sent.
pub async fn settle_budget_close(
    State(state): State<AppState>,
    Json(request): Json<CloseSettleRequest>,
) -> ApiResult<Json<CloseSettleResponse>> {
    let sponsor = sponsor_keypair().ok_or_else(unavailable)?;
    let fields = &request.fields;
    let params = read_close_params(fields)?;
    let wallet = params.buyer.to_string();

    let kind = AllowanceKind::Close;
    let transaction = decode_allowance(kind, &request.transaction, &fields.cluster, &params.buyer)?;
    let relayer_signature = check_close_prepared(&params, &sponsor, &transaction, &fields.cluster)?;
    if !allowance_was_signed(&state, CLOSES, &relayer_signature.to_string()).await? {
        return Err(bad(format!(
            "This {} was not prepared by this relayer.",
            kind.subject()
        )));
    }

    crate::rate_limit::hit(
        &state.db,
        "sponsor-close-wallet",
        &wallet,
        6,
        crate::rate_limit::MINUTE,
    )
    .await?;

    let endpoint = resolve_endpoint(fields.endpoint.as_deref(), &fields.cluster)?;
    let sent = send_allowance(
        kind,
        &fields.cluster,
        &endpoint,
        &params.buyer,
        &transaction,
        relayer_signature,
    )
    .await?;

    // The budget is gone on chain now: forget its session key so an unlink or
    // a history load no longer treats this wallet as still having an allowance.
    let _ = crate::payments::detect_allowance(&state.db, &endpoint, &fields.cluster, &params.buyer)
        .await;

    Ok(Json(CloseSettleResponse {
        signature: sent.to_string(),
    }))
}

/// Whether `transaction` is the close the relayer prepared for `params`, fully
/// signed. The shared check does the work; this names the message.
pub(super) fn check_close_prepared(
    params: &CloseParams,
    sponsor: &Keypair,
    transaction: &VersionedTransaction,
    cluster: &str,
) -> ApiResult<Signature> {
    let expected = expected_close_message(
        params,
        &sponsor.pubkey(),
        *transaction.message.recent_blockhash(),
    )?;
    check_allowance_prepared(
        AllowanceKind::Close,
        expected,
        sponsor,
        transaction,
        cluster,
        &params.buyer,
        params.memo.len(),
    )
}

/// Whether `transaction` is a settle the relayer prepared for `params`, fully
/// signed: its message is byte for byte `expected_message` at its own
/// blockhash, the first signature is the relayer's over exactly those bytes, and
/// the buyer's verifies. Returns the relayer's signature, which is the
/// transaction's id and the key `prepare` recorded it under.
pub(super) fn check_prepared(
    params: &Params,
    sponsor: &Keypair,
    transaction: &VersionedTransaction,
    cluster: &str,
) -> ApiResult<Signature> {
    if transaction.signatures.len() != 2 {
        return Err(bad(
            "A sponsored settle carries the relayer's and the buyer's signatures.",
        ));
    }

    // The message the relayer signed for these fields at this blockhash. Both
    // were compiled by `expected_message`, so equal fields give equal bytes and
    // any difference at all is a different transaction.
    let expected = expected_message(
        params,
        &sponsor.pubkey(),
        *transaction.message.recent_blockhash(),
    )?;
    let ours = message_bytes(&expected)?;
    let theirs = message_bytes(&transaction.message)?;
    if ours != theirs {
        // Either the wallet rewrote the prepared transaction (which also broke
        // the relayer's signature) or the request names another invoice. The
        // shapes and the first differing byte say which.
        let (our_accounts, our_instruction_accounts, our_data) = shape(&expected);
        let (their_accounts, their_instruction_accounts, their_data) = shape(&transaction.message);
        tracing::warn!(
            cluster = %logged(cluster),
            buyer = %params.buyer,
            seller = %params.seller,
            amount = params.amount,
            mint = %mint_label(params),
            memo_len = params.memo.len(),
            accounts = their_accounts,
            expected_accounts = our_accounts,
            instruction_accounts = their_instruction_accounts,
            expected_instruction_accounts = our_instruction_accounts,
            data_len = their_data,
            expected_data_len = our_data,
            first_difference = ?first_difference(&ours, &theirs),
            "a sponsored settle was not the transaction the relayer prepared"
        );
        return Err(bad(
            "This is not the transaction prepared for this invoice. If your wallet changed it (for example by adding a priority fee), turn that off and try again.",
        ));
    }

    // Ed25519 signatures are deterministic, so the relayer's signature over
    // these bytes is the one `prepare` produced — and `prepare` recorded it.
    let relayer_signature = sponsor.sign_message(&ours);
    if transaction.signatures[0] != relayer_signature {
        return Err(bad("This settle was not prepared by this relayer."));
    }
    let verified = transaction.verify_with_results();
    if verified.len() != 2 || !verified.iter().all(|ok| *ok) {
        return Err(bad(
            "The buyer's signature does not match this transaction.",
        ));
    }

    Ok(relayer_signature)
}

/// The invoice a Solana Pay wallet asked to pay, for [`solana_pay_settle`].
pub struct SolanaPaySettle<'a> {
    pub buyer: Pubkey,
    pub seller: Pubkey,
    pub reference: Pubkey,
    /// `None` settles in SOL (`settle_payment`); a USDC or EURC mint settles
    /// in that token (`settle_token_payment`).
    pub mint: Option<Pubkey>,
    pub amount: u64,
    pub memo: &'a str,
    pub cluster: &'a str,
    pub blockhash: Hash,
    /// The address the wallet called from (`rate_limit::caller`). A Solana Pay
    /// wallet carries no session, so this is who a failure is charged to.
    pub caller: &'a str,
}

/// The settle a Solana Pay wallet signs and sends itself, SOL or token, with the relayer as
/// fee payer and its signature already on it — legacy wire bytes. `Ok(None)`
/// when no relayer will pay (none configured, a limit reached, or the settle
/// failed its dry run): the caller hands the wallet its own self-paid settle
/// instead. An error when this caller is paused, carrying the explanation the
/// wallet shows: a paused caller is not offered a payment at all.
///
/// The wallet sends this one, not us, so it is never marked submitted; its
/// outcome is resolved like any other signed settle.
pub async fn solana_pay_settle(
    state: &AppState,
    request: &SolanaPaySettle<'_>,
) -> ApiResult<Option<Vec<u8>>> {
    let Some(sponsor) = sponsor_keypair() else {
        return Ok(None);
    };
    let params = Params {
        buyer: request.buyer,
        seller: request.seller,
        reference: request.reference,
        mint: request.mint,
        amount: request.amount,
        memo: request.memo.to_owned(),
    };
    resolve_outcomes(state).await;
    let caller = caller_key(request.caller);
    if let Some(pause) = current_pause(state, None, &caller).await? {
        return Err(paused(&pause));
    }
    if check_limits(state, Some(&params.buyer.to_string()))
        .await
        .is_err()
    {
        return Ok(None);
    }
    let message = legacy_message(&params, &sponsor.pubkey(), request.blockhash);
    let Ok(endpoint) = resolve_endpoint(None, request.cluster) else {
        return Ok(None);
    };
    // A settle that would fail is not signed; the wallet then gets the
    // self-paid one, which its own preview will show failing.
    if dry_run_with_fallback(request.cluster, &endpoint, &message)
        .await
        .is_err()
    {
        return Ok(None);
    }
    let signer = SignedBy {
        user_id: None,
        caller: Some(&caller),
    };
    let signed = sign_and_record(state, signer, &sponsor, &params, request.cluster, message).await;
    Ok(match signed {
        Ok((transaction, _)) => bincode::serialize(&transaction).ok(),
        Err(error) => {
            tracing::warn!(?error, "a Solana Pay settle could not be sponsored");
            None
        }
    })
}

/// The fallback for [`solana_pay_settle`]: the same settle with the wallet as
/// its own sponsor, unsigned, in legacy wire format with the wallet's one
/// signature slot empty.
///
/// The program refunds a self-sponsoring wallet both rents and one signature's
/// network fee in the same instruction, so the buyer still spends the price.
/// The compute-unit limit is what keeps the wallet from adding a priority price
/// on top — the one cost nothing refunds.
pub fn self_paid_solana_pay_settle(request: &SolanaPaySettle<'_>) -> ApiResult<Vec<u8>> {
    let params = Params {
        buyer: request.buyer,
        seller: request.seller,
        reference: request.reference,
        mint: request.mint,
        amount: request.amount,
        memo: request.memo.to_owned(),
    };
    let message = legacy_message(&params, &request.buyer, request.blockhash);
    bincode::serialize(&VersionedTransaction {
        signatures: vec![Signature::default()],
        message,
    })
    .map_err(|_| ApiError::Internal("the settle could not be serialized".into()))
}

#[cfg(test)]
mod tests;
