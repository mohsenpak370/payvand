//! `GET /api/me/progress`: the signed-in account's private XP, level and
//! badges.

use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};

use crate::auth;
use crate::payments::ApiResult;

use super::store;

/// The endpoint is private and cacheable only by the account: no shared cache
/// may keep it. No write route is exposed, so a client cannot grant itself XP.
pub async fn progress(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let user = auth::require_user(&state.db, &headers).await?;
    let body = store::read(&state.db, &user.id).await?;
    let mut response = axum::Json(body).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}
