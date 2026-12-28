//! The request and response shapes, and the limits they are held to.

use serde::{Deserialize, Serialize};

/// Enough for a real café, small enough that the list stays a list.
pub const MAX_PRODUCTS: usize = 60;
/// Several shops are useful; a hundred is a shop-keeping system.
pub const MAX_SHOPS: usize = 20;
pub const MAX_SHOP_NAME_LEN: usize = 48;
pub const MAX_SHOP_DESCRIPTION_LEN: usize = 300;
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

/// The looks a shop's customer page may be dressed in. Each is a small,
/// closed set so the editor can offer ready-made templates and a seller's own
/// choices are checked before they are stored.
pub const SHOP_THEMES: [&str; 3] = ["classic", "soft", "bold"];
pub const SHOP_FONTS: [&str; 8] = [
    "sans",
    "serif",
    "mono",
    "poppins",
    "quicksand",
    "playfair",
    "lora",
    "oswald",
];
pub const SHOP_LAYOUTS: [&str; 2] = ["list", "grid"];
/// Header-card patterns named for the kind of shop that picks them.
pub const SHOP_PATTERNS: [&str; 13] = [
    "none",
    "fashion",
    "food",
    "fastfood",
    "beauty",
    "grocery",
    "icecream",
    "coffee",
    "pinstripe",
    "dots",
    "checker",
    "rings",
    "awning",
];
pub const SHOP_COLOR_MODES: [&str; 3] = ["auto", "light", "dark"];
pub const DEFAULT_SHOP_THEME: &str = "classic";
pub const DEFAULT_SHOP_ACCENT: &str = "#3f65e8";
pub const DEFAULT_SHOP_FONT: &str = "sans";
pub const DEFAULT_SHOP_LAYOUT: &str = "list";
pub const DEFAULT_SHOP_PATTERN: &str = "none";
pub const DEFAULT_SHOP_COLOR_MODE: &str = "auto";

pub(super) fn default_currency() -> String {
    "sol".to_string()
}

/// Turns the comma-separated column into the currencies a shop accepts. A shop
/// saved before the column existed accepts the currency its menu is priced in;
/// the pricing currency is always accepted, so a buyer can pay the listed price.
pub(super) fn resolve_accepted_currencies(stored: &str, pricing: &str) -> Vec<String> {
    let mut accepted: Vec<String> = Vec::new();
    for raw in stored.split(',') {
        let currency = raw.trim().to_ascii_lowercase();
        if SHOP_CURRENCIES.contains(&currency.as_str()) && !accepted.contains(&currency) {
            accepted.push(currency);
        }
    }
    if !accepted.iter().any(|currency| currency == pricing) {
        accepted.insert(0, pricing.to_string());
    }
    accepted
}

/// The canonical way the accepted currencies are stored.
pub(super) fn stored_accepted_currencies(currencies: &[String]) -> String {
    currencies.join(",")
}

fn default_theme() -> String {
    DEFAULT_SHOP_THEME.to_string()
}

fn default_accent() -> String {
    DEFAULT_SHOP_ACCENT.to_string()
}

fn default_font() -> String {
    DEFAULT_SHOP_FONT.to_string()
}

fn default_layout() -> String {
    DEFAULT_SHOP_LAYOUT.to_string()
}

fn default_pattern() -> String {
    DEFAULT_SHOP_PATTERN.to_string()
}

fn default_color_mode() -> String {
    DEFAULT_SHOP_COLOR_MODE.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shop {
    pub id: String,
    pub name: String,
    pub description: String,
    /// What its menu is priced — and charged — in.
    #[serde(default = "default_currency")]
    pub currency: String,
    /// Every currency the shop accepts a payment in. Always includes the
    /// pricing currency; a buyer picks among these in the cart.
    #[serde(default)]
    pub accepted_currencies: Vec<String>,
    /// A link to a picture of the shop, loaded by each buyer's browser from
    /// wherever the seller keeps it. Empty when there is none, and the page
    /// draws the shop's monogram instead.
    #[serde(default)]
    pub image_url: String,
    /// The surface style of the customer page: classic, soft or bold.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// The accent colour the page paints its primary surfaces in, `#rrggbb`.
    #[serde(default = "default_accent")]
    pub accent: String,
    /// The typeface the customer page reads in, from the closed `SHOP_FONTS` set.
    #[serde(default = "default_font")]
    pub font: String,
    /// How the menu is arranged: a list or a grid of cards.
    #[serde(default = "default_layout")]
    pub layout: String,
    /// The pattern drawn on the menu's header card: none or a shop category.
    #[serde(default = "default_pattern")]
    pub pattern: String,
    /// The colour scheme the customer page renders in.
    #[serde(default = "default_color_mode")]
    pub color_mode: String,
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
    /// Whether the seller sells this product in options. Off, it is one item at
    /// one price, and its single variant's name never reaches the menu.
    #[serde(default)]
    pub options_enabled: bool,
    /// The average star rating of the orders that contained this product,
    /// rounded to two decimals; zero when none yet.
    #[serde(default)]
    pub rating_average: f64,
    /// How many paid orders that contained this product were rated.
    #[serde(default)]
    pub rating_count: u64,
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
    /// The currencies a buyer may pay the invoice in.
    #[serde(default)]
    pub accepted_currencies: Vec<String>,
    /// The shop's picture, drawn by the buyer's browser; empty for none.
    #[serde(default)]
    pub image_url: String,
    /// The customer page's chosen look, read by /s/{id} to theme the menu.
    pub theme: String,
    pub accent: String,
    pub font: String,
    pub layout: String,
    pub pattern: String,
    pub color_mode: String,
    /// The average star rating, rounded to two decimals; zero when none yet.
    pub rating_average: f64,
    /// How many payments rated this shop.
    pub rating_count: u64,
    pub products: Vec<Product>,
}

/// Changes one or more parts of a shop's customer-page look. Every field is
/// optional: a request that names only the accent keeps the rest, the same way
/// a rename keeps the picture and the currency.
#[derive(Debug, Deserialize)]
pub struct SaveShopAppearanceRequest {
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub font: Option<String>,
    #[serde(default)]
    pub layout: Option<String>,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub color_mode: Option<String>,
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
    /// The currencies the shop takes payment in. Left out keeps what the shop
    /// already accepts (with its pricing currency added when that changed).
    #[serde(default)]
    pub accepted_currencies: Option<Vec<String>>,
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
    /// Left out keeps the current value. `false` removes every variant except
    /// the default one, so the product is a single item again.
    #[serde(default)]
    pub options_enabled: Option<bool>,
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

/// One buyer's stars for a shop, given with the paid invoice as proof.
#[derive(Debug, Deserialize)]
pub struct RateShopRequest {
    /// The invoice address the buyer paid.
    pub invoice: String,
    /// 1 to 5 stars.
    pub rating: u8,
}

/// The rating as saved, with the shop's new average.
#[derive(Debug, Serialize)]
pub struct ShopRatingResponse {
    pub invoice: String,
    pub shop_id: String,
    pub rating: u8,
    pub average: f64,
    pub count: u64,
}

/// The reasons a report may name. A closed set, so the admin reads one list.
pub const REPORT_REASONS: [&str; 4] = ["fraud", "not_delivered", "abuse", "other"];
/// A report is a short complaint, not an essay.
pub const MIN_REPORT_MESSAGE_LEN: usize = 10;
pub const MAX_REPORT_MESSAGE_LEN: usize = 500;

/// A visitor's complaint about a shop, for the admin to read. No account and no
/// invoice: anyone who saw the shop can report it.
#[derive(Debug, Deserialize)]
pub struct ReportShopRequest {
    /// `fraud`, `not_delivered`, `abuse` or `other`.
    pub reason: String,
    /// What happened, 10 to 500 characters.
    pub message: String,
}

/// The report as saved.
#[derive(Debug, Serialize)]
pub struct ShopReportResponse {
    pub id: String,
}
