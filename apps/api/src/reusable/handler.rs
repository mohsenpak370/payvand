//! The `/api/reusable` routes.

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;

use crate::payments::ApiError;
use crate::AppState;

use super::links::{create_link, list_links, mint_invoice};
use super::model::{CreateReusableRequest, ListReusableQuery, ReusableLink};

/// `POST /api/reusable` — the seller's own code for a repeatable price.
pub(crate) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateReusableRequest>,
) -> Result<Json<ReusableLink>, ApiError> {
    let user = crate::auth::require_user(&state.db, &headers).await?;
    Ok(Json(create_link(&state.db, &user, request).await?))
}

/// `GET /api/reusable?shop_id=…` — the account's own codes, so a printed one
/// can be found again and printed again.
pub(crate) async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListReusableQuery>,
) -> Result<Json<Vec<ReusableLink>>, ApiError> {
    let user = crate::auth::require_user(&state.db, &headers).await?;
    Ok(Json(list_links(&state.db, &user, query.shop_id).await?))
}

/// `POST /api/reusable/{id}/invoice` — a fresh invoice for this visit.
pub(crate) async fn invoice(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (payment, qr_payload) = mint_invoice(&state.db, &id).await?;
    Ok(Json(
        serde_json::json!({ "payment": payment, "qrPayload": qr_payload }),
    ))
}
