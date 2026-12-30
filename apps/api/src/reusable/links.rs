//! Storing a seller's offer, and minting a visitor's invoice from it.

use std::str::FromStr;

use solana_pubkey::Pubkey;

use crate::payments::{ApiError, ApiResult, PaymentRecord};

use super::model::{CreateReusableRequest, ReusableLink, LINK_PATH_PREFIX};
use super::offer::{fresh_reference, invoice_request, Offer, StoredLink};

/// Makes a reusable code for the signed-in seller's own wallet.
pub async fn create_link(
    state: &crate::AppState,
    user: &crate::auth::User,
    request: CreateReusableRequest,
) -> ApiResult<ReusableLink> {
    let db = &state.db;
    // The wallet in the request is the one that gets paid, so it has to be the
    // account's own: an offer in someone else's name would take their money.
    match user.wallet.as_deref() {
        Some(wallet) if wallet == request.seller => {}
        _ => {
            return Err(ApiError::Forbidden(
                "Link a wallet to this account before making a reusable code.".to_string(),
            ))
        }
    }
    let seller = request.seller.trim().to_string();
    if Pubkey::from_str(&seller).is_err() {
        return Err(ApiError::BadRequest(
            "seller is not a wallet address".to_string(),
        ));
    }

    // A code filed under a shop is a new shop payment link: the shop must be
    // this account's, and the subscription must still allow shop actions.
    // Plain codes and codes already handed out are never gated here.
    let shop_id = match request
        .shop_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    {
        Some(_) => {
            let owned =
                crate::shops::require_own_shop(db, &user.id, request.shop_id.as_deref()).await?;
            crate::subscription::require_shop_access(state, &user.id).await?;
            owned
        }
        None => None,
    };

    let currency = request.currency.trim().to_ascii_lowercase();
    let memo = request.memo.trim().to_string();
    let name = request.name.unwrap_or_default().trim().to_string();
    let description = request.description.unwrap_or_default().trim().to_string();

    // The offer's price is validated by the same code a one-time invoice goes
    // through — currencies for the cluster, the amount, and the field limits —
    // so a reusable code can never charge something an invoice would refuse.
    // The invoice it derives is thrown away: only the offer is stored.
    let probe = invoice_request(
        &fresh_reference()?,
        &Offer {
            seller: &seller,
            cluster: &request.cluster,
            endpoint: request.endpoint.clone(),
            currency: &currency,
            amount: request.amount,
            memo: &memo,
            name: &name,
            description: &description,
        },
    );
    let record = crate::payments::create_payment(probe)?;
    let config = crate::config::config_for_cluster(&record.cluster).await?;
    crate::payments::ensure_options_above_floor(&config, &record.options)?;

    let id = crate::auth::random_id();
    let now = crate::auth::unix_now();
    let written = async {
        let connection = db.connect()?;
        connection
            .execute(
                "INSERT INTO reusable_links \
                    (id, seller, seller_user, shop_id, cluster, endpoint, currency, amount, \
                     memo, name, description, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                libsql::params![
                    id.clone(),
                    seller.clone(),
                    user.id.clone(),
                    shop_id.clone(),
                    request.cluster.clone(),
                    request.endpoint.clone().unwrap_or_default(),
                    currency.clone(),
                    request.amount as i64,
                    memo.clone(),
                    name.clone(),
                    description.clone(),
                    now
                ],
            )
            .await?;
        Ok::<(), crate::db::DbError>(())
    }
    .await;
    if let Err(error) = written {
        return Err(ApiError::Internal(format!(
            "reusable link not stored: {error}"
        )));
    }

    crate::progress::reusable_created(db, &user.id, now).await;

    Ok(ReusableLink {
        id: id.clone(),
        seller,
        cluster: request.cluster,
        currency,
        amount: request.amount,
        memo,
        name,
        description,
        path: format!("{LINK_PATH_PREFIX}{id}"),
        created_at_unix: now,
    })
}

/// The account's own reusable codes, newest first, narrowed to one shop when
/// the page is a shop's.
///
/// A permanent code is printed once and stands on a counter, so having it again
/// means listing the one already stored — not making a second one that charges
/// the same price at a different address. The shop id comes from the client, so
/// it is checked the way every other shop id is.
pub async fn list_links(
    db: &libsql::Database,
    user: &crate::auth::User,
    shop_id: Option<String>,
) -> ApiResult<Vec<ReusableLink>> {
    let shop_id = crate::shops::require_own_shop(db, &user.id, shop_id.as_deref()).await?;

    let read = async {
        let connection = db.connect()?;
        // `?2 IS NULL OR` is the two reads in one statement: the account's own
        // codes, or the ones filed under a shop of theirs.
        let mut rows = connection
            .query(
                "SELECT id, seller, cluster, currency, amount, memo, name, description, \
                        created_at \
                 FROM reusable_links \
                 WHERE seller_user = ?1 AND (?2 IS NULL OR shop_id = ?2) \
                 ORDER BY created_at DESC, rowid DESC",
                libsql::params![user.id.clone(), shop_id],
            )
            .await?;
        let mut links = Vec::new();
        while let Some(row) = rows.next().await? {
            let id: String = row.get(0).unwrap_or_default();
            let amount: i64 = row.get(4).unwrap_or(0);
            links.push(ReusableLink {
                path: format!("{LINK_PATH_PREFIX}{id}"),
                id,
                seller: row.get(1).unwrap_or_default(),
                cluster: row.get(2).unwrap_or_default(),
                currency: row.get(3).unwrap_or_default(),
                amount: amount.max(0) as u64,
                memo: row.get(5).unwrap_or_default(),
                name: row.get(6).unwrap_or_default(),
                description: row.get(7).unwrap_or_default(),
                created_at_unix: row.get(8).unwrap_or(0),
            });
        }
        Ok::<Vec<ReusableLink>, crate::db::DbError>(links)
    }
    .await;

    match read {
        Ok(links) => Ok(links),
        Err(error) => {
            tracing::info!(%error, "reusable links were not readable");
            Err(ApiError::Internal(
                "These payment codes could not be read.".to_string(),
            ))
        }
    }
}

/// Deletes one of the signed-in account's reusable codes.
///
/// Payments already made through the code stay in the seller's history; only
/// the stored offer is removed, so its link can no longer mint a new invoice.
pub async fn delete_link(
    db: &libsql::Database,
    user: &crate::auth::User,
    id: &str,
) -> ApiResult<()> {
    let deleted = async {
        let connection = db.connect()?;
        let count = connection
            .execute(
                "DELETE FROM reusable_links WHERE id = ?1 AND seller_user = ?2",
                libsql::params![id.to_string(), user.id.clone()],
            )
            .await?;
        Ok::<u64, crate::db::DbError>(count)
    }
    .await;

    match deleted {
        Ok(0) => Err(ApiError::NotFound(
            "This payment code does not exist.".to_string(),
        )),
        Ok(_) => Ok(()),
        Err(error) => {
            tracing::info!(%error, "a reusable link was not deleted");
            Err(ApiError::Internal(
                "The payment code could not be deleted.".to_string(),
            ))
        }
    }
}

/// Mints one fresh invoice for a visitor of this code.
///
/// The reference is random, so two payers of the same code never share an
/// address — which is the whole point: the second payment would otherwise be
/// refused as already settled.
pub async fn mint_invoice(db: &libsql::Database, id: &str) -> ApiResult<(PaymentRecord, String)> {
    let link = load_link(db, id)
        .await?
        .ok_or_else(|| ApiError::NotFound("This payment code does not exist.".to_string()))?;
    if link.shop_hidden {
        return Err(ApiError::NotFound(
            "This payment code does not exist.".to_string(),
        ));
    }

    let reference = fresh_reference()?;
    let request = invoice_request(&reference, &link.offer());
    let mut payment = crate::payments::create_payment(request)?;
    let config = crate::config::config_for_cluster(&payment.cluster).await?;
    crate::payments::ensure_options_above_floor(&config, &payment.options)?;
    // The invoice is recorded like any other, under the account that made the
    // offer: this is what puts a reusable code's payments in the seller's
    // history and answer the buyer's status reads from our own rows. The code's
    // id travels with the row, so history can leave this lookup out until it is
    // paid — a visit is not a sale.
    crate::payments::remember_invoice(db, &payment, Some(&link.seller_user), Some(id), None).await;
    payment.seller_user = Some(link.seller_user.clone());
    payment.created_at_unix = crate::auth::unix_now();
    let qr_payload = crate::payments::issue_code(db, &payment, link.shop_id.as_deref()).await?;
    Ok((payment, qr_payload))
}

async fn load_link(db: &libsql::Database, id: &str) -> ApiResult<Option<StoredLink>> {
    let read = async {
        let connection = db.connect()?;
        let mut rows = connection
            .query(
                "SELECT l.seller, l.seller_user, l.cluster, l.endpoint, l.currency, l.amount, \
                        l.memo, l.name, l.description, COALESCE(s.hidden, 0), \
                        s.id \
                 FROM reusable_links l LEFT JOIN shops s ON s.id = l.shop_id \
                 WHERE l.id = ?1",
                libsql::params![id.to_string()],
            )
            .await?;
        Ok::<Option<StoredLink>, crate::db::DbError>(rows.next().await?.map(|row| StoredLink {
            seller: row.get(0).unwrap_or_default(),
            seller_user: row.get(1).unwrap_or_default(),
            cluster: row.get(2).unwrap_or_default(),
            endpoint: row.get(3).unwrap_or_default(),
            currency: row.get(4).unwrap_or_default(),
            amount: row.get::<i64>(5).unwrap_or(0).max(0) as u64,
            memo: row.get(6).unwrap_or_default(),
            name: row.get(7).unwrap_or_default(),
            description: row.get(8).unwrap_or_default(),
            shop_hidden: row.get::<i64>(9).unwrap_or(0) != 0,
            shop_id: row.get::<Option<String>>(10).unwrap_or_default(),
        }))
    }
    .await;

    match read {
        Ok(link) => Ok(link),
        Err(error) => {
            tracing::info!(%error, "a reusable link was not readable");
            Err(ApiError::Internal(
                "The payment code could not be read.".to_string(),
            ))
        }
    }
}

#[cfg(test)]
mod tests;
