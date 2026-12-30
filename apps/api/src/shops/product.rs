//! The `/api/shops/{id}/products` routes: one shop's catalogue, and the
//! variants each product is sold in.
//!
//! A product always has at least one variant, and one of them is the default —
//! the first created, until the seller picks another. The default's price is
//! what the product costs; a variant with no price of its own follows it. The
//! payment page lists every variant as a choice, priced at what it resolves to,
//! so a receipt line is always a concrete variant at a concrete price.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;

use crate::auth;
use crate::payments::{bad, ApiResult};

use super::category::remember_category;
use super::model::{
    Product, SaveProductRequest, SaveVariantRequest, DEFAULT_VARIANT_NAME, MAX_PRODUCTS,
    MAX_PRODUCT_CATEGORY_LEN, MAX_PRODUCT_DETAILS_LEN, MAX_PRODUCT_NAME_LEN, MAX_VARIANTS,
    MAX_VARIANT_NAME_LEN,
};
use super::store::{
    product_in_shop, require_shop, sync_default_price, variants_for_product, VariantRow,
};
use super::validate::{optional_text, required_text, valid_image_url, valid_price};

/// A shop has no cluster of its own, so its prices are judged against the
/// deployment's cluster. The invoice checks every option again against the
/// cluster the buyer pays on.
async fn ensure_shop_price(currency: &str, amount: u64) -> ApiResult<()> {
    let cluster = crate::payments::default_cluster();
    crate::payments::ensure_price_above_floor_for_cluster(&cluster, currency, amount).await
}

/// Adds a product to one shop, up to the catalogue limit. Its first variant is
/// created with it: the price the seller typed, under the name everything else
/// inherits from.
pub async fn create_product(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Json(request): Json<SaveProductRequest>,
) -> ApiResult<Json<Product>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let name = required_text(&request.name, MAX_PRODUCT_NAME_LEN, "The product name")?;
    let details = optional_text(
        &request.details,
        MAX_PRODUCT_DETAILS_LEN,
        "The product details",
    )?;
    let category = optional_text(
        &request.category,
        MAX_PRODUCT_CATEGORY_LEN,
        "The product category",
    )?;
    let Some(price) = request.price_lamports else {
        return Err(bad("A product needs a price."));
    };
    let price_lamports = valid_price(price)?;
    // No link is no picture: the menu draws the product's initials instead.
    let image_url = match request.image_url.as_deref() {
        Some(raw) => valid_image_url(raw, "The image link")?,
        None => String::new(),
    };
    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = require_shop(&connection, &user.id, &shop_id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    ensure_shop_price(&shop.currency, price_lamports).await?;
    remember_category(&state.db, &user.id, &shop_id, &category).await?;

    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM products WHERE user_id = ?1 AND shop_id = ?2",
            (user.id.clone(), shop_id.clone()),
        )
        .await
        .map_err(auth::internal)?;
    let count: i64 = match rows.next().await.map_err(auth::internal)? {
        Some(row) => row.get(0).map_err(auth::internal)?,
        None => 0,
    };
    drop(rows);
    if count >= MAX_PRODUCTS as i64 {
        return Err(bad(format!(
            "This shop already has the maximum of {MAX_PRODUCTS} products."
        )));
    }

    let id = auth::random_id();
    let created_at = auth::unix_now();
    let sold_out = request.sold_out.unwrap_or(false);
    let options_enabled = request.options_enabled.unwrap_or(false);
    connection
        .execute(
            "INSERT INTO products \
                (id, user_id, shop_id, name, details, category, price_lamports, \
                 sold_out, created_at, image_url, options_enabled) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            (
                id.clone(),
                user.id.clone(),
                shop_id.clone(),
                name,
                details,
                category,
                i64::try_from(price_lamports).map_err(|_| bad("That price is too large."))?,
                if sold_out { 1i64 } else { 0i64 },
                created_at,
                image_url,
                if options_enabled { 1i64 } else { 0i64 },
            ),
        )
        .await
        .map_err(auth::internal)?;

    let variant_id = auth::random_id();
    connection
        .execute(
            "INSERT INTO product_variants \
                (id, user_id, shop_id, product_id, name, price_lamports, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                variant_id.clone(),
                user.id.clone(),
                shop_id.clone(),
                id.clone(),
                DEFAULT_VARIANT_NAME,
                i64::try_from(price_lamports).map_err(|_| bad("That price is too large."))?,
                created_at,
            ),
        )
        .await
        .map_err(auth::internal)?;
    connection
        .execute(
            "UPDATE products SET default_variant_id = ?1 WHERE id = ?2 AND user_id = ?3",
            (variant_id, id.clone(), user.id.clone()),
        )
        .await
        .map_err(auth::internal)?;

    crate::progress::product_added(&state.db, &user.id, &shop_id, &id, created_at).await;

    Ok(Json(
        product_in_shop(&connection, &user.id, &shop_id, &id).await?,
    ))
}

/// Opens one product with its variants — what the product page edits.
pub async fn get_product(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, product_id)): Path<(String, String)>,
) -> ApiResult<Json<Product>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    require_shop(&connection, &user.id, &shop_id).await?;
    Ok(Json(
        product_in_shop(&connection, &user.id, &shop_id, &product_id).await?,
    ))
}

/// Edits one product of one shop: its text, and optionally its price.
///
/// The price given is the default variant's; a variant that follows the default
/// picks it up on its own, and one with its own price keeps it. A shop's
/// currency change moves every price it can see through the same rate — the
/// default here, and the variants with their own price through their routes.
pub async fn update_product(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, product_id)): Path<(String, String)>,
    Json(request): Json<SaveProductRequest>,
) -> ApiResult<Json<Product>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let name = required_text(&request.name, MAX_PRODUCT_NAME_LEN, "The product name")?;
    let details = optional_text(
        &request.details,
        MAX_PRODUCT_DETAILS_LEN,
        "The product details",
    )?;
    let category = optional_text(
        &request.category,
        MAX_PRODUCT_CATEGORY_LEN,
        "The product category",
    )?;
    let price_lamports = request.price_lamports.map(valid_price).transpose()?;
    // Left out keeps the picture the product has; an empty link takes it away.
    let image_url = request
        .image_url
        .as_deref()
        .map(|raw| valid_image_url(raw, "The image link"))
        .transpose()?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = require_shop(&connection, &user.id, &shop_id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    if let Some(price_lamports) = price_lamports {
        ensure_shop_price(&shop.currency, price_lamports).await?;
    }
    remember_category(&state.db, &user.id, &shop_id, &category).await?;

    let before = product_in_shop(&connection, &user.id, &shop_id, &product_id).await?;

    let sold_out_value: Option<i64> = request.sold_out.map(|value| if value { 1 } else { 0 });
    let options_value = request
        .options_enabled
        .map(|value| if value { 1 } else { 0 });
    let updated = connection
        .execute(
            "UPDATE products SET name = ?1, details = ?2, category = ?3, \
             sold_out = COALESCE(?7, sold_out), image_url = COALESCE(?8, image_url), \
             options_enabled = COALESCE(?9, options_enabled) \
             WHERE id = ?4 AND shop_id = ?5 AND user_id = ?6",
            (
                name,
                details,
                category,
                product_id.clone(),
                shop_id.clone(),
                user.id.clone(),
                sold_out_value,
                image_url,
                options_value,
            ),
        )
        .await
        .map_err(auth::internal)?;
    if updated == 0 {
        return Err(bad("That product no longer exists."));
    }

    if let Some(price_lamports) = price_lamports {
        move_prices(&connection, &user.id, &shop_id, &before, price_lamports).await?;
    }
    // Turning options off keeps the default variant and removes the rest, so
    // the menu and the cart see a single item again.
    if request.options_enabled == Some(false) {
        if let Some(default) = before.variants.iter().find(|variant| variant.is_default) {
            connection
                .execute(
                    "DELETE FROM product_variants \
                     WHERE user_id = ?1 AND product_id = ?2 AND id != ?3",
                    (user.id.clone(), product_id.clone(), default.id.clone()),
                )
                .await
                .map_err(auth::internal)?;
            sync_default_price(&connection, &user.id, &shop_id, &product_id).await?;
        }
    }

    Ok(Json(
        product_in_shop(&connection, &user.id, &shop_id, &product_id).await?,
    ))
}

/// Points the default variant at a new price. A variant following the default
/// needs nothing: it resolves to the new price on its own.
async fn move_prices(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
    product: &Product,
    price_lamports: u64,
) -> ApiResult<()> {
    let Some(default) = product.variants.iter().find(|variant| variant.is_default) else {
        // A product with no variant cannot exist after the migration, but a row
        // written by hand could be: give it one rather than losing the price.
        let id = auth::random_id();
        connection
            .execute(
                "INSERT INTO product_variants \
                    (id, user_id, shop_id, product_id, name, price_lamports, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (
                    id.clone(),
                    user_id.to_string(),
                    shop_id.to_string(),
                    product.id.clone(),
                    DEFAULT_VARIANT_NAME,
                    i64::try_from(price_lamports).map_err(|_| bad("That price is too large."))?,
                    auth::unix_now(),
                ),
            )
            .await
            .map_err(auth::internal)?;
        connection
            .execute(
                "UPDATE products SET default_variant_id = ?1, price_lamports = ?2 \
                 WHERE id = ?3 AND user_id = ?4",
                (
                    id,
                    i64::try_from(price_lamports).map_err(|_| bad("That price is too large."))?,
                    product.id.clone(),
                    user_id.to_string(),
                ),
            )
            .await
            .map_err(auth::internal)?;
        return Ok(());
    };

    connection
        .execute(
            "UPDATE product_variants SET price_lamports = ?1 \
             WHERE id = ?2 AND user_id = ?3 AND product_id = ?4",
            (
                i64::try_from(price_lamports).map_err(|_| bad("That price is too large."))?,
                default.id.clone(),
                user_id.to_string(),
                product.id.clone(),
            ),
        )
        .await
        .map_err(auth::internal)?;

    sync_default_price(connection, user_id, shop_id, &product.id).await
}

/// Removes a product. Invoices already created keep their receipt: it lives in
/// the buyer's code, not in this table.
pub async fn delete_product(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, product_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    require_shop(&connection, &user.id, &shop_id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let deleted = connection
        .execute(
            "DELETE FROM products WHERE id = ?1 AND shop_id = ?2 AND user_id = ?3",
            (product_id.clone(), shop_id, user.id.clone()),
        )
        .await
        .map_err(auth::internal)?;
    if deleted == 0 {
        return Err(bad("That product no longer exists."));
    }
    connection
        .execute(
            "DELETE FROM product_variants WHERE product_id = ?1 AND user_id = ?2",
            (product_id, user.id),
        )
        .await
        .map_err(auth::internal)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// Adds a variant — a size, a colour, an extra — with a price of its own or none
/// at all, in which case it follows the default. The first variant of a product
/// becomes its default, so it always carries a price.
pub async fn create_variant(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, product_id)): Path<(String, String)>,
    Json(request): Json<SaveVariantRequest>,
) -> ApiResult<Json<Product>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let name = required_text(&request.name, MAX_VARIANT_NAME_LEN, "The variant name")?;
    let price = request.price_lamports.map(valid_price).transpose()?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = require_shop(&connection, &user.id, &shop_id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let product = product_in_shop(&connection, &user.id, &shop_id, &product_id).await?;

    if product.variants.len() >= MAX_VARIANTS {
        return Err(bad(format!(
            "A product can have at most {MAX_VARIANTS} variants."
        )));
    }
    if product.variants.is_empty() && price.is_none() {
        return Err(bad(
            "The first variant needs a price: every other variant inherits it.",
        ));
    }
    if let Some(price) = price {
        ensure_shop_price(&shop.currency, price).await?;
    }

    let id = auth::random_id();
    connection
        .execute(
            "INSERT INTO product_variants \
                (id, user_id, shop_id, product_id, name, price_lamports, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                id.clone(),
                user.id.clone(),
                shop_id.clone(),
                product_id.clone(),
                name,
                price
                    .map(|price| i64::try_from(price).map_err(|_| bad("That price is too large.")))
                    .transpose()?,
                auth::unix_now(),
            ),
        )
        .await
        .map_err(auth::internal)?;

    if product.variants.is_empty() {
        connection
            .execute(
                "UPDATE products SET default_variant_id = ?1 WHERE id = ?2 AND user_id = ?3",
                (id, product_id.clone(), user.id.clone()),
            )
            .await
            .map_err(auth::internal)?;
    }
    // Adding an option means the product is sold in options.
    connection
        .execute(
            "UPDATE products SET options_enabled = 1 WHERE id = ?1 AND user_id = ?2",
            (product_id.clone(), user.id.clone()),
        )
        .await
        .map_err(auth::internal)?;
    sync_default_price(&connection, &user.id, &shop_id, &product_id).await?;

    Ok(Json(
        product_in_shop(&connection, &user.id, &shop_id, &product_id).await?,
    ))
}

/// Edits a variant's name and price. An empty price makes it follow the default
/// again; the default itself cannot be emptied, because it is the price the
/// others follow.
pub async fn update_variant(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, product_id, variant_id)): Path<(String, String, String)>,
    Json(request): Json<SaveVariantRequest>,
) -> ApiResult<Json<Product>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let name = required_text(&request.name, MAX_VARIANT_NAME_LEN, "The variant name")?;
    let price = request.price_lamports.map(valid_price).transpose()?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = require_shop(&connection, &user.id, &shop_id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let product = product_in_shop(&connection, &user.id, &shop_id, &product_id).await?;
    let target = product
        .variants
        .iter()
        .find(|variant| variant.id == variant_id)
        .ok_or_else(|| bad("That variant no longer exists."))?;
    if target.is_default && price.is_none() {
        return Err(bad(
            "The default variant needs its own price: every other variant follows it.",
        ));
    }
    if let Some(price) = price {
        ensure_shop_price(&shop.currency, price).await?;
    }

    let updated = connection
        .execute(
            "UPDATE product_variants SET name = ?1, price_lamports = ?2 \
             WHERE id = ?3 AND product_id = ?4 AND user_id = ?5",
            (
                name,
                price
                    .map(|price| i64::try_from(price).map_err(|_| bad("That price is too large.")))
                    .transpose()?,
                variant_id,
                product_id.clone(),
                user.id.clone(),
            ),
        )
        .await
        .map_err(auth::internal)?;
    if updated == 0 {
        return Err(bad("That variant no longer exists."));
    }
    sync_default_price(&connection, &user.id, &shop_id, &product_id).await?;

    Ok(Json(
        product_in_shop(&connection, &user.id, &shop_id, &product_id).await?,
    ))
}

/// Removes a variant. A product keeps at least one; deleting the default makes
/// the earliest remaining variant the default, and its price the product's.
pub async fn delete_variant(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, product_id, variant_id)): Path<(String, String, String)>,
) -> ApiResult<Json<Product>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    require_shop(&connection, &user.id, &shop_id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let product = product_in_shop(&connection, &user.id, &shop_id, &product_id).await?;
    let target = product
        .variants
        .iter()
        .find(|variant| variant.id == variant_id)
        .ok_or_else(|| bad("That variant no longer exists."))?;
    if product.variants.len() <= 1 {
        return Err(bad("A product needs at least one variant."));
    }

    connection
        .execute(
            "DELETE FROM product_variants WHERE id = ?1 AND product_id = ?2 AND user_id = ?3",
            (variant_id.clone(), product_id.clone(), user.id.clone()),
        )
        .await
        .map_err(auth::internal)?;

    if target.is_default {
        let remaining = variants_for_product(&connection, &user.id, &product_id).await?;
        promote_next(
            &connection,
            &user.id,
            &product_id,
            remaining.into_iter().next(),
        )
        .await?;
    }
    sync_default_price(&connection, &user.id, &shop_id, &product_id).await?;

    Ok(Json(
        product_in_shop(&connection, &user.id, &shop_id, &product_id).await?,
    ))
}

/// Makes one variant the default: the price every variant without one follows,
/// and the price the menu shows.
pub async fn set_default_variant(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path((shop_id, product_id, variant_id)): Path<(String, String, String)>,
) -> ApiResult<Json<Product>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    require_shop(&connection, &user.id, &shop_id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let product = product_in_shop(&connection, &user.id, &shop_id, &product_id).await?;
    let target = product
        .variants
        .iter()
        .find(|variant| variant.id == variant_id)
        .ok_or_else(|| bad("That variant no longer exists."))?;
    if target.price_lamports.is_none() {
        return Err(bad(
            "Give this variant its own price before making it the default.",
        ));
    }

    promote_next(
        &connection,
        &user.id,
        &product_id,
        Some(VariantRow {
            id: target.id.clone(),
            product_id: product_id.clone(),
            name: target.name.clone(),
            price_lamports: target.price_lamports,
            created_at: target.created_at_unix,
        }),
    )
    .await?;
    sync_default_price(&connection, &user.id, &shop_id, &product_id).await?;

    Ok(Json(
        product_in_shop(&connection, &user.id, &shop_id, &product_id).await?,
    ))
}

/// Writes `variant` as the product's default, if there is one.
async fn promote_next(
    connection: &libsql::Connection,
    user_id: &str,
    product_id: &str,
    variant: Option<VariantRow>,
) -> ApiResult<()> {
    let Some(variant) = variant else {
        return Ok(());
    };
    connection
        .execute(
            "UPDATE products SET default_variant_id = ?1 WHERE id = ?2 AND user_id = ?3",
            (variant.id, product_id.to_string(), user_id.to_string()),
        )
        .await
        .map_err(auth::internal)?;
    Ok(())
}
