//! The request and response shapes, and the limits they are held to.

use serde::{Deserialize, Serialize};

/// Enough for a real café, small enough that the list stays a list.
pub const MAX_PRODUCTS: usize = 60;
/// Several shops are useful; a hundred is a shop-keeping system.
pub const MAX_SHOPS: usize = 20;
pub const MAX_SHOP_NAME_LEN: usize = 48;
pub const MAX_SHOP_DESCRIPTION_LEN: usize = 160;
/// Long enough for a CDN's own path and query string; short enough to stay a
/// link rather than a page of one.
pub const MAX_IMAGE_URL_LEN: usize = 512;
/// Product names ride in the receipt inside the code, so they are kept short:
/// a cart's worth of them still has to fit a scannable QR.
pub const MAX_PRODUCT_NAME_LEN: usize = 32;
pub const MAX_PRODUCT_DETAILS_LEN: usize = 160;
/// A category is a heading on the menu — "Drinks", "Bakery" — not a label.
pub const MAX_PRODUCT_CATEGORY_LEN: usize = 32;
/// 10,000 SOL — a product priced above that is a typo, not a price.
pub const MAX_PRICE_LAMPORTS: u64 = 10_000_000_000_000;
/// Sizes, colours, extras: a menu item's options, not a stock system.
pub const MAX_VARIANTS: usize = 20;
/// A variant's name rides in a receipt line beside the product's, so it is kept
/// short enough that the two together still fit one.
pub const MAX_VARIANT_NAME_LEN: usize = 20;
/// The name a product's first variant gets, in the migration and when a product
/// is created from the shop page: it is the one everything else inherits from.
pub const DEFAULT_VARIANT_NAME: &str = "Default";

/// The currencies a menu may be priced in. A stablecoin price is its own money
/// rather than a conversion of SOL: the shop charges exactly what it lists.
pub const SHOP_CURRENCIES: [&str; 3] = ["sol", "usdc", "eurc"];

pub(super) fn default_currency() -> String {
    "sol".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shop {
    pub id: String,
    pub name: String,
    pub description: String,
    /// What its menu is priced — and charged — in.
    #[serde(default = "default_currency")]
    pub currency: String,
    /// A link to a picture of the shop, loaded by each buyer's browser from
    /// wherever the seller keeps it. Empty when there is none, and the page
    /// draws the shop's monogram instead.
    #[serde(default)]
    pub image_url: String,
}

/// One way a product is sold: a size, a colour, or the product itself when it
/// has no options. Every product has at least one, and one of them is the
/// default — the first created, until the seller picks another.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductVariant {
    pub id: String,
    pub name: String,
    /// The price written on this variant, or `None` when it has none of its own
    /// and follows the default variant's price.
    pub price_lamports: Option<u64>,
    /// What it actually charges: its own price, or the default's when it has
    /// none. The payment page prices from this, never from the raw field.
    pub resolved_price_lamports: u64,
    pub is_default: bool,
    pub created_at_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: String,
    /// The shop this product is sold from.
    pub shop_id: String,
    pub name: String,
    /// Free text — what is in it, the size, the allergen. Never in the code.
    pub details: String,
    /// Optional heading the product is listed under, empty for no category.
    pub category: String,
    /// A link to a picture of the product, drawn by the buyer's browser the
    /// same way as the shop's. Empty when the seller has none.
    #[serde(default)]
    pub image_url: String,
    /// The default variant's price in the shop's currency's own base units —
    /// lamports for SOL, the token's atoms for USDC or EURC. The name is older
    /// than the choice of currency; what it holds is always the unit the
    /// invoice is built from. It mirrors the default variant, and is what a
    /// product without variants is priced at.
    pub price_lamports: u64,
    /// Every option the product is sold in, in creation order.
    #[serde(default)]
    pub variants: Vec<ProductVariant>,
    /// The variant new prices are inherited from, when the product has one.
    #[serde(default)]
    pub default_variant_id: Option<String>,
    /// Whether the seller has marked this product sold out. Stays on the menu,
    /// struck through, and cannot be paid for.
    #[serde(default)]
    pub sold_out: bool,
    pub created_at_unix: i64,
}

/// A shop with its catalogue. The profile lists several of these to count
/// products, and the payment page needs the products to price a cart.
#[derive(Debug, Serialize)]
pub struct ShopWithProducts {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The currency every price below is in.
    pub currency: String,
    /// The shop's picture, drawn by the buyer's browser; empty for none.
    #[serde(default)]
    pub image_url: String,
    pub products: Vec<Product>,
}

#[derive(Debug, Deserialize)]
pub struct SaveShopRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Left out by a client that is only renaming the shop: the currency it
    /// already charges in is kept.
    #[serde(default)]
    pub currency: Option<String>,
    /// Left out keeps the picture the shop has; an empty string takes it away.
    #[serde(default)]
    pub image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SaveProductRequest {
    pub name: String,
    #[serde(default)]
    pub details: String,
    #[serde(default)]
    pub category: String,
    /// The default variant's price. Required when the product is created; a
    /// client that is only renaming it — the product page — leaves it out and
    /// the variant's own price stands.
    #[serde(default)]
    pub price_lamports: Option<u64>,
    /// Omitted means "leave it as it is".
    #[serde(default)]
    pub sold_out: Option<bool>,
    /// Left out keeps the picture the product has; an empty string takes it
    /// away.
    #[serde(default)]
    pub image_url: Option<String>,
}

/// Adds a variant, or edits one. `price_lamports: null` — or no field at all —
/// means it follows the default variant's price, which the app states beside
/// the empty field.
#[derive(Debug, Deserialize)]
pub struct SaveVariantRequest {
    pub name: String,
    #[serde(default)]
    pub price_lamports: Option<u64>,
}

/// The category names a shop has used, for the editor's suggestions.
#[derive(Debug, Serialize)]
pub struct CategoryNames {
    pub categories: Vec<String>,
}

/// Adds a heading, or names the new one when renaming an existing heading.
#[derive(Debug, Deserialize)]
pub struct CategoryRequest {
    pub name: String,
}
