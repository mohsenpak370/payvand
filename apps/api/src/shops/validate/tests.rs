use super::*;

#[test]
fn keeps_names_short_and_prices_positive() {
    assert_eq!(
        required_text("  Flat white ", 32, "Name").unwrap(),
        "Flat white"
    );
    assert!(required_text("   ", 32, "Name").is_err());
    assert!(required_text(&"x".repeat(33), 32, "Name").is_err());
    // Counted in characters, so a short non-ASCII name is not rejected.
    assert!(required_text("Crème brûlée", 12, "Name").is_ok());
    assert!(valid_price(0).is_err());
    assert!(valid_price(1).is_ok());
    assert!(valid_price(MAX_PRICE_LAMPORTS + 1).is_err());
    // A shop that names no currency charges in SOL, and only the three the
    // app can charge in are accepted.
    assert_eq!(valid_shop_currency(None).unwrap(), "sol");
    assert_eq!(valid_shop_currency(Some(" EURC ")).unwrap(), "eurc");
    assert!(valid_shop_currency(Some("gbp")).is_err());
}

#[test]
fn accepted_currencies_are_known_unique_and_include_the_pricing_currency() {
    assert_eq!(
        valid_accepted_currencies(None, "usdc").unwrap(),
        vec!["usdc".to_string()]
    );
    assert_eq!(
        valid_accepted_currencies(
            Some(&["USDC".into(), " sol ".into(), "usdc".into()]),
            "usdc"
        )
        .unwrap(),
        vec!["usdc".to_string(), "sol".to_string()]
    );
    // Empty, unknown, or missing the pricing currency is refused.
    assert!(valid_accepted_currencies(Some(&[]), "usdc").is_err());
    assert!(valid_accepted_currencies(Some(&["gbp".into()]), "usdc").is_err());
    assert!(valid_accepted_currencies(Some(&["sol".into()]), "usdc").is_err());
}

#[test]
fn keeps_a_shop_look_within_its_closed_sets_and_hex_colours() {
    assert_eq!(valid_shop_theme(" Soft ").unwrap(), "soft");
    assert!(valid_shop_theme("dark").is_err());
    assert_eq!(valid_shop_font("SERIF").unwrap(), "serif");
    assert_eq!(valid_shop_font(" Poppins ").unwrap(), "poppins");
    assert_eq!(valid_shop_font("oswald").unwrap(), "oswald");
    assert!(valid_shop_font("comic").is_err());
    assert_eq!(valid_shop_layout("Grid").unwrap(), "grid");
    assert!(valid_shop_layout("masonry").is_err());
    assert_eq!(valid_shop_pattern(" Fashion ").unwrap(), "fashion");
    assert_eq!(valid_shop_pattern("fastfood").unwrap(), "fastfood");
    assert!(valid_shop_pattern("plaid").is_err());
    assert_eq!(valid_shop_accent(" #AB12CD ").unwrap(), "#ab12cd");
    for refused in [
        "red",
        "#fff",
        "#12345g",
        "#1234567",
        "#123456;color:red",
        "",
    ] {
        assert!(
            valid_shop_accent(refused).is_err(),
            "{refused} should be refused"
        );
    }
}

#[test]
fn keeps_image_links_to_https() {
    assert_eq!(
        valid_image_url(" https://img.example/latte.jpg?v=2 ", "The image link").unwrap(),
        "https://img.example/latte.jpg?v=2"
    );
    // No link is no picture, not an error.
    assert_eq!(valid_image_url("   ", "The image link").unwrap(), "");

    // Anything a browser would treat as more than a picture is refused here
    // rather than stored and drawn on a page that takes money.
    for refused in [
        "http://img.example/latte.jpg",
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
        "https://",
        "https:///latte.jpg",
        "https://img.example/my latte.jpg",
        "https://user:pass@img.example/latte.jpg",
    ] {
        assert!(
            valid_image_url(refused, "The image link").is_err(),
            "{refused} should be refused"
        );
    }
    assert!(valid_image_url(
        &format!("https://img.example/{}", "a".repeat(500)),
        "The image link"
    )
    .is_err());
}
