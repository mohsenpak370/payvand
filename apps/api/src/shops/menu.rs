//! The customer's side of a shop: its menu, the cart quote it prices, and the
//! invoice a buyer makes from it.
//!
//! All three are unauthenticated on purpose. A buyer who scans the shop's code
//! has no account here, and nothing about the shop's money may be decided by
//! their request: the menu is read from the seller's rows, and a cart's lines
//! are looked up by variant id and priced from those rows too. The request
//! carries only *what* was picked — never what it costs.
//!
//! An invoice is filed under the shop and the account that owns it, exactly as
//! the seller's own payment page files one, so a buyer's payment appears in the
//! shop's history like any other.

use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::auth;
use crate::payments::{
    bad, ApiError, ApiResult, CreateOption, CreatePaymentRequest, PaymentDiscount, PaymentItem,
    MAX_DESCRIPTION_LEN, MAX_ITEMS, MAX_ITEM_NAME_LEN, MAX_ITEM_QUANTITY, MAX_MEMO_LEN,
    MAX_NAME_LEN,
};

use super::model::{resolve_accepted_currencies, ProductVariant, ShopWithProducts};
use super::pricing::convert_amount;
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
        accepted_currencies: shop.accepted_currencies,
        image_url: shop.image_url,
        theme: shop.theme,
        accent: shop.accent,
        font: shop.font,
        layout: shop.layout,
        pattern: shop.pattern,
        products,
    }))
}

#[derive(Debug, Deserialize)]
pub struct ShopQuoteRequest {
    /// The variants the buyer picked, with how many of each.
    pub items: Vec<ShopInvoiceItem>,
    /// A code typed in the cart. The API owns the percentage, so the request
    /// names a code and never chooses a discount.
    #[serde(default)]
    pub discount_code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ShopInvoiceRequest {
    /// The variants the buyer picked, with how many of each.
    pub items: Vec<ShopInvoiceItem>,
    /// A code typed in the cart, baked into the invoice.
    #[serde(default)]
    pub discount_code: Option<String>,
    pub cluster: String,
    #[serde(default)]
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShopInvoiceItem {
    pub variant_id: String,
    pub quantity: u32,
}

/// One currency the shop accepts, with the cart's price before and after any
/// discount code. The subtotal is what the invoice charges; the total is what
/// the buyer sees in the cart after the code.
#[derive(Debug, Clone, Serialize)]
pub struct ShopQuoteOption {
    pub currency: String,
    pub subtotal: u64,
    pub total: u64,
}

/// The cart as the buyer sees it, priced from the shop's own rows: the pricing
/// currency, the accepted payment currencies, the discount (if a code applied)
/// and the subtotal and total in each accepted currency.
#[derive(Debug, Serialize)]
pub struct ShopQuote {
    pub currency: String,
    pub accepted_currencies: Vec<String>,
    pub discount: Option<PaymentDiscount>,
    pub options: Vec<ShopQuoteOption>,
}

/// Prices a cart from the shop's menu without recording anything. The cart
/// calls this on every change and when a code is applied, so a buyer sees the
/// final price in the currency they chose before paying.
pub async fn quote(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
    Json(request): Json<ShopQuoteRequest>,
) -> ApiResult<Json<ShopQuote>> {
    check_cart(&request.items)?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = read_shop(&connection, &id).await?;
    let products = products_for_shop(&connection, &shop.owner, &id).await?;
    let priced = price_cart(&products, &request.items)?;
    let discount = resolve_discount(&state, &shop.owner, request.discount_code.as_deref()).await?;
    let options = quote_options(
        priced.total,
        &shop.currency,
        &shop.accepted_currencies,
        discount.as_ref(),
    )
    .await?;
    Ok(Json(ShopQuote {
        currency: shop.currency,
        accepted_currencies: shop.accepted_currencies,
        discount,
        options,
    }))
}

/// The invoice a buyer built from the menu, recorded and ready to scan.
///
/// The price is the sum of the variants' own prices, read from the shop's rows;
/// a variant id from another shop resolves to nothing and is refused, so a
/// request cannot price one shop's goods at another's — or at a number it made
/// up. Every currency the shop accepts becomes an option on the invoice, each
/// converted at the live rate from the pricing currency.
pub async fn invoice(
    State(state): State<crate::AppState>,
    Path(id): Path<String>,
    Json(request): Json<ShopInvoiceRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    check_cart(&request.items)?;

    let connection = state.db.connect().map_err(auth::internal)?;
    let shop = read_shop(&connection, &id).await?;
    let Some(seller) = shop.seller.clone() else {
        return Err(bad(
            "This shop cannot take payments yet: its owner has not linked a wallet.",
        ));
    };
    let products = products_for_shop(&connection, &shop.owner, &id).await?;
    let priced = price_cart(&products, &request.items)?;
    let discount = resolve_discount(&state, &shop.owner, request.discount_code.as_deref()).await?;
    let options = quote_options(
        priced.total,
        &shop.currency,
        &shop.accepted_currencies,
        discount.as_ref(),
    )
    .await?;

    let mut payment = crate::payments::create_payment(CreatePaymentRequest {
        payment_pda: String::new(),
        seller,
        reference: fresh_reference()?,
        amount_lamports: 0,
        // The invoice charges the price before the code: the discount rides in
        // the payload and the checkout derives the lower address, exactly as
        // for a seller-made invoice with an attached code.
        options: options
            .iter()
            .map(|option| CreateOption {
                currency: option.currency.clone(),
                amount: option.subtotal,
            })
            .collect(),
        memo: trim(&shop.name, MAX_MEMO_LEN),
        name: Some(trim(&shop.name, MAX_NAME_LEN)),
        description: Some(trim(&shop.description, MAX_DESCRIPTION_LEN)),
        items: priced.items,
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
    // Attached before the payload is built, so the buyer's checkout applies it
    // without anyone typing it again.
    payment.discount = discount;
    let qr_payload = payment.qr_payload();
    Ok(Json(
        serde_json::json!({ "payment": payment, "qrPayload": qr_payload }),
    ))
}

fn check_cart(items: &[ShopInvoiceItem]) -> ApiResult<()> {
    if items.is_empty() {
        return Err(bad("Choose at least one item to pay for."));
    }
    if items.len() > MAX_ITEMS {
        return Err(bad(format!(
            "A payment can list at most {MAX_ITEMS} different items."
        )));
    }
    Ok(())
}

/// Looks up every chosen variant among this shop's own rows and sums their
/// prices. A sold-out variant still resolves, so the request gets its own
/// message instead of the generic one.
fn price_cart(
    products: &[super::model::Product],
    chosen: &[ShopInvoiceItem],
) -> ApiResult<PricedCart> {
    let mut offered: HashMap<String, (String, u64, bool)> = HashMap::new();
    for product in products {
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

    let mut items = Vec::with_capacity(chosen.len());
    let mut total: u128 = 0;
    for picked in chosen {
        let Some((name, price, sold_out)) = offered.get(&picked.variant_id) else {
            return Err(bad("One of the items is no longer on this shop's menu."));
        };
        if *sold_out {
            return Err(bad("One of the items just sold out."));
        }
        if picked.quantity == 0 || picked.quantity > MAX_ITEM_QUANTITY {
            return Err(bad(format!(
                "A line can be for 1 to {MAX_ITEM_QUANTITY} of an item."
            )));
        }
        total += u128::from(*price) * u128::from(picked.quantity);
        items.push(PaymentItem {
            name: name.clone(),
            quantity: picked.quantity,
            amount_lamports: *price,
        });
    }
    let Ok(total) = u64::try_from(total) else {
        return Err(bad("That order is too large to charge in one payment."));
    };
    Ok(PricedCart { items, total })
}

struct PricedCart {
    items: Vec<PaymentItem>,
    total: u64,
}

/// Resolves a code typed in the cart against the shop owner's own list, so a
/// buyer cannot price a shop with someone else's code.
async fn resolve_discount(
    state: &crate::AppState,
    owner: &str,
    raw: Option<&str>,
) -> ApiResult<Option<PaymentDiscount>> {
    let Some(code) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    Ok(Some(
        crate::discounts::resolve_for_buyer(&state.db, owner, code).await?,
    ))
}

/// Prices the cart in every currency the shop accepts. The live rates are read
/// only when an accepted currency differs from the pricing currency; without
/// them the quote is refused rather than guessed.
async fn quote_options(
    total: u64,
    pricing: &str,
    accepted: &[String],
    discount: Option<&PaymentDiscount>,
) -> ApiResult<Vec<ShopQuoteOption>> {
    let needs_rates = accepted.iter().any(|currency| currency != pricing);
    let rates = if needs_rates {
        Some(crate::subscription::rates().await?)
    } else {
        None
    };
    build_quote_options(total, pricing, accepted, discount, rates.as_ref())
}

/// The pure half of [`quote_options`]: turns a cart total into one priced row
/// per accepted currency using rates the caller already has. No rates are
/// needed when every accepted currency is the pricing currency.
fn build_quote_options(
    total: u64,
    pricing: &str,
    accepted: &[String],
    discount: Option<&PaymentDiscount>,
    rates: Option<&crate::subscription::Rates>,
) -> ApiResult<Vec<ShopQuoteOption>> {
    let mut options = Vec::with_capacity(accepted.len());
    for currency in accepted {
        let subtotal = convert_amount(total, pricing, currency, rates).ok_or_else(|| {
            bad("The exchange rate is unavailable right now. Try again in a moment.")
        })?;
        let payable = match discount {
            Some(code) => crate::discounts::discounted_lamports(subtotal, code.percent_off),
            None => subtotal,
        };
        if payable == 0 {
            return Err(bad("That discount does not apply to this price."));
        }
        options.push(ShopQuoteOption {
            currency: currency.clone(),
            subtotal,
            total: payable,
        });
    }
    Ok(options)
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
    accepted_currencies: Vec<String>,
    /// The shop's picture, drawn by the buyer's browser; empty for none.
    image_url: String,
    /// The customer page's chosen look, read by the public menu.
    theme: String,
    accent: String,
    font: String,
    layout: String,
    pattern: String,
}

#[cfg(test)]
mod tests;

async fn read_shop(connection: &libsql::Connection, shop_id: &str) -> ApiResult<ShopRow> {
    let mut rows = connection
        .query(
            "SELECT s.user_id, u.wallet, s.name, s.description, s.currency, s.image_url, \
             s.theme, s.accent, s.font, s.layout, s.accepted_currencies, s.pattern \
             FROM shops s LEFT JOIN users u ON u.id = s.user_id WHERE s.id = ?1",
            [shop_id.to_string()],
        )
        .await
        .map_err(auth::internal)?;
    let Some(row) = rows.next().await.map_err(auth::internal)? else {
        return Err(ApiError::NotFound("This shop does not exist.".to_string()));
    };
    let seller: Option<String> = row.get(1).map_err(auth::internal)?;
    let currency: String = row.get(4).map_err(auth::internal)?;
    let stored_currencies: String = row.get(10).map_err(auth::internal)?;
    Ok(ShopRow {
        owner: row.get(0).map_err(auth::internal)?,
        seller: seller.filter(|value| !value.trim().is_empty()),
        name: row.get(2).map_err(auth::internal)?,
        description: row.get(3).map_err(auth::internal)?,
        accepted_currencies: resolve_accepted_currencies(&stored_currencies, &currency),
        currency,
        image_url: row.get(5).map_err(auth::internal)?,
        theme: row.get(6).map_err(auth::internal)?,
        accent: row.get(7).map_err(auth::internal)?,
        font: row.get(8).map_err(auth::internal)?,
        layout: row.get(9).map_err(auth::internal)?,
        pattern: row.get(11).map_err(auth::internal)?,
    })
}
