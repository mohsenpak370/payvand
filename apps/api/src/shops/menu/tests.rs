use super::*;
use crate::subscription::Rates;

fn rates(eur_per_sol: f64, usd_per_eur: f64) -> Rates {
    Rates {
        eur_per_sol,
        usd_per_eur,
        fetched_at: 0,
    }
}

#[test]
fn quote_options_convert_each_accepted_currency_and_apply_the_code() {
    // €1 = $1.08 and 1 SOL = €100, so 0.1 SOL is €10: $10.80 USDC or €10 EURC.
    let read = rates(100.0, 1.08);
    let accepted = vec!["sol".into(), "usdc".into(), "eurc".into()];
    let discount = ResolvedShopDiscount {
        code: "SAVE10".into(),
        percent_off: 10,
        ..Default::default()
    };

    let options = build_quote_options(100_000_000, "sol", &accepted, Some(&discount), Some(&read))
        .expect("options");

    assert_eq!(options.len(), 3);
    assert_eq!(options[0].currency, "sol");
    assert_eq!(options[0].subtotal, 100_000_000);
    assert_eq!(options[0].total, 90_000_000);
    assert_eq!(options[1].currency, "usdc");
    assert_eq!(options[1].subtotal, 10_800_000);
    assert_eq!(options[1].total, 9_720_000);
    assert_eq!(options[2].currency, "eurc");
    assert_eq!(options[2].subtotal, 10_000_000);
    assert_eq!(options[2].total, 9_000_000);
}

#[test]
fn quote_options_need_rates_only_for_a_currency_other_than_the_pricing_one() {
    let pricing_only = vec!["eurc".to_string()];
    let options = build_quote_options(5_000_000, "eurc", &pricing_only, None, None)
        .expect("same-currency quote");
    assert_eq!(options[0].subtotal, 5_000_000);
    assert_eq!(options[0].total, 5_000_000);

    let two = vec!["eurc".to_string(), "usdc".to_string()];
    assert!(build_quote_options(5_000_000, "eurc", &two, None, None).is_err());
}

#[test]
fn quote_options_apply_fixed_amount_and_percent_cap() {
    let fixed = ResolvedShopDiscount {
        code: "FIVE".into(),
        percent_off: 0,
        amount_off: 5_000_000,
        ..Default::default()
    };
    let options = build_quote_options(20_000_000, "usdc", &["usdc".into()], Some(&fixed), None)
        .expect("fixed");
    assert_eq!(options[0].total, 15_000_000);

    let capped = ResolvedShopDiscount {
        code: "CAP10".into(),
        percent_off: 10,
        amount_off: 0,
        max_discount: Some(5_000_000),
    };
    let options = build_quote_options(100_000_000, "usdc", &["usdc".into()], Some(&capped), None)
        .expect("capped");
    assert_eq!(options[0].total, 95_000_000);

    // A fixed amount that covers the whole cart is refused.
    let too_big = ResolvedShopDiscount {
        code: "ALL".into(),
        percent_off: 0,
        amount_off: 20_000_000,
        ..Default::default()
    };
    // The answer names the amount in the shop's currency, whatever is paid in.
    for cart in [20_000_000, 5_000_000] {
        let refused = build_quote_options(cart, "usdc", &["usdc".into()], Some(&too_big), None);
        assert!(matches!(
            refused,
            Err(ApiError::DiscountExceedsPrice { ref currency, amount: 20_000_000 })
                if currency == "usdc"
        ));
    }
}
