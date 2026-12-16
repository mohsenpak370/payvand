//! `GET /api/me/transactions`: the linked wallet's history, from our own rows
//! first and the program scan only for what they cannot answer.

use axum::extract::{Json, Query, State};
use axum::http::HeaderMap;

use crate::auth;
use crate::payments::{self, ApiError, ApiResult, PaymentRecord, PaymentStatus};

use super::matching::match_transactions;
use super::meta::fill_invoice_meta;
use super::model::{FeedQuery, TransactionsResponse};

/// The most rows one source is read for one page. The merge sorts the sources
/// together, so a page's rows can all come from one of them: each source is
/// read `limit + offset` deep, which is what this caps.
pub(super) const SOURCE_LIMIT_MAX: usize = crate::payments::HISTORY_READ_MAX;

fn wants_scan(query: &FeedQuery) -> bool {
    query
        .scan
        .as_deref()
        .is_some_and(|value| value == "1" || value == "true")
}

pub async fn transactions(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Json<TransactionsResponse>> {
    let user = auth::require_user(&state.db, &headers).await?;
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

    // Our own rows answer most of this: the invoices this wallet made, and the
    // settlements it paid. The cluster is asked only what a row cannot say —
    // whether each invoice has settled — and that is one batched read for the
    // page instead of a scan of every account the program owns.
    let own = payments::recorded_invoices(&state.db, &wallet, &cluster, want).await;
    // The invoices a reusable code minted and nobody paid are not history, but
    // the newest of them are still watched: a payment made while no one was
    // polling its status is discovered here, stored, and listed from then on.
    let awaiting = payments::reusable_invoices_awaiting(
        &state.db,
        &wallet,
        &cluster,
        payments::AWAITING_REUSABLE_LIMIT,
    )
    .await;
    let mut records = resolve_recorded(&state.db, own, awaiting, &cluster, &endpoint).await;
    // A payment from an allowance is signed by its session key, so its settle
    // names a payer that is not the wallet. Which key spends for which wallet is
    // on chain — the budget account holds both — so it is looked up once and
    // kept; every load after that matches the payments with a row read.
    let mut session_keys =
        payments::session_keys_for(&state.db, &wallet, &cluster, &endpoint).await;
    let mut found_allowance = false;
    if session_keys.is_empty()
        && payments::allowance_check_due(&state.db, &wallet, &cluster, &endpoint).await
    {
        if let Ok(buyer) = payments::parse_pubkey(&wallet, "wallet") {
            if let Some(found) =
                payments::detect_allowance(&state.db, &endpoint, &cluster, &buyer).await
            {
                payments::mark_allowance_checked(&state.db, &wallet, &cluster, &endpoint).await;
                session_keys = found;
                found_allowance = !session_keys.is_empty();
            }
        }
    }

    let mut payers = vec![wallet.clone()];
    payers.extend(session_keys.iter().map(|key| key.to_string()));
    records.extend(
        payments::settlements_paid_by_any(&state.db, &endpoint, &cluster, &payers, want).await,
    );

    // The allowances this wallet is known to have, in the shape the matcher
    // reads: a payment whose payer is one of these keys is this buyer's.
    let mut budgets: Vec<payments::BudgetAccount> = match payments::parse_pubkey(&wallet, "wallet")
    {
        Ok(buyer) => session_keys
            .iter()
            .map(|key| payments::BudgetAccount {
                buyer,
                session_key: *key,
            })
            .collect(),
        Err(_) => Vec::new(),
    };

    // The fallback: the program scan, for anything we did not record — a code
    // another client made, an invoice from before this API kept rows, or a
    // payment from an allowance it has no invoice for. It reads markers only, so
    // this is the cold path rather than the usual one.
    //
    // An allowance that was just found is scanned for once: its payments are not
    // ours to have rows for until a scan has read them.
    if wants_scan(&query) || records.is_empty() || found_allowance {
        let scan = payments::fetch_program_scan(want, &state.db).await?;
        for record in scan.payments {
            if !records.iter().any(|known| known.id == record.id) {
                records.push(record);
            }
        }
        payments::remember_budgets(&state.db, &scan.budgets, &cluster, &endpoint).await;
        budgets.extend(scan.budgets);
        payments::remember_scanned(&state.db, &records).await;
    }

    // One row per invoice: an invoice this wallet both made and paid is one
    // payment, and the settled copy is the one worth showing.
    let unique = one_per_invoice(records);

    let all = match_transactions(unique, &budgets, &wallet);
    // The count and the figures describe the whole history, so they are read
    // once for the page a card opens with and kept from then on: a "load more"
    // is one read of the next rows and nothing else. A payment found only by
    // the scan is on the page but not in that count, so the count is never read
    // below the rows there are.
    let (total, totals) = if offset == 0 {
        (
            Some(
                payments::history_count(&state.db, &endpoint, &cluster, &wallet, &payers)
                    .await
                    .max(all.len()),
            ),
            Some(payments::history_totals(&state.db, &endpoint, &cluster, &wallet, &payers).await),
        )
    } else {
        (None, None)
    };
    // The merge sorts every source by time, so the page is the same list cut at
    // `offset`: a row cannot be re-sent to the next page or skipped between two.
    let mut items = page_of(all, limit, offset);
    fill_invoice_meta(&state.db, &mut items).await;

    Ok(Json(TransactionsResponse {
        wallet,
        total,
        totals,
        cluster,
        items,
    }))
}

/// Our own invoice rows, with what only the cluster knows filled in: whether
/// each one settled, and by whom. `own` is history whatever its status;
/// `awaiting` is a reusable code's unpaid lookups, of which only the paid ones
/// are returned — and marked, so they are history from then on.
pub(super) async fn resolve_recorded(
    db: &libsql::Database,
    own: Vec<PaymentRecord>,
    awaiting: Vec<PaymentRecord>,
    cluster: &str,
    endpoint: &str,
) -> Vec<PaymentRecord> {
    // What only the cluster knows: whether each of those invoices has settled,
    // and by whom. One batched read for the page, and a row that survives the
    // cluster not answering at all.
    let ids: Vec<String> = own
        .iter()
        .chain(awaiting.iter())
        .map(|record| record.id.clone())
        .collect();
    let settled = if ids.is_empty() {
        std::collections::HashMap::new()
    } else {
        payments::fetch_many(
            payments::WatchRequest {
                pdas: ids,
                cluster: Some(cluster.to_string()),
                endpoint: Some(endpoint.to_string()),
            },
            db,
        )
        .await
        .map(|records| {
            records
                .into_iter()
                .map(|record| (record.id.clone(), record))
                .collect::<std::collections::HashMap<_, _>>()
        })
        .unwrap_or_default()
    };
    let mut records: Vec<PaymentRecord> = own
        .into_iter()
        .map(|row| match settled.get(&row.id) {
            // A settlement is the whole record: it names the payer and the time.
            Some(chain) if chain.status == PaymentStatus::Settled => chain.clone(),
            Some(chain) => PaymentRecord {
                status: chain.status,
                ..row
            },
            None => row,
        })
        .collect();
    // Only a lookup that was paid belongs on the page: the rest stay watched and
    // unlisted until they settle. A paid one is marked as such, so it stays
    // history even if its settlement row was never written.
    let paid: Vec<PaymentRecord> = awaiting
        .into_iter()
        .filter_map(|row| {
            settled
                .get(&row.id)
                .filter(|chain| chain.status == PaymentStatus::Settled)
                .cloned()
        })
        .collect();
    let paid_ids: Vec<String> = paid.iter().map(|record| record.id.clone()).collect();
    payments::mark_reusable_paid(db, &paid_ids).await;
    records.extend(paid);
    records
}

/// The page a feed shows: the list from `offset`, at most `limit` rows of it.
///
/// It is cut here, after every source is merged and sorted, and never in one
/// source's own query: a page's rows can all come from one source, and a source
/// that skipped its share would leave the merge short of rows the page needs.
pub(super) fn page_of<T>(items: Vec<T>, limit: usize, offset: usize) -> Vec<T> {
    items.into_iter().skip(offset).take(limit).collect()
}

/// One row per invoice: the same invoice can arrive from our rows, the payer's
/// settlements and the scan, and the settled copy is the one worth showing.
pub(super) fn one_per_invoice(records: Vec<PaymentRecord>) -> Vec<PaymentRecord> {
    let mut unique: Vec<PaymentRecord> = Vec::with_capacity(records.len());
    for record in records {
        match unique.iter().position(|known| known.id == record.id) {
            Some(index) => {
                if record.status == PaymentStatus::Settled {
                    unique[index] = record;
                }
            }
            None => unique.push(record),
        }
    }
    unique
}

#[cfg(test)]
mod tests {
    use super::page_of;

    /// A page is the merged list cut at an offset: two pages in a row never repeat
    /// a row or skip one, and the last page holds what is left.
    #[test]
    fn a_page_is_the_merged_list_cut_at_an_offset() {
        let all: Vec<u32> = (0..10).rev().collect();
        assert_eq!(page_of(all.clone(), 4, 0), vec![9, 8, 7, 6]);
        assert_eq!(page_of(all.clone(), 4, 4), vec![5, 4, 3, 2]);
        assert_eq!(page_of(all.clone(), 4, 8), vec![1, 0]);
        assert!(
            page_of(all, 4, 10).is_empty(),
            "past the end is an empty page, not the first one again"
        );
    }
}
