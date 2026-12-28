//! Shop ratings: a buyer's 1 to 5 stars for a shop, given with the paid invoice
//! as proof.
//!
//! One invoice rates one shop once. Sending a rating again changes it, so a
//! buyer can correct a mistake from the transaction list later. A buyer who
//! scanned a counter code has no account here, which is why the route is open:
//! the invoice must be this shop's own settled payment.
//!
//! The shop's owning account cannot rate it, and a payment made from the
//! shop's own wallet cannot rate it. An anonymous caller is still open,
//! though: a seller who sends no session token can rate a buyer's invoice,
//! because the route has nothing to tell that caller from the buyer.

use axum::extract::{Json, Path, State};
use axum::http::HeaderMap;

use crate::auth;
use crate::payments::{self, ApiError, ApiResult};

use super::model::{RateShopRequest, ShopRatingResponse};

/// `POST /api/shops/{id}/ratings`: rate this shop for one settled payment.
pub async fn rate(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Json(request): Json<RateShopRequest>,
) -> ApiResult<Json<ShopRatingResponse>> {
    if !(1..=5).contains(&request.rating) {
        return Err(payments::bad("A rating must be from 1 to 5 stars."));
    }
    let pubkey = payments::parse_pubkey(request.invoice.trim(), "invoice")?;
    let invoice = pubkey.to_string();
    let mut connection = state.db.connect().map_err(auth::internal)?;

    // The invoice must be this shop's own: one made on its page, or a reusable
    // code filed under it. An unknown address and another shop's invoice answer
    // the same 404. The row also names the cluster and endpoint it was made
    // with, for the chain read below.
    let (cluster, endpoint, product_ids) = {
        const FILED_HERE: &str =
            "(m.shop_id = ?2 OR (m.shop_id IS NULL AND m.reusable_id <> '' AND \
             m.reusable_id IN (SELECT id FROM reusable_links WHERE shop_id = ?2)))";
        let mut found = None;
        for matched in [
            "invoice_meta m WHERE m.id = ?1",
            // A code applied at the checkout moves the payment to an address no
            // invoice row was written for. Its settlement still names the seller
            // and the invoice's own random reference, and the program bound both
            // into the paid address, so they lead back to the row.
            "settled_payments p JOIN invoice_meta m \
             ON m.seller = p.seller AND m.reference = p.reference \
             WHERE p.invoice = ?1 AND p.reference <> ''",
        ] {
            let mut rows = connection
                .query(
                    &format!(
                        "SELECT m.cluster, m.endpoint, m.product_ids FROM {matched} \
                         AND {FILED_HERE} LIMIT 1"
                    ),
                    libsql::params![invoice.clone(), shop_id.clone()],
                )
                .await
                .map_err(auth::internal)?;
            found = rows.next().await.map_err(auth::internal)?;
            if found.is_some() {
                break;
            }
        }
        let Some(row) = found else {
            return Err(ApiError::NotFound(
                "We could not find that payment on this shop.".into(),
            ));
        };
        let stored: String = row.get::<String>(2).unwrap_or_default();
        let mut product_ids: Vec<String> = Vec::new();
        for id in stored.split(',').map(str::trim).filter(|id| !id.is_empty()) {
            if !product_ids.iter().any(|kept| kept == id) {
                product_ids.push(id.to_string());
            }
        }
        (
            row.get::<String>(0).unwrap_or_default(),
            row.get::<String>(1).unwrap_or_default(),
            product_ids,
        )
    };

    // Only a settled payment can be rated. The settlement row is the usual
    // proof, but the best-effort row can be missing right after payment, so
    // fall back to reading the status from the cluster the same way a receipt
    // does.
    let mut buyer = settled_payer(&connection, &invoice).await?;
    if buyer.is_none() {
        let endpoint = if endpoint.trim().is_empty() {
            payments::resolve_endpoint(None, &cluster)?
        } else {
            endpoint
        };
        let record = payments::fetch_payment_at(&endpoint, &cluster, pubkey, &state.db).await?;
        if record.status != payments::PaymentStatus::Settled {
            return Err(ApiError::Conflict(
                "Only a settled payment can be rated.".into(),
            ));
        }
        connection = state.db.connect().map_err(auth::internal)?;
        buyer = match settled_payer(&connection, &invoice).await? {
            Some(payer) => Some(payer),
            None => record.settled_by,
        };
    }
    let buyer = buyer.unwrap_or_default();

    // The shop's owner knows every invoice address from their own transaction
    // list, so an owning account, or a payment from the shop's own wallet, is
    // refused. An anonymous owner cannot be told apart from the buyer here.
    let (owner, owner_wallet) = shop_owner(&connection, &shop_id)
        .await?
        .ok_or_else(|| ApiError::NotFound("We could not find that payment on this shop.".into()))?;
    let user_id = auth::optional_user(&state.db, &headers)
        .await
        .map(|user| user.id);
    if user_id.as_deref() == Some(owner.as_str()) {
        return Err(ApiError::Forbidden("A shop cannot rate itself.".into()));
    }
    if !owner_wallet.is_empty() && !buyer.is_empty() && buyer == owner_wallet {
        return Err(ApiError::Forbidden("A shop cannot rate itself.".into()));
    }
    let now = auth::unix_now();
    connection
        .execute(
            "INSERT INTO shop_ratings \
                (invoice, shop_id, rating, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?4) \
             ON CONFLICT(invoice) DO UPDATE SET \
                rating = excluded.rating, updated_at = excluded.updated_at",
            libsql::params![
                invoice.clone(),
                shop_id.clone(),
                i64::from(request.rating),
                now,
            ],
        )
        .await
        .map_err(auth::internal)?;

    // The same stars go to every product the order contained, and the rows
    // are replaced rather than added so a changed rating changes the product's
    // average too. A product no longer in this shop is skipped.
    connection
        .execute(
            "DELETE FROM product_ratings WHERE invoice = ?1",
            [invoice.as_str()],
        )
        .await
        .map_err(auth::internal)?;
    for product_id in &product_ids {
        connection
            .execute(
                "INSERT INTO product_ratings \
                    (invoice, product_id, shop_id, rating, created_at, updated_at) \
                 SELECT ?1, p.id, ?2, ?3, ?4, ?4 FROM products p \
                 WHERE p.id = ?5 AND p.shop_id = ?2",
                libsql::params![
                    invoice.clone(),
                    shop_id.clone(),
                    i64::from(request.rating),
                    now,
                    product_id.clone(),
                ],
            )
            .await
            .map_err(auth::internal)?;
    }

    let (average, count) = rating_summary(&connection, &shop_id).await?;
    Ok(Json(ShopRatingResponse {
        invoice,
        shop_id,
        rating: request.rating,
        average,
        count,
    }))
}

/// The account that owns this shop and the wallet it is paid into, when the
/// shop exists.
async fn shop_owner(
    connection: &libsql::Connection,
    shop_id: &str,
) -> ApiResult<Option<(String, String)>> {
    let mut rows = connection
        .query(
            "SELECT s.user_id, COALESCE(u.wallet, '') FROM shops s \
             JOIN users u ON u.id = s.user_id WHERE s.id = ?1 LIMIT 1",
            [shop_id.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Ok(None);
    };
    Ok(Some((
        row.get::<String>(0).unwrap_or_default(),
        row.get::<String>(1).unwrap_or_default().trim().to_string(),
    )))
}

/// The payer of a stored settlement for this invoice, if there is one.
async fn settled_payer(
    connection: &libsql::Connection,
    invoice: &str,
) -> ApiResult<Option<String>> {
    let mut rows = connection
        .query(
            "SELECT payer FROM settled_payments WHERE invoice = ?1 LIMIT 1",
            [invoice.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Ok(None);
    };
    Ok(Some(row.get::<String>(0).unwrap_or_default()))
}

/// A shop's average rating and how many ratings it has.
pub(super) async fn rating_summary(
    connection: &libsql::Connection,
    shop_id: &str,
) -> ApiResult<(f64, u64)> {
    let mut rows = connection
        .query(
            "SELECT COALESCE(AVG(rating), 0.0), COUNT(*) FROM shop_ratings WHERE shop_id = ?1",
            [shop_id.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Ok((0.0, 0));
    };
    let average: f64 = row.get(0).unwrap_or(0.0);
    let count = row.get::<i64>(1).unwrap_or(0).max(0) as u64;
    Ok(((average * 100.0).round() / 100.0, count))
}
