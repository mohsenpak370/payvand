//! `GET /api/shops/{id}/transactions.csv`: the settlements one of the seller's
//! shops took, as a file a bookkeeping tool can open.
//!
//! The rows are the ones this API recorded — a settlement is in
//! `settled_payments` once some read resolved it — so an export never scans the
//! chain and never holds a request open on history. A payment nobody's client
//! observed is in the file from the first status read that resolves it, which
//! is what the shop page and the export both rely on.

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::auth;
use crate::format::{amount_text, day_start, iso_utc};
use crate::payments::{self, ApiError, ApiResult};

use super::matching::match_transactions;
use super::meta::fill_invoice_meta;
use super::model::MyTransaction;

/// Rows one export may carry. A shop with years of history should not hold a
/// serverless request open: the seller narrows the range instead, and the
/// response says when it was cut.
const EXPORT_LIMIT: usize = 5000;

/// The widest range one file may ask for, so a typo in a year is a refusal
/// rather than a longer read.
const MAX_RANGE_DAYS: i64 = 366;

/// The file's columns, in order.
const COLUMNS: &str = "invoice,settled_at,status,currency,memo,name,buyer,amount_base_units,decimals,amount,fee_base_units,seller_proceeds_base_units,items,cluster,refunded_base_units,refunded_at";

#[derive(Debug, Default, Deserialize)]
pub struct ExportQuery {
    /// `YYYY-MM-DD`, from 00:00:00 UTC.
    pub from: Option<String>,
    /// `YYYY-MM-DD`, through the end of that day.
    pub to: Option<String>,
}

/// The shop's recorded settlements, newest first, as CSV.
pub async fn shop_transactions_csv(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Query(query): Query<ExportQuery>,
) -> ApiResult<Response> {
    let user = auth::require_user(&state.db, &headers).await?;
    // The same two gates as the page this file mirrors: the shop must be this
    // account's, and the account must have the wallet the payments were made to.
    let shop_id = crate::shops::require_own_shop(&state.db, &user.id, Some(&shop_id))
        .await?
        .ok_or_else(|| ApiError::BadRequest("That shop no longer exists.".to_string()))?;
    let wallet = user.wallet.ok_or_else(|| {
        ApiError::BadRequest("Link your wallet on the profile page first.".to_string())
    })?;

    let (from, to) = range(&query)?;
    let cluster = payments::default_cluster();
    let endpoint = payments::resolve_endpoint(None, &cluster)?;
    let mut records = payments::shop_settlements(
        &state.db,
        &endpoint,
        &cluster,
        &user.id,
        &shop_id,
        EXPORT_LIMIT + 1,
    )
    .await;
    // One row over the limit is how the answer knows it was cut, without a
    // count query over everything the shop has ever taken.
    let truncated = records.len() > EXPORT_LIMIT;
    records.truncate(EXPORT_LIMIT);

    let mut items = match_transactions(records, &[], &wallet);
    fill_invoice_meta(&state.db, &mut items).await;
    let rows: Vec<&MyTransaction> = items
        .iter()
        .filter(|item| in_range(item.settled_at_unix, from, to))
        .collect();

    let csv = table(&rows, &cluster);
    let filename = format!("shop-{shop_id}-payments.csv");
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .map_err(|error| ApiError::Internal(format!("csv filename: {error}")))?;
    let mut response = ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv).into_response();
    let out = response.headers_mut();
    out.insert(header::CONTENT_DISPOSITION, disposition);
    if truncated {
        // The browser shows a warning; the file is still a valid CSV of the
        // newest rows, so opening it is never a mistake.
        out.insert(
            header::HeaderName::from_static("x-export-truncated"),
            HeaderValue::from_static("true"),
        );
    }
    Ok(response)
}

/// The requested range as `(from, to)` unix bounds, `to` exclusive and already
/// moved past the whole day it names. Empty means unbounded on that side.
fn range(query: &ExportQuery) -> ApiResult<(Option<i64>, Option<i64>)> {
    let from = match query.from.as_deref().map(str::trim) {
        Some(day) if !day.is_empty() => Some(day_start(day).ok_or_else(|| {
            ApiError::BadRequest("\"from\" must be a date as YYYY-MM-DD.".to_string())
        })?),
        _ => None,
    };
    let to = match query.to.as_deref().map(str::trim) {
        Some(day) if !day.is_empty() => Some(
            day_start(day)
                .ok_or_else(|| {
                    ApiError::BadRequest("\"to\" must be a date as YYYY-MM-DD.".to_string())
                })?
                // Inclusive of the day it names: a settlement at 23:59 is in a
                // range that ends today.
                .saturating_add(86_400),
        ),
        _ => None,
    };
    if let (Some(from), Some(to)) = (from, to) {
        if from >= to {
            return Err(ApiError::BadRequest(
                "\"from\" must be on or before \"to\".".to_string(),
            ));
        }
        if to - from > MAX_RANGE_DAYS * 86_400 {
            return Err(ApiError::BadRequest(format!(
                "A range can be at most {MAX_RANGE_DAYS} days."
            )));
        }
    }
    Ok((from, to))
}

fn in_range(settled_at: i64, from: Option<i64>, to: Option<i64>) -> bool {
    from.is_none_or(|start| settled_at >= start) && to.is_none_or(|end| settled_at < end)
}

/// The whole file: the header, then one row per settlement, every row ended
/// with `\n` as RFC 4180 asks.
fn table(rows: &[&MyTransaction], cluster: &str) -> String {
    let mut text = String::with_capacity(COLUMNS.len() + 1 + rows.len() * 160);
    text.push_str(COLUMNS);
    text.push('\n');
    for row in rows {
        let items = row
            .items
            .iter()
            .map(|item| format!("{} × {}", item.quantity, item.name))
            .collect::<Vec<_>>()
            .join("; ");
        let fee = row.fee.map(|fee| fee.to_string()).unwrap_or_default();
        let proceeds = row
            .seller_proceeds
            .map(|proceeds| proceeds.to_string())
            .unwrap_or_default();
        let refunded_at = row
            .refunded_at_unix
            .filter(|at| *at > 0)
            .map(iso_utc)
            .unwrap_or_default();
        let status = match row.status {
            crate::payments::PaymentStatus::Refunded => "refunded",
            _ => "settled",
        };
        let fields = [
            cell(&row.id),
            cell(&iso_utc(row.settled_at_unix)),
            // Every row in this file is a settlement: the query reads the
            // settlements table, so the column is `settled` unless the seller
            // refunded the whole payment, and then it says `refunded`.
            cell(status),
            cell(&row.currency),
            cell(&row.memo),
            cell(&row.name),
            cell(&row.counterparty),
            cell(&row.amount.to_string()),
            cell(&row.decimals.to_string()),
            cell(&amount_text(row.amount, row.decimals)),
            cell(&fee),
            cell(&proceeds),
            cell(&items),
            cell(cluster),
            cell(&row.refunded_amount.to_string()),
            cell(&refunded_at),
        ];
        text.push_str(&fields.join(","));
        text.push('\n');
    }
    text
}

/// One field: quoted only when it has to be, with the quotes inside doubled —
/// and preceded by a single quote when a spreadsheet would otherwise read it as
/// a formula. A shop's own product name is text, never an instruction.
fn cell(value: &str) -> String {
    let guarded = match value.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{value}"),
        _ => value.to_string(),
    };
    if guarded.contains([',', '"', '\n', '\r']) || guarded.trim() != guarded.as_str() {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

#[cfg(test)]
mod tests;
