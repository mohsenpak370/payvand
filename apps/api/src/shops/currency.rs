//! `POST /api/shops/{id}/currency`: moves a shop to another pricing currency.
//!
//! Prices and discount amounts are stored in the shop's own base units, so
//! they only mean something next to its currency. They move together, in one
//! transaction, and each price is judged by the new currency's minimum.

use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::Deserialize;

use crate::auth;
use crate::discounts::validate_optional_amount;
use crate::payments::{ApiError, ApiResult};

use super::model::{stored_accepted_currencies, ShopWithProducts};
use super::store::{products_for_shop, require_shop};
use super::validate::{valid_accepted_currencies, valid_price, valid_shop_currency};

#[derive(Debug, Deserialize)]
pub struct ChangeCurrencyRequest {
    /// The currency the amounts below were converted from. A shop that has
    /// moved since refuses them, so a repeated request cannot convert twice.
    pub from: String,
    pub currency: String,
    pub accepted_currencies: Vec<String>,
    /// Every variant with a price of its own, in the new currency.
    pub prices: Vec<VariantPrice>,
    /// Every fixed discount and percentage cap, in the new currency.
    #[serde(default)]
    pub discounts: Vec<DiscountAmount>,
}

#[derive(Debug, Deserialize)]
pub struct VariantPrice {
    pub variant_id: String,
    pub price_lamports: u64,
}

/// `amount` is the fixed discount, or the cap of a percentage one.
#[derive(Debug, Deserialize)]
pub struct DiscountAmount {
    pub id: String,
    pub amount: u64,
}

pub async fn change_currency(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<ChangeCurrencyRequest>,
) -> ApiResult<Json<ShopWithProducts>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let currency = valid_shop_currency(Some(&request.currency))?;
    let accepted = valid_accepted_currencies(Some(&request.accepted_currencies), &currency)?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let current = require_shop(&connection, &user.id, &id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    if current.currency != request.from {
        return Err(stale());
    }

    if !request.prices.is_empty() {
        let config = crate::config::config_for_cluster(&crate::payments::default_cluster()).await?;
        for price in &request.prices {
            crate::payments::ensure_price_above_floor(
                &config,
                &currency,
                valid_price(price.price_lamports)?,
            )?;
        }
    }
    for discount in &request.discounts {
        validate_optional_amount(Some(discount.amount), "discount")?;
    }

    let transaction = connection.transaction().await.map_err(auth::internal)?;
    let written = write(
        &transaction,
        &user.id,
        &id,
        &currency,
        &stored_accepted_currencies(&accepted),
        request,
    )
    .await;
    if let Err(error) = written {
        let _ = transaction.rollback().await;
        return Err(error);
    }
    transaction.commit().await.map_err(auth::internal)?;
    drop(connection);
    super::shop::get(State(state), headers, Path(id)).await
}

async fn write(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
    currency: &str,
    accepted: &str,
    request: ChangeCurrencyRequest,
) -> ApiResult<()> {
    // Checked again here: two requests may both have read the old currency.
    let moved = connection
        .execute(
            "UPDATE shops SET currency = ?1, accepted_currencies = ?2 \
             WHERE id = ?3 AND user_id = ?4 AND currency = ?5",
            (currency, accepted, shop_id, user_id, request.from),
        )
        .await
        .map_err(auth::internal)?;
    if moved == 0 {
        return Err(stale());
    }
    // Read after that write, so nothing can be added in between. An amount left
    // out would keep its number and change its worth, so the request has to name
    // exactly what the shop holds.
    let prices = exactly(
        variants_with_prices(connection, user_id, shop_id).await?,
        request
            .prices
            .into_iter()
            .map(|price| (price.variant_id, price.price_lamports)),
    )?;
    let discounts = exactly(
        discounts_with_amounts(connection, user_id, shop_id).await?,
        request
            .discounts
            .into_iter()
            .map(|discount| (discount.id, discount.amount)),
    )?;
    for (variant_id, price) in prices {
        connection
            .execute(
                "UPDATE product_variants SET price_lamports = ?1 \
                 WHERE id = ?2 AND shop_id = ?3 AND user_id = ?4",
                (price as i64, variant_id, shop_id, user_id),
            )
            .await
            .map_err(auth::internal)?;
    }
    // A product mirrors its default variant's price.
    connection
        .execute(
            "UPDATE products SET price_lamports = COALESCE( \
                (SELECT price_lamports FROM product_variants \
                 WHERE id = products.default_variant_id), price_lamports) \
             WHERE shop_id = ?1 AND user_id = ?2",
            (shop_id, user_id),
        )
        .await
        .map_err(auth::internal)?;
    for (discount_id, amount) in discounts {
        connection
            .execute(
                "UPDATE discount_codes SET \
                    amount_off = CASE kind WHEN 'fixed' THEN ?1 ELSE amount_off END, \
                    max_discount = CASE kind WHEN 'percent' THEN ?1 ELSE max_discount END \
                 WHERE id = ?2 AND shop_id = ?3 AND user_id = ?4",
                (amount as i64, discount_id, shop_id, user_id),
            )
            .await
            .map_err(auth::internal)?;
    }
    Ok(())
}

/// Whether the shop stores any amount in its pricing currency.
pub(super) async fn holds_amounts(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
) -> ApiResult<bool> {
    Ok(!variants_with_prices(connection, user_id, shop_id)
        .await?
        .is_empty()
        || !discounts_with_amounts(connection, user_id, shop_id)
            .await?
            .is_empty())
}

/// The shop's variants with a price of their own.
async fn variants_with_prices(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
) -> ApiResult<Vec<String>> {
    Ok(products_for_shop(connection, user_id, shop_id)
        .await?
        .into_iter()
        .flat_map(|product| product.variants)
        .filter(|variant| variant.price_lamports.is_some())
        .map(|variant| variant.id)
        .collect())
}

/// The shop's codes that hold an amount of money: fixed ones and capped ones.
async fn discounts_with_amounts(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
) -> ApiResult<Vec<String>> {
    let mut rows = connection
        .query(
            "SELECT id FROM discount_codes WHERE shop_id = ?1 AND user_id = ?2 \
             AND (kind = 'fixed' OR max_discount IS NOT NULL)",
            (shop_id, user_id),
        )
        .await
        .map_err(auth::internal)?;
    let mut ids = Vec::new();
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        ids.push(row.get(0).map_err(auth::internal)?);
    }
    Ok(ids)
}

/// Pairs each stored id with its given amount, or refuses when the two lists
/// do not name the same rows.
fn exactly(
    stored: Vec<String>,
    given: impl Iterator<Item = (String, u64)>,
) -> ApiResult<Vec<(String, u64)>> {
    let mut given: HashMap<String, u64> = given.collect();
    let paired = stored
        .into_iter()
        .map(|id| given.remove(&id).map(|amount| (id, amount)))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(stale)?;
    if given.is_empty() {
        Ok(paired)
    } else {
        Err(stale())
    }
}

pub(super) fn stale() -> ApiError {
    ApiError::Conflict(
        "This shop changed since the page was opened. Reload it and try again.".into(),
    )
}
