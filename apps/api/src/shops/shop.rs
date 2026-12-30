//! The `/api/shops` and `/api/shops/{id}` routes: the shops themselves.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::Json;
use std::collections::HashMap;

use crate::auth;
use crate::payments::{bad, ApiResult};

use super::model::{
    resolve_accepted_currencies, stored_accepted_currencies, Product, SaveShopAppearanceRequest,
    SaveShopRequest, Shop, ShopWithProducts, DEFAULT_SHOP_ACCENT, DEFAULT_SHOP_COLOR_MODE,
    DEFAULT_SHOP_FONT, DEFAULT_SHOP_LAYOUT, DEFAULT_SHOP_PATTERN, DEFAULT_SHOP_THEME, MAX_SHOPS,
    MAX_SHOP_DESCRIPTION_LEN, MAX_SHOP_NAME_LEN,
};
use super::rating::rating_summary;
use super::store::{
    attach_variants, products_for_shop, read_product, require_shop, variants_for_user,
    PRODUCT_COLUMNS,
};
use super::validate::{
    optional_text, required_text, valid_accepted_currencies, valid_image_url, valid_shop_accent,
    valid_shop_color_mode, valid_shop_currency, valid_shop_font, valid_shop_layout,
    valid_shop_pattern, valid_shop_theme,
};

/// Every shop the signed-in account keeps, each with its catalogue. One read
/// serves both screens: the profile lists them, the payment page prices from
/// them.
pub async fn list(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<ShopWithProducts>>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;

    let mut rows = connection
        .query(
            "SELECT id, name, description, currency, image_url, theme, accent, font, layout, \
             accepted_currencies, pattern, color_mode FROM shops WHERE user_id = ?1 \
             ORDER BY created_at ASC, rowid ASC",
            [user.id.clone()],
        )
        .await
        .map_err(auth::internal)?;

    let mut shops: Vec<ShopWithProducts> = Vec::new();
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        let currency: String = row.get(3).map_err(auth::internal)?;
        let stored_currencies: String = row.get(9).map_err(auth::internal)?;
        shops.push(ShopWithProducts {
            id: row.get(0).map_err(auth::internal)?,
            name: row.get(1).map_err(auth::internal)?,
            description: row.get(2).map_err(auth::internal)?,
            accepted_currencies: resolve_accepted_currencies(&stored_currencies, &currency),
            currency,
            image_url: row.get(4).map_err(auth::internal)?,
            theme: row.get(5).map_err(auth::internal)?,
            accent: row.get(6).map_err(auth::internal)?,
            font: row.get(7).map_err(auth::internal)?,
            layout: row.get(8).map_err(auth::internal)?,
            pattern: row.get(10).map_err(auth::internal)?,
            color_mode: row.get(11).map_err(auth::internal)?,
            rating_average: 0.0,
            rating_count: 0,
            products: Vec::new(),
        });
    }
    // One read per shop, after the shop cursor is closed.
    for shop in &mut shops {
        let (rating_average, rating_count) = rating_summary(&connection, &shop.id).await?;
        shop.rating_average = rating_average;
        shop.rating_count = rating_count;
    }

    // One query for every product and one for their variants, grouped in
    // memory: a seller has a handful of shops, and this keeps the round trips
    // to three.
    if !shops.is_empty() {
        let mut rows = connection
            .query(
                &format!(
                    "SELECT {PRODUCT_COLUMNS} FROM products \
                     WHERE user_id = ?1 ORDER BY created_at ASC, rowid ASC"
                ),
                [user.id.clone()],
            )
            .await
            .map_err(auth::internal)?;
        let mut by_shop: HashMap<String, Vec<Product>> = HashMap::new();
        while let Some(row) = rows.next().await.map_err(auth::internal)? {
            let product = read_product(&row)?;
            by_shop
                .entry(product.shop_id.clone())
                .or_default()
                .push(product);
        }
        let mut variants = variants_for_user(&connection, &user.id).await?;
        for shop in &mut shops {
            let mut products = by_shop.remove(&shop.id).unwrap_or_default();
            for product in &mut products {
                let rows = variants.remove(&product.id).unwrap_or_default();
                attach_variants(product, rows);
            }
            shop.products = products;
        }
    }

    Ok(Json(shops))
}

/// Opens one shop with its catalogue — what the shop's own page renders.
pub async fn get(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<ShopWithProducts>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = require_shop(&connection, &user.id, &id).await?;
    let products = products_for_shop(&connection, &user.id, &id).await?;
    let (rating_average, rating_count) = rating_summary(&connection, &id).await?;
    Ok(Json(ShopWithProducts {
        id,
        name: shop.name,
        description: shop.description,
        currency: shop.currency,
        accepted_currencies: shop.accepted_currencies,
        image_url: shop.image_url,
        theme: shop.theme,
        accent: shop.accent,
        font: shop.font,
        layout: shop.layout,
        pattern: shop.pattern,
        color_mode: shop.color_mode,
        rating_average,
        rating_count,
        products,
    }))
}

/// Creates a shop. Several per account are allowed; the profile lists them.
pub async fn create(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Json(request): Json<SaveShopRequest>,
) -> ApiResult<Json<Shop>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let name = required_text(&request.name, MAX_SHOP_NAME_LEN, "The shop name")?;
    let description = optional_text(
        &request.description,
        MAX_SHOP_DESCRIPTION_LEN,
        "The shop description",
    )?;
    let currency = valid_shop_currency(request.currency.as_deref())?;
    let accepted_currencies =
        valid_accepted_currencies(request.accepted_currencies.as_deref(), &currency)?;
    let image_url = match request.image_url.as_deref() {
        Some(raw) => valid_image_url(raw, "The image link")?,
        None => String::new(),
    };
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let connection = state.db.connect().map_err(auth::internal)?;

    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM shops WHERE user_id = ?1",
            [user.id.clone()],
        )
        .await
        .map_err(auth::internal)?;
    let count: i64 = match rows.next().await.map_err(auth::internal)? {
        Some(row) => row.get(0).map_err(auth::internal)?,
        None => 0,
    };
    drop(rows);
    if count >= MAX_SHOPS as i64 {
        return Err(bad(format!(
            "You already keep the maximum of {MAX_SHOPS} shops."
        )));
    }

    let id = auth::random_id();
    let theme = DEFAULT_SHOP_THEME.to_string();
    let accent = DEFAULT_SHOP_ACCENT.to_string();
    let font = DEFAULT_SHOP_FONT.to_string();
    let layout = DEFAULT_SHOP_LAYOUT.to_string();
    let pattern = DEFAULT_SHOP_PATTERN.to_string();
    let color_mode = DEFAULT_SHOP_COLOR_MODE.to_string();
    let created_at = auth::unix_now();
    connection
        .execute(
            "INSERT INTO shops \
                (id, user_id, name, description, currency, accepted_currencies, image_url, \
                 theme, accent, font, layout, pattern, color_mode, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            (
                id.clone(),
                user.id.clone(),
                name.clone(),
                description.clone(),
                currency.clone(),
                stored_accepted_currencies(&accepted_currencies),
                image_url.clone(),
                theme.clone(),
                accent.clone(),
                font.clone(),
                layout.clone(),
                pattern.clone(),
                color_mode.clone(),
                created_at,
            ),
        )
        .await
        .map_err(auth::internal)?;

    crate::progress::shop_created(&state.db, &user.id, &id, created_at).await;

    Ok(Json(Shop {
        id,
        name,
        description,
        currency,
        accepted_currencies,
        image_url,
        theme,
        accent,
        font,
        layout,
        pattern,
        color_mode,
    }))
}

/// Renames a shop or rewrites its description. Ownership is checked first.
pub async fn update(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<SaveShopRequest>,
) -> ApiResult<Json<Shop>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let name = required_text(&request.name, MAX_SHOP_NAME_LEN, "The shop name")?;
    let description = optional_text(
        &request.description,
        MAX_SHOP_DESCRIPTION_LEN,
        "The shop description",
    )?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let current = require_shop(&connection, &user.id, &id).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let currency = match request.currency.as_deref() {
        Some(raw) => valid_shop_currency(Some(raw))?,
        None => current.currency.clone(),
    };
    // Amounts are stored in the shop's currency, so changing only its name
    // would reprice the menu. A page left open across a currency change sends
    // the old one here with a rename.
    if currency != current.currency
        && super::currency::holds_amounts(&connection, &user.id, &id).await?
    {
        return Err(super::currency::stale());
    }
    // A rename leaves the accepted currencies alone, except that a changed
    // pricing currency is always accepted so the listed price can be paid.
    let accepted_currencies = match request.accepted_currencies.as_deref() {
        Some(list) => valid_accepted_currencies(Some(list), &currency)?,
        None => {
            let mut kept = current.accepted_currencies.clone();
            if !kept.iter().any(|item| item == &currency) {
                kept.insert(0, currency.clone());
            }
            kept
        }
    };
    // A client that only renames the shop says nothing about its picture, so
    // the one it has is kept; an empty link takes it away.
    let image_url = match request.image_url.as_deref() {
        Some(raw) => valid_image_url(raw, "The image link")?,
        None => current.image_url,
    };

    let saved = connection
        .execute(
            "UPDATE shops SET name = ?1, description = ?2, currency = ?3, \
             accepted_currencies = ?4, image_url = ?5 WHERE id = ?6 AND user_id = ?7 \
             AND currency = ?8",
            (
                name.clone(),
                description.clone(),
                currency.clone(),
                stored_accepted_currencies(&accepted_currencies),
                image_url.clone(),
                id.clone(),
                user.id,
                current.currency,
            ),
        )
        .await
        .map_err(auth::internal)?;
    // The currency moved after it was read above.
    if saved == 0 {
        return Err(super::currency::stale());
    }

    Ok(Json(Shop {
        id,
        name,
        description,
        currency,
        accepted_currencies,
        image_url,
        theme: current.theme,
        accent: current.accent,
        font: current.font,
        layout: current.layout,
        pattern: current.pattern,
        color_mode: current.color_mode,
    }))
}

/// Changes the customer page's look: its surface style, accent colour, typeface,
/// menu layout and header pattern. Omitted fields keep what the shop has, and
/// every field is checked against a closed set or a hex colour before it is
/// written, so a stored value is always safe to style a page with.
pub async fn update_appearance(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<SaveShopAppearanceRequest>,
) -> ApiResult<Json<Shop>> {
    let user = auth::require_user(&state.db, &headers).await?;
    crate::subscription::require_shop_access(&state, &user.id).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let current = require_shop(&connection, &user.id, &id).await?;

    let before = [
        &current.theme,
        &current.accent,
        &current.font,
        &current.layout,
        &current.pattern,
        &current.color_mode,
    ]
    .map(String::clone);

    let theme = match request.theme.as_deref() {
        Some(raw) => valid_shop_theme(raw)?,
        None => current.theme,
    };
    let accent = match request.accent.as_deref() {
        Some(raw) => valid_shop_accent(raw)?,
        None => current.accent,
    };
    let font = match request.font.as_deref() {
        Some(raw) => valid_shop_font(raw)?,
        None => current.font,
    };
    let layout = match request.layout.as_deref() {
        Some(raw) => valid_shop_layout(raw)?,
        None => current.layout,
    };
    let pattern = match request.pattern.as_deref() {
        Some(raw) => valid_shop_pattern(raw)?,
        None => current.pattern,
    };
    let color_mode = match request.color_mode.as_deref() {
        Some(raw) => valid_shop_color_mode(raw)?,
        None => current.color_mode,
    };

    connection
        .execute(
            "UPDATE shops SET theme = ?1, accent = ?2, font = ?3, layout = ?4, pattern = ?5, \
             color_mode = ?6 WHERE id = ?7 AND user_id = ?8",
            (
                theme.clone(),
                accent.clone(),
                font.clone(),
                layout.clone(),
                pattern.clone(),
                color_mode.clone(),
                id.clone(),
                user.id.clone(),
            ),
        )
        .await
        .map_err(auth::internal)?;

    // Saving the same look again is not a change.
    if before.each_ref() != [&theme, &accent, &font, &layout, &pattern, &color_mode] {
        crate::progress::shop_designed(&state.db, &user.id).await;
    }

    Ok(Json(Shop {
        id,
        name: current.name,
        description: current.description,
        currency: current.currency,
        accepted_currencies: current.accepted_currencies,
        image_url: current.image_url,
        theme,
        accent,
        font,
        layout,
        pattern,
        color_mode,
    }))
}
