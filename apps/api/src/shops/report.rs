//! Shop reports: a complaint about a shop, sent by a buyer or a visitor for the
//! admin to read.
//!
//! No account is needed, because a buyer who scanned a counter code has none.
//! Anyone who can open the shop's page can send a report, so the route is paced
//! per caller (`throttle.rs`, 5 an hour) and the caller's address is kept only
//! as a digest. An admin reads each report and decides: nothing here takes a
//! shop down or moves money.

use axum::extract::{Json, Path, State};
use axum::http::{HeaderMap, StatusCode};

use crate::auth;
use crate::payments::{self, ApiError, ApiResult};

use super::model::{
    ReportShopRequest, ShopReportResponse, MAX_REPORT_MESSAGE_LEN, MIN_REPORT_MESSAGE_LEN,
    REPORT_REASONS,
};

/// `POST /api/shops/{id}/reports`: report this shop for bad behavior.
pub async fn report(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Json(request): Json<ReportShopRequest>,
) -> ApiResult<(StatusCode, Json<ShopReportResponse>)> {
    let reason = request.reason.trim().to_ascii_lowercase();
    if !REPORT_REASONS.contains(&reason.as_str()) {
        return Err(payments::bad(
            "A report reason can be fraud, not_delivered, abuse or other.",
        ));
    }
    let message = request.message.trim().to_string();
    let length = message.chars().count();
    if length < MIN_REPORT_MESSAGE_LEN {
        return Err(payments::bad(format!(
            "Tell us what happened in at least {MIN_REPORT_MESSAGE_LEN} characters."
        )));
    }
    if length > MAX_REPORT_MESSAGE_LEN {
        return Err(payments::bad(format!(
            "A report must be at most {MAX_REPORT_MESSAGE_LEN} characters."
        )));
    }

    let user_id = auth::optional_user(&state.db, &headers)
        .await
        .map(|user| user.id);
    let caller = crate::rate_limit::caller(&headers);
    let id = auth::random_id();
    let connection = state.db.connect().map_err(auth::internal)?;
    // One statement: the report is written only when the shop exists, so an
    // unknown shop answers 404 and a shop deleted a moment ago leaves no row.
    let written = connection
        .execute(
            "INSERT INTO shop_reports \
                (id, shop_id, reason, message, user_id, caller_hash, created_at) \
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7 \
             WHERE EXISTS (SELECT 1 FROM shops WHERE id = ?2 AND hidden = 0)",
            libsql::params![
                id.clone(),
                shop_id,
                reason,
                message,
                user_id,
                // The caller's address as the rate limiter stores it: a digest,
                // never the address itself.
                crate::rate_limit::digest("shop-report", &caller),
                auth::unix_now(),
            ],
        )
        .await
        .map_err(auth::internal)?;
    if written == 0 {
        return Err(ApiError::NotFound("We could not find that shop.".into()));
    }

    Ok((StatusCode::CREATED, Json(ShopReportResponse { id })))
}
