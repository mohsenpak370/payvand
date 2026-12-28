//! Payment endpoints that compose the payments and discounts modules.

use std::collections::HashSet;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;

use crate::payments::{ApiError, CreatePaymentRequest, PaymentQuery};
use crate::AppState;

/// The invoice request plus the products its cart contained, which are kept
/// beside the invoice so a rating of the order reaches those products too.
#[derive(Deserialize)]
pub(crate) struct CreatePaymentBody {
    #[serde(flatten)]
    request: CreatePaymentRequest,
    #[serde(default)]
    product_ids: Vec<String>,
}

/// Validates a payment request the seller's wallet just wrote on chain and
/// returns the canonical record together with the QR payload to render.
/// Only reachable by a signed-in account.
pub(crate) async fn create_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreatePaymentBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let CreatePaymentBody {
        request,
        product_ids: requested_products,
    } = body;
    let user = crate::auth::require_user(&state.db, &headers).await?;
    let discount_code = request.discount_code.clone();
    // A shop named in the body is checked before anything is recorded: the id
    // comes from the client, and a payment must never be filed under somebody
    // else's shop.
    let shop_id =
        crate::shops::require_own_shop(&state.db, &user.id, request.shop_id.as_deref()).await?;
    if shop_id.is_some() {
        crate::subscription::require_shop_access(&state, &user.id).await?;
    }
    // Only products of that shop are kept, and only once each: the client's
    // list is a hint and must never rate another shop's product.
    let product_ids = match shop_id.as_deref() {
        Some(shop_id) => {
            let connection = state.db.connect().map_err(crate::auth::internal)?;
            let mut rows = connection
                .query(
                    "SELECT id FROM products WHERE shop_id = ?1",
                    [shop_id.to_string()],
                )
                .await
                .map_err(crate::auth::internal)?;
            let mut owned = HashSet::new();
            while let Some(row) = rows.next().await.map_err(crate::auth::internal)? {
                owned.insert(row.get::<String>(0).map_err(crate::auth::internal)?);
            }
            let mut kept: Vec<String> = Vec::new();
            for id in requested_products {
                if owned.contains(&id) && !kept.contains(&id) {
                    kept.push(id);
                }
            }
            kept
        }
        None => Vec::new(),
    };
    let mut payment = crate::payments::create_payment(request)?;
    // The invoice is recorded here, with its name, its facts, the account that
    // made it and the shop it was made on: the feeds list these rows and ask the
    // cluster only whether each one settled.
    crate::payments::remember_invoice_with_code(
        &state.db,
        &payment,
        Some(&user.id),
        None,
        shop_id.as_deref(),
        discount_code.as_deref(),
        &product_ids,
    )
    .await;

    // The buyer's scan-to-pay screen asks the API for this seller's codes.
    payment.seller_user = Some(user.id.clone());
    // A code attached to the invoice is priced here, before the payload is
    // built, so the buyer's screen can apply it without anyone typing it.
    if let Some(code) = discount_code {
        payment.discount =
            Some(crate::discounts::resolve_for_seller(&state.db, &user.id, &code).await?);
    }
    let qr_payload = crate::payments::issue_code(&state.db, &payment, shop_id.as_deref()).await?;
    Ok(Json(
        serde_json::json!({ "payment": payment, "qrPayload": qr_payload }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct CodeQuery {
    #[serde(default)]
    key: String,
}

/// The invoice a short payment link names. Public like the status read, but
/// only for a caller holding the link: the key is in it.
pub(crate) async fn payment_code(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<CodeQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let payload = crate::payments::read_code(&state.db, &id, &query.key).await?;
    Ok(Json(serde_json::json!({ "qrPayload": payload })))
}

/// Live status of a payment, read straight from the cluster.
pub(crate) async fn get_payment(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<PaymentQuery>,
) -> Result<Json<crate::payments::PaymentRecord>, ApiError> {
    Ok(Json(
        crate::payments::fetch_payment(&id, query, &state.db).await?,
    ))
}

/// Batch status read — the seller's screen watches the invoice address and
/// every discounted variant in a single round trip.
pub(crate) async fn watch_payments(
    State(state): State<AppState>,
    Json(request): Json<crate::payments::WatchRequest>,
) -> Result<Json<Vec<crate::payments::PaymentRecord>>, ApiError> {
    Ok(Json(crate::payments::fetch_many(request, &state.db).await?))
}
