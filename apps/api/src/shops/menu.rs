//! The customer's side of a shop: its menu, and the invoice a buyer prices for
//! themselves from it.
//!
//! Both are unauthenticated on purpose. A buyer who scans the shop's code has no
//! account here, and nothing about the shop's money may be decided by their
//! request: the menu is read from the seller's rows, and the invoice's lines are
//! looked up by variant id and priced from those rows too. The request carries
//! only *what* was picked — never what it costs.
//!
//! The invoice is filed under the shop and the account that owns it, exactly as
//! the seller's own payment page files one, so a buyer's payment appears in the
//! shop's history like any other.

use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::Json;
use serde::Deserialize;

use crate::auth;
use crate::payments::{
    bad, ApiError, ApiResult, CreateOption, CreatePaymentRequest, PaymentItem, MAX_DESCRIPTION_LEN,
    MAX_ITEMS, MAX_ITEM_NAME_LEN, MAX_ITEM_QUANTITY, MAX_MEMO_LEN, MAX_NAME_LEN, SOL_CURRENCY,
};

use super::model::{ProductVariant, ShopWithProducts};
use super::store::products_for_shop;

/// The shop's menu, as anyone with its code may see it — no names of buyers, no
/// codes, and nothing about the account beyond what the menu is priced in.
pub async fn menu(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<ShopWithProducts>> {
    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = read_shop(&connection, &id).await?;
    let products = products_for_shop(&connection, &shop.owner, &id).await?;
    Ok(Json(ShopWithProducts {
        id,
        name: shop.name,
        description: shop.description,
        currency: shop.currency,
        image_url: shop.image_url,
        products,
    }))
}

#[derive(Debug, Deserialize)]
pub struct ShopInvoiceRequest {
    /// The variants the buyer picked, with how many of each.
    pub items: Vec<ShopInvoiceItem>,
    pub cluster: String,
    #[serde(default)]
    pub endpoint: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ShopInvoiceItem {
    pub variant_id: String,
    pub quantity: u32,
}

/// The invoice a buyer built from the menu, recorded and ready to scan.
///
/// The price is the sum of the variants' own prices, read from the shop's rows;
/// a variant id from another shop resolves to nothing and is refused, so a
/// request cannot price one shop's goods at another's — or at a number it made
/// up.
pub async fn invoice(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
    Json(request): Json<ShopInvoiceRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.items.is_empty() {
        return Err(bad("Choose at least one item to pay for."));
    }
    if request.items.len() > MAX_ITEMS {
        return Err(bad(format!(
            "A payment can list at most {MAX_ITEMS} different items."
        )));
    }

    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = read_shop(&connection, &id).await?;
    let Some(seller) = shop.seller.clone() else {
        return Err(bad(
            "This shop cannot take payments yet: its owner has not linked a wallet.",
        ));
    };
    let products = products_for_shop(&connection, &shop.owner, &id).await?;

    // Every variant the shop sells, by id, with whether its product is sold
    // out. A sold-out variant still resolves, so the request gets its own
    // message instead of the generic one.
    let mut offered: HashMap<String, (String, u64, bool)> = HashMap::new();
    for product in &products {
        for variant in &product.variants {
            offered.insert(
                variant.id.clone(),
                (
                    line_name(product, variant),
                    variant.resolved_price_lamports,
                    product.sold_out,
                ),
            );
        }
    }

    let mut items = Vec::with_capacity(request.items.len());
    let mut total: u128 = 0;
    for chosen in &request.items {
        let Some((name, price, sold_out)) = offered.get(&chosen.variant_id) else {
            return Err(bad("One of the items is no longer on this shop's menu."));
        };
        if *sold_out {
            return Err(bad("One of the items just sold out."));
        }
        if chosen.quantity == 0 || chosen.quantity > MAX_ITEM_QUANTITY {
            return Err(bad(format!(
                "A line can be for 1 to {MAX_ITEM_QUANTITY} of an item."
            )));
        }
        total += u128::from(*price) * u128::from(chosen.quantity);
        items.push(PaymentItem {
            name: name.clone(),
            quantity: chosen.quantity,
            amount_lamports: *price,
        });
    }
    let Ok(total) = u64::try_from(total) else {
        return Err(bad("That order is too large to charge in one payment."));
    };

    let mut payment = crate::payments::create_payment(CreatePaymentRequest {
        payment_pda: String::new(),
        seller,
        reference: fresh_reference()?,
        amount_lamports: if shop.currency == SOL_CURRENCY {
            total
        } else {
            0
        },
        options: vec![CreateOption {
            currency: shop.currency.clone(),
            amount: total,
        }],
        memo: trim(&shop.name, MAX_MEMO_LEN),
        name: Some(trim(&shop.name, MAX_NAME_LEN)),
        description: Some(trim(&shop.description, MAX_DESCRIPTION_LEN)),
        items,
        discount_code: None,
        allow_discounts: false,
        shop_id: Some(id.clone()),
        cluster: request.cluster,
        endpoint: request.endpoint.filter(|value| !value.trim().is_empty()),
    })?;

    // Recorded under the shop and its owner: this is the row the shop's page
    // and the seller's history list, and the row the buyer's status reads hit.
    crate::payments::remember_invoice(&state.db, &payment, Some(&shop.owner), None, Some(&id))
        .await;
    payment.seller_user = Some(shop.owner.clone());
    let qr_payload = payment.qr_payload();
    Ok(Json(
        serde_json::json!({ "payment": payment, "qrPayload": qr_payload }),
    ))
}

/// A receipt line for one option: the product alone when it has nothing to tell
/// apart, the product and the option when it does. Cut to the receipt's own
/// limit, since every line rides inside the QR code.
fn line_name(product: &super::model::Product, variant: &ProductVariant) -> String {
    let label = if product.variants.len() > 1 {
        format!("{} · {}", product.name, variant.name)
    } else {
        product.name.clone()
    };
    let mut kept: String = label.chars().take(MAX_ITEM_NAME_LEN).collect();
    if label.chars().count() > MAX_ITEM_NAME_LEN {
        kept = label
            .chars()
            .take(MAX_ITEM_NAME_LEN - 1)
            .collect::<String>()
            + "…";
    }
    kept
}

fn trim(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    value
        .chars()
        .take(max.saturating_sub(1))
        .collect::<String>()
        + "…"
}

/// 32 random bytes, base58 like any address: two buyers never share an invoice.
fn fresh_reference() -> ApiResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|error| ApiError::Internal(format!("reference randomness: {error}")))?;
    Ok(solana_pubkey::Pubkey::new_from_array(bytes).to_string())
}

struct ShopRow {
    owner: String,
    seller: Option<String>,
    name: String,
    description: String,
    currency: String,
    /// The shop's picture, drawn by the buyer's browser; empty for none.
    image_url: String,
}

async fn read_shop(connection: &libsql::Connection, shop_id: &str) -> ApiResult<ShopRow> {
    let mut rows = connection
        .query(
            "SELECT s.user_id, u.wallet, s.name, s.description, s.currency, s.image_url \
             FROM shops s LEFT JOIN users u ON u.id = s.user_id WHERE s.id = ?1",
            [shop_id.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Err(ApiError::NotFound("This shop does not exist.".to_string()));
    };
    let seller: Option<String> = row.get(1).map_err(auth::internal)?;
    Ok(ShopRow {
        owner: row.get(0).map_err(auth::internal)?,
        seller: seller.filter(|value| !value.trim().is_empty()),
        name: row.get(2).map_err(auth::internal)?,
        description: row.get(3).map_err(auth::internal)?,
        currency: row.get(4).map_err(auth::internal)?,
        image_url: row.get(5).map_err(auth::internal)?,
    })
}
