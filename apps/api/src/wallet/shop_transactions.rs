//! `GET /api/shops/{id}/transactions`: the payments one of the seller's shops
//! took, from our own rows only.
//!
//! The profile feed is the whole wallet — what it sold and what it bought — and
//! falls back to the program scan for anything it never recorded. A shop is
//! narrower on both counts: it only ever receives, and only an invoice this API
//! recorded can say which shop it was made on, so there is nothing a scan could
//! add. Which rows count as the shop's is `payments::shop_invoices`.

use axum::extract::{Json, Path, Query, State};
use axum::http::HeaderMap;

use crate::auth;
use crate::payments::{self, ApiError, ApiResult};

use super::matching::match_transactions;
use super::meta::fill_invoice_meta;
use super::model::{FeedQuery, TransactionsResponse};
use super::transactions::{one_per_invoice, resolve_recorded, SOURCE_LIMIT_MAX};

pub async fn shop_transactions(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Query(query): Query<FeedQuery>,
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
    // A page past the deepest one this API reads is empty, not the last page
    // again: the card would otherwise show rows it already has.
    let Some((limit, offset)) = query.page() else {
        return Ok(Json(TransactionsResponse {
            wallet,
            total: None,
            totals: None,
            cluster,
            items: Vec::new(),
        }));
    };
    let endpoint = payments::resolve_endpoint(None, &cluster)?;
    let want = (limit + offset).min(SOURCE_LIMIT_MAX);

    let own = payments::shop_invoices_page(
        &state.db, &wallet, &cluster, &user.id, &shop_id, want, offset,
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
    let all = match_transactions(records, &[], &wallet);
    // The shop's whole count and figures, not the page's: they differ once a
    // seller has more payments on a shop than one page holds. Read for the
    // first page only, so a "load more" stays one read of rows.
    let (total, totals) = if offset == 0 {
        (
            Some(
                payments::shop_history_count(&state.db, &wallet, &cluster, &user.id, &shop_id)
                    .await
                    .max(all.len()),
            ),
            Some(
                payments::shop_history_totals(
                    &state.db, &endpoint, &cluster, &wallet, &user.id, &shop_id,
                )
                .await,
            ),
        )
    } else {
        (None, None)
    };
    let mut items: Vec<_> = all.into_iter().skip(offset).take(limit).collect();
    fill_invoice_meta(&state.db, &mut items).await;

    Ok(Json(TransactionsResponse {
        wallet,
        total,
        totals,
        cluster,
        items,
    }))
}
