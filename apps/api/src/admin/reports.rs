//! Shop reports, listed and pruned by an operator. A report outlives the shop it
//! names: deleting a shop removes its catalogue, not its complaints.

use axum::extract::{Json, Path, Query, State};
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};

use crate::auth;
use crate::payments::{ApiError, ApiResult};

use super::records::{record_page, record_search, RecordQuery};
use super::{first_count, require_admin, scalar};

/// One shop report as the admin reads it, with the shop, its owner and the
/// reporter when they were signed in.
#[derive(Debug, Serialize)]
pub struct AdminReport {
    pub id: String,
    pub shop_id: String,
    /// The shop's name, empty when the shop is gone.
    pub shop: String,
    /// The owning account's email, empty when the account is gone.
    pub owner: String,
    pub reason: String,
    pub message: String,
    /// The reporter's email when they were signed in, empty otherwise.
    pub reporter: String,
    /// True once the admin has marked this report as handled.
    pub handled: bool,
    /// True while the reported shop is hidden from buyers.
    pub shop_hidden: bool,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct AdminReportPage {
    pub items: Vec<AdminReport>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

/// The joins every read shares. Left joins on purpose: a report about a deleted
/// shop is still a report, and the admin must still see it.
const FROM: &str = "FROM shop_reports r \
     LEFT JOIN shops s ON s.id = r.shop_id \
     LEFT JOIN users owner ON owner.id = s.user_id \
     LEFT JOIN users reporter ON reporter.id = r.user_id";

/// What a search matches, so a blank name on a deleted shop never hides a row.
const MATCH: &str = "(COALESCE(s.name, '') LIKE ?1 OR COALESCE(owner.email, '') LIKE ?1 \
     OR r.reason LIKE ?1 OR COALESCE(reporter.email, '') LIKE ?1)";

/// Newest first, one page at a time, searched by shop, owner, reason or reporter.
pub async fn list_reports(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Query(query): Query<RecordQuery>,
) -> ApiResult<Json<AdminReportPage>> {
    require_admin(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let (limit, offset) = record_page(&query);
    let pattern = record_search(&query);

    let total = match &pattern {
        Some(pattern) => {
            let sql = format!("SELECT COUNT(*) {FROM} WHERE {MATCH}");
            let mut rows = connection
                .query(&sql, [pattern.as_str()])
                .await
                .map_err(auth::internal)?;
            first_count(&mut rows).await?
        }
        None => scalar(&connection, &format!("SELECT COUNT(*) {FROM}")).await?,
    };

    let select = format!(
        "SELECT r.id, r.shop_id, COALESCE(s.name, ''), COALESCE(owner.email, ''), \
         r.reason, r.message, COALESCE(reporter.email, ''), \
         CASE WHEN r.handled_at IS NULL THEN 0 ELSE 1 END, \
         COALESCE(s.hidden, 0), r.created_at {FROM}"
    );
    let mut rows = match &pattern {
        Some(pattern) => {
            let sql = format!(
                "{select} WHERE {MATCH} ORDER BY r.created_at DESC, r.id ASC LIMIT ?2 OFFSET ?3"
            );
            connection
                .query(&sql, (pattern.as_str(), limit, offset))
                .await
                .map_err(auth::internal)?
        }
        None => {
            let sql = format!("{select} ORDER BY r.created_at DESC, r.id ASC LIMIT ?1 OFFSET ?2");
            connection
                .query(&sql, (limit, offset))
                .await
                .map_err(auth::internal)?
        }
    };

    let mut items = Vec::new();
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        items.push(AdminReport {
            id: row.get(0).map_err(auth::internal)?,
            shop_id: row.get(1).map_err(auth::internal)?,
            shop: row.get(2).map_err(auth::internal)?,
            owner: row.get(3).map_err(auth::internal)?,
            reason: row.get(4).map_err(auth::internal)?,
            message: row.get(5).map_err(auth::internal)?,
            reporter: row.get(6).map_err(auth::internal)?,
            handled: row.get::<i64>(7).map_err(auth::internal)? != 0,
            shop_hidden: row.get::<i64>(8).map_err(auth::internal)? != 0,
            created_at: row.get(9).map_err(auth::internal)?,
        });
    }

    Ok(Json(AdminReportPage {
        items,
        total,
        limit,
        offset,
    }))
}

/// Marks a report as handled, or as open again.
#[derive(Debug, Deserialize)]
pub struct ReportHandled {
    pub handled: bool,
}

pub async fn set_report_handled(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<ReportHandled>,
) -> ApiResult<Json<serde_json::Value>> {
    require_admin(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let handled_at = request.handled.then(auth::unix_now);
    let updated = connection
        .execute(
            "UPDATE shop_reports SET handled_at = ?1 WHERE id = ?2",
            libsql::params![handled_at, id.as_str()],
        )
        .await
        .map_err(auth::internal)?;
    if updated == 0 {
        return Err(ApiError::NotFound("No report with that id.".into()));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// Removes one report, after the admin has acted on it or found it bad.
pub async fn delete_report(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    require_admin(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let removed = connection
        .execute("DELETE FROM shop_reports WHERE id = ?1", [id.as_str()])
        .await
        .map_err(auth::internal)?;
    if removed == 0 {
        return Err(ApiError::NotFound("No report with that id.".into()));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}
