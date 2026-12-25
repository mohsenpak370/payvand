//! Admin-only progress backfill, plan 0034 Task 2.3.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;

use crate::payments::ApiResult;
use crate::progress::{backfill as run_backfill, BackfillReport};

use super::require_admin;

/// `POST /api/admin/progress/backfill` — fill missing progress events from the
/// rows that already exist. Safe to call again; a second run adds nothing.
pub async fn backfill_progress(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<BackfillReport>> {
    require_admin(&state.db, &headers).await?;
    Ok(Json(run_backfill(&state.db).await?))
}
