//! `GET /api/shops/{id}/transactions`: the payments one of the seller's shops
//! took, from our own rows only.
//!
//! The profile feed is the whole wallet — what it sold and what it bought — and
//! falls back to the program scan for anything it never recorded. A shop is
//! narrower on both counts: it only ever receives, and only an invoice this API
//! recorded can say which shop it was made on, so there is nothing a scan could
//! add. Which rows count as the shop's is `payments::shop_invoices`.

use axum::extract::{Json, Path, State};
use axum::http::HeaderMap;

use crate::auth;
use crate::payments::{self, ApiError, ApiResult};

use super::matching::match_transactions;
use super::meta::fill_invoice_meta;
use super::model::TransactionsResponse;
use super::transactions::{one_per_invoice, resolve_recorded};

/// The newest payments a shop's page lists.
const SHOP_TRANSACTION_LIMIT: usize = 50;

pub async fn shop_transactions(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
) -> ApiResult<Json<TransactionsResponse>> {
    let user = auth::require_user(&state.db, &headers).await?;
    // The shop is checked before the wallet: a shop id that is not this
    // account's answers the same whether or not a wallet is linked.
    let shop_id = crate::shops::require_own_shop(&state.db, &user.id, Some(&shop_id))
        .await?
        .ok_or_else(|| ApiError::BadRequest("That shop no longer exists.".into()))?;
    let wallet = user.wallet.ok_or_else(|| {
        ApiError::BadRequest("Link your wallet on the profile page first.".into())
    })?;

    let cluster = payments::default_cluster();
    let endpoint = payments::resolve_endpoint(None, &cluster)?;

    let own = payments::shop_invoices(
        &state.db,
        &wallet,
        &cluster,
        &user.id,
        &shop_id,
        SHOP_TRANSACTION_LIMIT,
    )
    .await;
    // A reusable code on this shop's counter can be paid while nobody watches
    // its status; the newest unpaid lookups are asked about here, like on the
    // profile, so such a payment is listed from the first load that finds it.
    let awaiting = payments::shop_reusable_awaiting(
        &state.db,
        &wallet,
        &cluster,
        &user.id,
        &shop_id,
        payments::AWAITING_REUSABLE_LIMIT,
    )
    .await;
    let records =
        one_per_invoice(resolve_recorded(&state.db, own, awaiting, &cluster, &endpoint).await);

    // Every row is an invoice this wallet made, so each one reads as received;
    // no allowance is involved in being paid.
    let mut items = match_transactions(records, &[], &wallet);
    let total = items.len();
    items.truncate(SHOP_TRANSACTION_LIMIT);
    fill_invoice_meta(&state.db, &mut items).await;

    Ok(Json(TransactionsResponse {
        wallet,
        total,
        cluster,
        items,
    }))
}
