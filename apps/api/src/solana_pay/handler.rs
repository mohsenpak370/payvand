//! The `/api/solana-pay` routes a wallet calls after scanning a code.
//!
//! `/api/solana-pay/{token}` pays the invoice's SOL price (or its only
//! currency, on a code that takes no SOL). `/api/solana-pay/{currency}/{token}`
//! names the currency the buyer picked on the page — `usdc`, `eurc` or `sol` —
//! so a link opened from a USDC checkout settles in USDC. The token stays the
//! last segment either way, which is where every reader of the code looks.

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap};
use axum::response::IntoResponse;
use axum::Json;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use solana_rpc_client::nonblocking::rpc_client::RpcClient;

use crate::payments::{bad, parse_pubkey, read_code, resolve_endpoint, ApiError, ApiResult};
use crate::AppState;

use super::invoice::{decode_invoice, parse_invoice, Charge, Invoice};
use super::model::{AccountQuery, AccountRequest, RequestInfo, TransactionRequest};

/// The invoice in `token`, the currency it is paid in, and that currency's
/// price after any discount.
async fn priced(
    state: &AppState,
    token: &str,
    currency: Option<&str>,
) -> ApiResult<(Invoice, Charge, u64)> {
    // `<id>.<key>` is a short link's invoice; anything else is an older code
    // that carries the whole invoice, whose alphabet has no dot.
    let invoice = match token.split_once('.') {
        Some((id, key)) => {
            let invoice = parse_invoice(&read_code(&state.db, id, key).await?)?;
            if invoice.id != id {
                return Err(bad("This is not a Payvand payment code."));
            }
            invoice
        }
        None => decode_invoice(token)?,
    };
    let charge = invoice.charge(currency)?;
    let payable = invoice.payable(&state.db, &charge).await?;
    Ok((invoice, charge, payable))
}

/// `GET /api/solana-pay/{token}` — wallet metadata for the payment.
pub async fn info(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> ApiResult<Json<RequestInfo>> {
    info_for(&state, &headers, &token, None).await
}

/// `GET /api/solana-pay/{currency}/{token}` — the same, in the named currency.
pub async fn info_in(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((currency, token)): Path<(String, String)>,
) -> ApiResult<Json<RequestInfo>> {
    info_for(&state, &headers, &token, Some(&currency)).await
}

async fn info_for(
    state: &AppState,
    headers: &HeaderMap,
    token: &str,
    currency: Option<&str>,
) -> ApiResult<Json<RequestInfo>> {
    let (invoice, charge, payable) = priced(state, token, currency).await?;
    Ok(Json(RequestInfo {
        label: invoice.label(),
        icon: icon_url(headers),
        message: invoice.description(&charge, payable),
    }))
}

/// The icon the wallet shows next to the label. The API serves it itself, so
/// the URL is absolute and points at a file the wallet can fetch.
pub async fn icon() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "image/svg+xml"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        ICON_SVG,
    )
}

/// A mark, not the full web logo: wallets render it at a few dozen pixels.
const ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="14" fill="#0b1220"/><path d="M23 47V17h11a10.5 10.5 0 0 1 0 21h-5" fill="none" stroke="#fff" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/><circle cx="29" cy="27" r="2.6" fill="#fff"/></svg>"##;

/// `https://<api-host>/api/solana-pay/icon.svg`, from the request the wallet
/// just made. Behind Vercel the scheme comes from the forwarded header.
fn icon_url(headers: &HeaderMap) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?;
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_else(|| {
            if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
                "http"
            } else {
                "https"
            }
        });
    Some(format!("{scheme}://{host}/api/solana-pay/icon.svg"))
}

/// `POST /api/solana-pay/{token}` — builds the transaction the wallet asked
/// for. Nothing is written anywhere: the wallet signs and sends it itself,
/// which is what creates the invoice account on chain.
pub async fn transaction(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(token): Path<String>,
    Query(query): Query<AccountQuery>,
    Json(request): Json<AccountRequest>,
) -> ApiResult<Json<TransactionRequest>> {
    transaction_for(&state, &headers, &token, None, query, request).await
}

/// `POST /api/solana-pay/{currency}/{token}` — the same, in the named currency:
/// `settle_token_payment` for USDC or EURC, `settle_payment` for SOL.
pub async fn transaction_in(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((currency, token)): Path<(String, String)>,
    Query(query): Query<AccountQuery>,
    Json(request): Json<AccountRequest>,
) -> ApiResult<Json<TransactionRequest>> {
    transaction_for(&state, &headers, &token, Some(&currency), query, request).await
}

async fn transaction_for(
    state: &AppState,
    headers: &HeaderMap,
    token: &str,
    currency: Option<&str>,
    query: AccountQuery,
    request: AccountRequest,
) -> ApiResult<Json<TransactionRequest>> {
    let account = query
        .account
        .as_deref()
        .filter(|value| !value.is_empty())
        .unwrap_or(&request.account);
    let payer = parse_pubkey(account, "account")?;

    // A discount code rides in the invoice, but the amount it prices is
    // resolved against the seller's own list. The address follows the amount
    // (and the mint): the program derives a different invoice per price, so
    // this pays exactly what the buyer's screen shows.
    let (invoice, charge, payable) = priced(state, token, currency).await?;

    // Only known clusters, never the endpoint carried in the token: a code is
    // just data handed to us by a stranger, and this fetch must not become a
    // request to an arbitrary host.
    let endpoint = resolve_endpoint(None, &invoice.cluster)?;
    // Through the fallback: a provider that refuses reads must not turn a
    // scanned code into a wallet that cannot pay it.
    let blockhash = crate::payments::with_fallback(&invoice.cluster, &endpoint, |url| async move {
        RpcClient::new(url)
            .get_latest_blockhash()
            .await
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|reason| {
        tracing::info!(
            reason = %crate::payments::redact_urls(&reason),
            "latest blockhash unavailable for a solana pay request"
        );
        ApiError::Internal("The network did not return a blockhash. Try again.".into())
    })?;

    // Payvand pays the network fee and fronts the records, as on every wallet
    // payment, SOL or token: the relayer signs the settle as fee payer first, and the wallet
    // adds its signature and sends it. The program refunds the relayer and
    // charges the seller in the same transaction (`docs/payment-costs.md`).
    // Only when no relayer will pay does the wallet get a settle it pays for
    // itself — refunded the same way, so the buyer still spends the price.
    let caller = crate::rate_limit::caller(headers);
    let settle = crate::sponsor::SolanaPaySettle {
        buyer: payer,
        seller: invoice.seller()?,
        reference: invoice.reference()?,
        mint: charge.mint,
        amount: payable,
        memo: &invoice.memo,
        cluster: &invoice.cluster,
        blockhash,
        caller: &caller,
    };
    let wire = match crate::sponsor::solana_pay_settle(state, &settle).await? {
        Some(wire) => wire,
        None => crate::sponsor::self_paid_solana_pay_settle(&settle)?,
    };

    Ok(Json(TransactionRequest {
        transaction: STANDARD.encode(wire),
        message: format!("Pay {} to Payvand", charge.format(payable)),
    }))
}
