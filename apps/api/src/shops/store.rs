//! Reads shared by every route: the ownership check and the catalogue.

use std::collections::HashMap;

use crate::auth;
use crate::payments::{bad, ApiResult};

use super::model::{resolve_accepted_currencies, Product, ProductVariant};

/// The product columns every read selects, in the order [`read_product`] reads
/// them. `default_variant_id` sits beside the price it mirrors.
pub(super) const PRODUCT_COLUMNS: &str = "id, shop_id, name, details, category, \
     price_lamports, default_variant_id, created_at, sold_out, image_url, options_enabled, \
     (SELECT COALESCE(AVG(rating), 0.0) FROM product_ratings pr WHERE pr.product_id = products.id), \
     (SELECT COUNT(*) FROM product_ratings pr WHERE pr.product_id = products.id)";

/// One variant row, before its price is resolved against the default.
#[derive(Clone)]
pub(super) struct VariantRow {
    pub(super) id: String,
    pub(super) product_id: String,
    pub(super) name: String,
    pub(super) price_lamports: Option<u64>,
    pub(super) created_at: i64,
}

pub(super) fn read_product(row: &libsql::Row) -> ApiResult<Product> {
    let price: i64 = row.get(5).map_err(auth::internal)?;
    Ok(Product {
        id: row.get(0).map_err(auth::internal)?,
        shop_id: row.get(1).map_err(auth::internal)?,
        name: row.get(2).map_err(auth::internal)?,
        details: row.get(3).map_err(auth::internal)?,
        category: row.get(4).map_err(auth::internal)?,
        price_lamports: u64::try_from(price)
            .map_err(|_| crate::payments::ApiError::Internal("stored price out of range".into()))?,
        variants: Vec::new(),
        default_variant_id: row.get(6).map_err(auth::internal)?,
        created_at_unix: row.get(7).map_err(auth::internal)?,
        sold_out: row.get::<i64>(8).map_err(auth::internal)? != 0,
        image_url: row.get(9).map_err(auth::internal)?,
        options_enabled: row.get::<i64>(10).map_err(auth::internal)? != 0,
        rating_average: {
            let average: f64 = row.get(11).unwrap_or(0.0);
            (average * 100.0).round() / 100.0
        },
        rating_count: row.get::<i64>(12).unwrap_or(0).max(0) as u64,
    })
}

pub(super) fn read_variant_row(row: &libsql::Row) -> ApiResult<VariantRow> {
    let price: Option<i64> = row.get(3).map_err(auth::internal)?;
    Ok(VariantRow {
        id: row.get(0).map_err(auth::internal)?,
        product_id: row.get(1).map_err(auth::internal)?,
        name: row.get(2).map_err(auth::internal)?,
        price_lamports: price
            .map(|price| {
                u64::try_from(price).map_err(|_| {
                    crate::payments::ApiError::Internal("stored variant price out of range".into())
                })
            })
            .transpose()?,
        created_at: row.get(4).map_err(auth::internal)?,
    })
}

/// Gives a product its variants and the price it charges.
///
/// A variant with no price of its own resolves to the default's. The default is
/// the one the product names, or the first created when that name points at a
/// variant that is gone — so a product is never left without one. The product's
/// own price is the default's, which is what the menu and the payment page read.
pub(super) fn attach_variants(product: &mut Product, rows: Vec<VariantRow>) {
    let default_id = product
        .default_variant_id
        .clone()
        .filter(|id| rows.iter().any(|row| &row.id == id))
        .or_else(|| rows.first().map(|row| row.id.clone()));

    let base = default_id
        .as_ref()
        .and_then(|id| rows.iter().find(|row| &row.id == id))
        .and_then(|row| row.price_lamports)
        .unwrap_or(product.price_lamports);

    product.default_variant_id = default_id.clone();
    product.price_lamports = base;
    product.variants = rows
        .into_iter()
        .map(|row| {
            let is_default = default_id.as_deref() == Some(row.id.as_str());
            ProductVariant {
                resolved_price_lamports: row.price_lamports.unwrap_or(base),
                price_lamports: row.price_lamports,
                is_default,
                id: row.id,
                name: row.name,
                created_at_unix: row.created_at,
            }
        })
        .collect();
}

/// Every variant this account keeps, grouped by product. One query serves a
/// whole catalogue, so listing shops stays two round trips.
pub(super) async fn variants_for_user(
    connection: &libsql::Connection,
    user_id: &str,
) -> ApiResult<HashMap<String, Vec<VariantRow>>> {
    let mut rows = connection
        .query(
            "SELECT id, product_id, name, price_lamports, created_at FROM product_variants \
             WHERE user_id = ?1 ORDER BY created_at ASC, rowid ASC",
            [user_id],
        )
        .await
        .map_err(auth::internal)?;
    let mut grouped: HashMap<String, Vec<VariantRow>> = HashMap::new();
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        let variant = read_variant_row(&row)?;
        grouped
            .entry(variant.product_id.clone())
            .or_default()
            .push(variant);
    }
    Ok(grouped)
}

/// One product's variants, oldest first.
pub(super) async fn variants_for_product(
    connection: &libsql::Connection,
    user_id: &str,
    product_id: &str,
) -> ApiResult<Vec<VariantRow>> {
    let mut rows = connection
        .query(
            "SELECT id, product_id, name, price_lamports, created_at FROM product_variants \
             WHERE user_id = ?1 AND product_id = ?2 ORDER BY created_at ASC, rowid ASC",
            (user_id, product_id),
        )
        .await
        .map_err(auth::internal)?;
    let mut variants = Vec::new();
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        variants.push(read_variant_row(&row)?);
    }
    Ok(variants)
}

/// The columns a shop's own settings are read in, beside its catalogue.
pub(super) struct OwnedShop {
    pub(super) name: String,
    pub(super) description: String,
    pub(super) currency: String,
    pub(super) accepted_currencies: Vec<String>,
    pub(super) image_url: String,
    pub(super) theme: String,
    pub(super) accent: String,
    pub(super) font: String,
    pub(super) layout: String,
    pub(super) pattern: String,
    pub(super) color_mode: String,
}

/// Refuses a shop id that is not this account's. Every product route goes
/// through it, so a shop id in a request can never reach another account.
pub(super) async fn require_shop(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
) -> ApiResult<OwnedShop> {
    let mut rows = connection
        .query(
            "SELECT name, description, currency, image_url, theme, accent, font, layout, \
             accepted_currencies, pattern, color_mode FROM shops WHERE id = ?1 AND user_id = ?2",
            (shop_id, user_id),
        )
        .await
        .map_err(auth::internal)?;
    match rows.next().await.map_err(auth::internal)? {
        Some(row) => {
            let currency: String = row.get(2).map_err(auth::internal)?;
            let stored_currencies: String = row.get(8).map_err(auth::internal)?;
            Ok(OwnedShop {
                name: row.get(0).map_err(auth::internal)?,
                description: row.get(1).map_err(auth::internal)?,
                accepted_currencies: resolve_accepted_currencies(&stored_currencies, &currency),
                currency,
                image_url: row.get(3).map_err(auth::internal)?,
                theme: row.get(4).map_err(auth::internal)?,
                accent: row.get(5).map_err(auth::internal)?,
                font: row.get(6).map_err(auth::internal)?,
                layout: row.get(7).map_err(auth::internal)?,
                pattern: row.get(9).map_err(auth::internal)?,
                color_mode: row.get(10).map_err(auth::internal)?,
            })
        }
        None => Err(bad("That shop no longer exists.")),
    }
}

/// The same ownership check for the routes outside this module that are handed
/// a shop id — an invoice made on a shop's page, and that shop's payments. An
/// empty or blank id is no shop, and passes as `None`.
pub async fn require_own_shop(
    db: &libsql::Database,
    user_id: &str,
    shop_id: Option<&str>,
) -> ApiResult<Option<String>> {
    let Some(shop_id) = shop_id.map(str::trim).filter(|id| !id.is_empty()) else {
        return Ok(None);
    };
    let connection = db.connect().map_err(auth::internal)?;
    require_shop(&connection, user_id, shop_id).await?;
    Ok(Some(shop_id.to_string()))
}

pub(super) async fn products_for_shop(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
) -> ApiResult<Vec<Product>> {
    // Oldest first: a catalogue that keeps its order reads like a menu.
    let mut rows = connection
        .query(
            &format!(
                "SELECT {PRODUCT_COLUMNS} FROM products \
                 WHERE user_id = ?1 AND shop_id = ?2 ORDER BY created_at ASC, rowid ASC"
            ),
            (user_id, shop_id),
        )
        .await
        .map_err(auth::internal)?;

    let mut products = Vec::new();
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        products.push(read_product(&row)?);
    }

    let variants = variants_for_user(connection, user_id).await?;
    for product in &mut products {
        let rows = variants.get(&product.id).cloned().unwrap_or_default();
        attach_variants(product, rows);
    }
    Ok(products)
}

/// One product of this account's shop, with its variants.
pub(super) async fn product_in_shop(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
    product_id: &str,
) -> ApiResult<Product> {
    let mut rows = connection
        .query(
            &format!(
                "SELECT {PRODUCT_COLUMNS} FROM products \
                 WHERE id = ?1 AND shop_id = ?2 AND user_id = ?3"
            ),
            (product_id, shop_id, user_id),
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Err(bad("That product no longer exists."));
    };
    let mut product = read_product(&row)?;
    let variants = variants_for_product(connection, user_id, product_id).await?;
    attach_variants(&mut product, variants);
    Ok(product)
}

/// Makes `products.price_lamports` the default variant's price again.
///
/// The column is a mirror, so a read that never joins variants — an older
/// client, the menu — still prices the product correctly. Variant writes go
/// through here; a failure to mirror leaves the variant right, which is the
/// side that matters.
pub(super) async fn sync_default_price(
    connection: &libsql::Connection,
    user_id: &str,
    shop_id: &str,
    product_id: &str,
) -> ApiResult<()> {
    let product = product_in_shop(connection, user_id, shop_id, product_id).await?;
    connection
        .execute(
            "UPDATE products SET price_lamports = ?1 WHERE id = ?2 AND user_id = ?3",
            (
                i64::try_from(product.price_lamports)
                    .map_err(|_| bad("That price is too large."))?,
                product_id.to_string(),
                user_id.to_string(),
            ),
        )
        .await
        .map_err(auth::internal)?;
    Ok(())
}
