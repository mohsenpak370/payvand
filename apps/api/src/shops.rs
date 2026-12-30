//! Shops and products.
//!
//! A seller keeps a list of shops on their account — a café and a bakery — and
//! each shop has its own catalogue. The payment page prices an invoice from a
//! cart of those products, and the receipt travels inside the QR code: the API
//! still stores no invoices, so a shop is only ever the menu the seller picks
//! from.
//!
//! Nothing here is on chain. A price is a number the seller edits, not state
//! anyone has to trust: the customer pays the amount the code says, at an
//! address the program derives from it.
//!
//! This file is the public surface. Implementation and tests live in the
//! `shops/` directory:
//!
//! - `shop`: listing, opening, creating and renaming shops
//! - `menu`: the customer's public menu, and the invoice a buyer prices from it
//! - `product`: adding, editing and removing a shop's products
//! - `currency`: moving a shop, its prices and its discounts to another currency
//! - `category`: the headings a shop's products are listed under
//! - `store`: the ownership check and catalogue reads every route shares
//! - `validate`: the text, price and currency checks on every write
//! - `model`: the request and response shapes, and their limits

mod category;
mod currency;
mod menu;
mod model;
mod pricing;
mod product;
mod rating;
mod report;
mod shop;
mod store;
mod validate;

pub use category::{add_category, categories, delete_category, rename_category};
pub use currency::{change_currency, ChangeCurrencyRequest, DiscountAmount, VariantPrice};
pub use menu::{
    invoice as shop_invoice, menu, quote as shop_quote, ShopInvoiceItem, ShopInvoiceRequest,
    ShopQuote, ShopQuoteOption, ShopQuoteRequest,
};
pub use model::{
    CategoryNames, CategoryRequest, Product, ProductVariant, RateShopRequest, ReportShopRequest,
    SaveProductRequest, SaveShopAppearanceRequest, SaveShopRequest, SaveVariantRequest, Shop,
    ShopRatingResponse, ShopReportResponse, ShopWithProducts, DEFAULT_SHOP_ACCENT,
    DEFAULT_SHOP_FONT, DEFAULT_SHOP_LAYOUT, DEFAULT_SHOP_THEME, MAX_PRICE_LAMPORTS, MAX_PRODUCTS,
    MAX_PRODUCT_CATEGORY_LEN, MAX_PRODUCT_DETAILS_LEN, MAX_PRODUCT_NAME_LEN, MAX_SHOPS,
    MAX_SHOP_DESCRIPTION_LEN, MAX_SHOP_NAME_LEN, MAX_VARIANTS, MAX_VARIANT_NAME_LEN,
    SHOP_CURRENCIES, SHOP_FONTS, SHOP_LAYOUTS, SHOP_THEMES,
};
pub use product::{
    create_product, create_variant, delete_product, delete_variant, get_product,
    set_default_variant, update_product, update_variant,
};
pub use rating::rate;
pub use report::report;
pub use shop::{create, get, list, update, update_appearance};
pub use store::require_own_shop;

#[cfg(test)]
mod tests;
