//! Checks every write passes before it reaches the database.

use crate::payments::{bad, ApiResult};

use super::model::{
    default_currency, MAX_IMAGE_URL_LEN, MAX_PRICE_LAMPORTS, SHOP_COLOR_MODES, SHOP_CURRENCIES,
    SHOP_FONTS, SHOP_LAYOUTS, SHOP_PATTERNS, SHOP_THEMES,
};

/// Trimmed, required text with a length the storage and the QR can afford.
pub(super) fn required_text(raw: &str, max: usize, field: &str) -> ApiResult<String> {
    let value = raw.trim().to_string();
    if value.is_empty() {
        return Err(bad(format!("{field} cannot be empty.")));
    }
    if value.chars().count() > max {
        return Err(bad(format!("{field} must be at most {max} characters.")));
    }
    Ok(value)
}

pub(super) fn optional_text(raw: &str, max: usize, field: &str) -> ApiResult<String> {
    let value = raw.trim().to_string();
    if value.chars().count() > max {
        return Err(bad(format!("{field} must be at most {max} characters.")));
    }
    Ok(value)
}

/// One of the currencies the app can charge in, lowercased. Absent means SOL,
/// which is what a shop created before the choice existed charges in.
pub(super) fn valid_shop_currency(raw: Option<&str>) -> ApiResult<String> {
    let Some(raw) = raw else {
        return Ok(default_currency());
    };
    let currency = raw.trim().to_ascii_lowercase();
    if !SHOP_CURRENCIES.contains(&currency.as_str()) {
        return Err(bad("A shop can charge in SOL, USDC or EURC."));
    }
    Ok(currency)
}

/// The currencies a shop takes payment in: one or more of the three the app can
/// charge in, without duplicates, and always including the currency its prices
/// are written in so the listed price can be paid as listed.
pub(super) fn valid_accepted_currencies(
    raw: Option<&[String]>,
    pricing: &str,
) -> ApiResult<Vec<String>> {
    let Some(list) = raw else {
        return Ok(vec![pricing.to_string()]);
    };
    if list.is_empty() {
        return Err(bad("A shop must accept at least one currency."));
    }
    let mut accepted: Vec<String> = Vec::new();
    for item in list {
        let currency = valid_shop_currency(Some(item.as_str()))?;
        if !accepted.contains(&currency) {
            accepted.push(currency);
        }
    }
    if !accepted.iter().any(|currency| currency == pricing) {
        return Err(bad(
            "The currency a shop prices in must be one of the currencies it accepts.",
        ));
    }
    Ok(accepted)
}

/// A picture's address, stored and never opened: the server has no business
/// fetching a link a seller typed, so each buyer's browser is what loads it.
/// Only `https` is allowed — `http`, `data:` or `javascript:` would put
/// something other than a picture on a page that takes money — and an empty
/// link takes the picture away.
pub(super) fn valid_image_url(raw: &str, field: &str) -> ApiResult<String> {
    let value = raw.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.chars().count() > MAX_IMAGE_URL_LEN {
        return Err(bad(format!(
            "{field} must be at most {MAX_IMAGE_URL_LEN} characters."
        )));
    }
    let scheme = value.get(..8).unwrap_or_default();
    if !scheme.eq_ignore_ascii_case("https://") {
        return Err(bad(format!("{field} must start with https://.")));
    }
    // One address has no spaces or control characters in it, and a link with
    // them is not one a browser would follow as written.
    if value
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(bad(format!("{field} cannot contain spaces.")));
    }
    let authority = value[8..].split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() {
        return Err(bad(format!("{field} must name a host.")));
    }
    // Credentials would be sent to a stranger's host and shown in the address
    // bar: a picture is the whole of what is wanted here.
    if authority.contains('@') {
        return Err(bad(format!("{field} cannot carry a username or password.")));
    }
    Ok(value.to_string())
}

/// One of the looks a shop's customer page may use, lowercased.
pub(super) fn valid_shop_theme(raw: &str) -> ApiResult<String> {
    let value = raw.trim().to_ascii_lowercase();
    if !SHOP_THEMES.contains(&value.as_str()) {
        return Err(bad("A shop style can be classic, soft or bold."));
    }
    Ok(value)
}

/// One of the typefaces the customer page may be set in.
pub(super) fn valid_shop_font(raw: &str) -> ApiResult<String> {
    let value = raw.trim().to_ascii_lowercase();
    if !SHOP_FONTS.contains(&value.as_str()) {
        return Err(bad(
            "A shop font can be sans, serif, mono, poppins, quicksand, playfair, lora or oswald.",
        ));
    }
    Ok(value)
}

/// How the menu is arranged: rows or cards.
pub(super) fn valid_shop_layout(raw: &str) -> ApiResult<String> {
    let value = raw.trim().to_ascii_lowercase();
    if !SHOP_LAYOUTS.contains(&value.as_str()) {
        return Err(bad("A shop layout can be list or grid."));
    }
    Ok(value)
}

/// The header card's pattern: plain or one named for the kind of shop.
pub(super) fn valid_shop_pattern(raw: &str) -> ApiResult<String> {
    let value = raw.trim().to_ascii_lowercase();
    if !SHOP_PATTERNS.contains(&value.as_str()) {
        return Err(bad(
            "A shop pattern can be none, fashion, food, fastfood, beauty, grocery, icecream, coffee, pinstripe, dots, checker, rings or awning.",
        ));
    }
    Ok(value)
}

/// The colour scheme the customer page renders in.
pub(super) fn valid_shop_color_mode(raw: &str) -> ApiResult<String> {
    let value = raw.trim().to_ascii_lowercase();
    if !SHOP_COLOR_MODES.contains(&value.as_str()) {
        return Err(bad("A shop colour scheme can be auto, light or dark."));
    }
    Ok(value)
}

/// An accent colour as a six-digit hex code, lowercased. Only the characters of
/// a colour are accepted, so the value is safe to place in a page style.
pub(super) fn valid_shop_accent(raw: &str) -> ApiResult<String> {
    let value = raw.trim().to_ascii_lowercase();
    let bytes = value.as_bytes();
    let valid =
        bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit);
    if !valid {
        return Err(bad("The accent colour must be a hex colour like #3f65e8."));
    }
    Ok(value)
}

/// A price of zero would create an invoice nobody can derive an address for,
/// so it is refused here rather than on the payment page.
pub(super) fn valid_price(price_lamports: u64) -> ApiResult<u64> {
    if price_lamports == 0 {
        return Err(bad("A price must be greater than 0."));
    }
    if price_lamports > MAX_PRICE_LAMPORTS {
        return Err(bad(format!(
            "A price must be at most {} SOL.",
            MAX_PRICE_LAMPORTS / 1_000_000_000
        )));
    }
    Ok(price_lamports)
}

#[cfg(test)]
mod tests;
