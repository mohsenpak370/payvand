//! The smallest price the program will settle, from the cluster's fee policy.
//!
//! The program refuses a price below the fee's fixed costs with
//! `InvoiceTooSmall` (`apps/contracts/programs/payvand/src/helpers.rs` and
//! `instructions/token/split.rs`). The API applies the same rule when it
//! creates an invoice, a reusable link or a shop price, so a client, an old
//! stored code or a shop product cannot produce a price the program will refuse.
//! The numbers come from the same `GET /api/config` policy and rent read, and a
//! relayer settle is measured at `MAX_SETTLE_SIGNATURES` (2), the default path.

use crate::config::ConfigResponse;
use crate::payments::{bad, ApiError, ApiResult, PaymentOption};

/// The most a SOL settlement may deduct from the seller: 0.1 SOL, rent included.
const MAX_SOL_FEE_LAMPORTS: u128 = 100_000_000;
/// The most a token fee may cost: 10 USDC or 10 EURC in base units.
const MAX_TOKEN_FEE_BASE_UNITS: u128 = 10_000_000;
/// A relayer-paid settle carries the relayer's and the buyer's signatures.
const MAX_SETTLE_SIGNATURES: u128 = 2;

/// The fee the program charges for a SOL amount, matching
/// `fee_for_signatures` at `MAX_SETTLE_SIGNATURES`.
fn sol_fee(config: &ConfigResponse, amount: u128) -> u128 {
    let fees = &config.fees;
    let boundary = u128::from(fees.sol_tier_lamports);
    let rate = if amount <= boundary {
        u128::from(fees.fee_bps_below)
    } else {
        u128::from(fees.fee_bps_above)
    };
    let mut proportional = amount * rate / 10_000;
    if amount > boundary {
        let tier_fee = boundary * u128::from(fees.fee_bps_below) / 10_000;
        proportional = proportional.max(tier_fee);
    }
    let receipt_rent = u128::from(config.rent.payment_receipt);
    let network = u128::from(fees.network_fee_lamports) * MAX_SETTLE_SIGNATURES;
    let fee = proportional.saturating_sub(receipt_rent).max(network);
    // The ceiling covers the whole seller deduction, rent included.
    let ceiling = MAX_SOL_FEE_LAMPORTS.saturating_sub(receipt_rent);
    fee.min(ceiling).min(amount.saturating_sub(1))
}

/// The smallest amount the program accepts for `currency`, in base units.
///
/// SOL's minimum solves `amount > invoice rent + receipt rent + fee` with
/// `fee >= network × 2`; the fee's ceiling and tier floor keep the difference
/// monotonic, so doubling and bisection find it. A token's minimum is its floor
/// `flat + network × 2` plus one base unit, because the seller must receive
/// something and the fee must cover the floor. A token floor above the token
/// ceiling, or an unpriced flat, means the program cannot settle that currency
/// at all.
pub fn minimum_payable(config: &ConfigResponse, currency: &str) -> ApiResult<u64> {
    let currency = currency.trim().to_ascii_lowercase();
    match currency.as_str() {
        "sol" => minimum_sol(config),
        "usdc" | "eurc" => minimum_token(config, &currency),
        _ => Err(bad(format!("{currency} cannot be charged on this server"))),
    }
}

fn minimum_token(config: &ConfigResponse, currency: &str) -> ApiResult<u64> {
    let fees = &config.fees;
    let (flat, network) = if currency == "usdc" {
        (fees.flat_usdc_base_units, fees.network_fee_usdc_base_units)
    } else {
        (fees.flat_eurc_base_units, fees.network_fee_eurc_base_units)
    };
    if flat == 0 {
        return Err(bad(format!(
            "The fee for {currency} is not priced right now. Try again later."
        )));
    }
    let floor = u128::from(flat) + u128::from(network) * MAX_SETTLE_SIGNATURES;
    if floor > MAX_TOKEN_FEE_BASE_UNITS {
        return Err(bad(format!(
            "The fee floor for {currency} is above its maximum. That currency cannot take payments right now."
        )));
    }
    Ok((floor + 1) as u64)
}

fn minimum_sol(config: &ConfigResponse) -> ApiResult<u64> {
    let invoice_rent = u128::from(config.rent.payment);
    let receipt_rent = u128::from(config.rent.payment_receipt);
    let settles = |amount: u64| -> bool {
        let value = u128::from(amount);
        let fee = sol_fee(config, value);
        value > invoice_rent + receipt_rent + fee
    };
    if settles(1) {
        return Ok(1);
    }
    let mut high: u64 = 1;
    loop {
        if high == u64::MAX {
            return Err(bad(
                "No SOL price can cover this fee policy right now. Try again later.",
            ));
        }
        high = if high > u64::MAX / 2 {
            u64::MAX
        } else {
            high * 2
        };
        if settles(high) {
            break;
        }
    }
    let mut low: u64 = 0;
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if settles(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    Ok(high)
}

/// The price shown in a refusal, in whole currency units.
fn format_units(amount: u64, decimals: u32) -> String {
    let scale = 10u64.pow(decimals);
    let whole = amount / scale;
    let fraction = amount % scale;
    let mut digits = format!("{fraction:0width$}", width = decimals as usize);
    while digits.ends_with('0') {
        digits.pop();
    }
    if digits.is_empty() {
        whole.to_string()
    } else {
        format!("{whole}.{digits}")
    }
}

/// Refuses a price below the program's minimum for its currency.
pub fn ensure_price_above_floor(
    config: &ConfigResponse,
    currency: &str,
    amount: u64,
) -> ApiResult<()> {
    let minimum = minimum_payable(config, currency)?;
    if amount >= minimum {
        return Ok(());
    }
    let name = currency.trim().to_ascii_uppercase();
    let decimals = if name == "SOL" { 9 } else { 6 };
    Err(ApiError::PriceTooSmall {
        message: format!(
            "That price is too small to cover the receipt rent and network fee. The minimum {name} price is {} {name}.",
            format_units(minimum, decimals)
        ),
        currency: name.to_ascii_lowercase(),
        minimum,
        discounted: false,
    })
}

/// Refuses a discount that takes a payable price below the program's minimum.
/// The buyer would hold a code that can never settle.
pub fn ensure_discount_above_floor(
    config: &ConfigResponse,
    currency: &str,
    price: u64,
    discounted: u64,
) -> ApiResult<()> {
    ensure_price_above_floor(config, currency, price)?;
    ensure_price_above_floor(config, currency, discounted).map_err(|error| match error {
        ApiError::PriceTooSmall {
            currency, minimum, ..
        } => ApiError::PriceTooSmall {
            message: "That discount code cannot be used here: it brings the price below the smallest payment that can settle.".into(),
            currency,
            minimum,
            discounted: true,
        },
        other => other,
    })
}

/// Refuses a set of payment options when any currency is below its floor.
pub fn ensure_options_above_floor(
    config: &ConfigResponse,
    options: &[PaymentOption],
) -> ApiResult<()> {
    for option in options {
        ensure_price_above_floor(config, &option.currency, option.amount)?;
    }
    Ok(())
}

/// Reads the cluster's fee config and refuses a price below its floor. Shop
/// writes have no cluster of their own, so they pass the deployment's.
pub async fn ensure_price_above_floor_for_cluster(
    cluster: &str,
    currency: &str,
    amount: u64,
) -> ApiResult<()> {
    let config = crate::config::config_for_cluster(cluster).await?;
    ensure_price_above_floor(&config, currency, amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::test_support::sample_config;

    #[test]
    fn a_token_minimum_is_its_floor_plus_one_base_unit() {
        let config = sample_config();
        // 62,782 flat + 351 × 2 network + 1 = 63,485 USDC base units.
        assert_eq!(minimum_payable(&config, "usdc").expect("usdc"), 63_485);
        // 57,346 flat + 320 × 2 network + 1 = 57,987 EURC base units.
        assert_eq!(minimum_payable(&config, "eurc").expect("eurc"), 57_987);

        assert!(matches!(
            ensure_price_above_floor(&config, " USDC", 63_484),
            Err(ApiError::PriceTooSmall { currency, minimum: 63_485, .. }) if currency == "usdc"
        ));
        ensure_price_above_floor(&config, "usdc", 63_485).expect("the minimum settles");
        assert!(ensure_price_above_floor(&config, "eurc", 57_986).is_err());
        ensure_price_above_floor(&config, "eurc", 57_987).expect("the minimum settles");
    }

    #[test]
    fn a_token_without_a_floor_or_with_one_above_the_ceiling_is_refused() {
        let mut unpriced = sample_config();
        unpriced.fees.flat_usdc_base_units = 0;
        assert!(ensure_price_above_floor(&unpriced, "usdc", 1_000_000).is_err());

        let mut over_ceiling = sample_config();
        over_ceiling.fees.flat_usdc_base_units = MAX_TOKEN_FEE_BASE_UNITS as u64;
        assert!(ensure_price_above_floor(&over_ceiling, "usdc", 1_000_000).is_err());
    }

    #[test]
    fn a_sol_minimum_covers_both_rents_and_the_network_fee() {
        let config = sample_config();
        // 350,200 invoice rent + 453,200 receipt rent + 5,000 × 2 network fee
        // = 813,400; the split requires the price to be strictly larger.
        assert_eq!(minimum_payable(&config, "sol").expect("sol"), 813_401);
        assert!(ensure_price_above_floor(&config, "sol", 813_400).is_err());
        ensure_price_above_floor(&config, "sol", 813_401).expect("the minimum settles");
    }

    #[test]
    fn a_sol_fee_at_the_ceiling_leaves_room_for_the_receipt_rent() {
        let config = sample_config();
        let rent = u128::from(config.rent.payment_receipt);
        // 20 SOL at the 1% band is 0.2 SOL, past the ceiling; the whole
        // deduction is 0.1 SOL, so the fee above the rent is that less the rent.
        let fee = sol_fee(&config, 20_000_000_000);
        assert_eq!(fee, MAX_SOL_FEE_LAMPORTS - rent);
        assert_eq!(fee + rent, MAX_SOL_FEE_LAMPORTS);
    }

    #[test]
    fn every_option_must_clear_its_own_floor() {
        let config = sample_config();
        let options = vec![
            PaymentOption {
                currency: "sol".into(),
                mint: String::new(),
                decimals: 9,
                amount: 813_401,
                payment_pda: "pda".into(),
            },
            PaymentOption {
                currency: "usdc".into(),
                mint: "mint".into(),
                decimals: 6,
                amount: 63_485,
                payment_pda: "pda".into(),
            },
        ];
        ensure_options_above_floor(&config, &options).expect("both clear their floors");
        let mut low = options;
        low[1].amount = 63_484;
        assert!(ensure_options_above_floor(&config, &low).is_err());
    }
}
