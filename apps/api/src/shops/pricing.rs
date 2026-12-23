//! Converting a cart's total from the shop's pricing currency into each
//! currency the shop accepts for payment.
//!
//! EURC is the anchor (one euro), USDC is a dollar and SOL moves with the
//! market. The app already reads the two rates the subscription uses — euro per
//! SOL and dollars per euro — so every conversion goes through the euro and
//! rounds up: a payment must cover the listed price rather than shave a base
//! unit off it.

use crate::subscription::Rates;

const LAMPORTS_PER_SOL: f64 = 1_000_000_000.0;
const TOKEN_SCALE: f64 = 1_000_000.0;

/// One currency's value in euro, in whole units, from a base-unit amount.
fn eur_value(amount: u64, currency: &str, rates: &Rates) -> Option<f64> {
    let units = amount as f64;
    match currency {
        "sol" => Some(units / LAMPORTS_PER_SOL * rates.eur_per_sol),
        "usdc" => Some(units / TOKEN_SCALE / rates.usd_per_eur),
        "eurc" => Some(units / TOKEN_SCALE),
        _ => None,
    }
}

/// An amount of euro in the target currency's base units, rounded up so the
/// seller receives at least the listed value.
fn units_from_eur(eur: f64, currency: &str, rates: &Rates) -> Option<u64> {
    let units = match currency {
        "sol" => eur / rates.eur_per_sol * LAMPORTS_PER_SOL,
        "usdc" => eur * rates.usd_per_eur * TOKEN_SCALE,
        "eurc" => eur * TOKEN_SCALE,
        _ => return None,
    };
    if !units.is_finite() || units <= 0.0 {
        return None;
    }
    let rounded = units.ceil();
    if rounded >= u64::MAX as f64 {
        Some(u64::MAX)
    } else {
        Some((rounded as u64).max(1))
    }
}

/// Converts an amount between two of the app's currencies. The same currency
/// needs no rate and returns the amount unchanged; a different currency needs
/// the live rates and returns `None` without them rather than guessing.
pub fn convert_amount(amount: u64, from: &str, to: &str, rates: Option<&Rates>) -> Option<u64> {
    if from == to {
        return Some(amount);
    }
    let rates = rates?;
    let eur = eur_value(amount, from, rates)?;
    units_from_eur(eur, to, rates)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates(eur_per_sol: f64, usd_per_eur: f64) -> Rates {
        Rates {
            eur_per_sol,
            usd_per_eur,
            fetched_at: 0,
        }
    }

    #[test]
    fn the_same_currency_keeps_the_exact_amount() {
        assert_eq!(
            convert_amount(12_000_000, "usdc", "usdc", None),
            Some(12_000_000)
        );
    }

    #[test]
    fn converts_between_stablecoins_and_sol_and_rounds_up() {
        // €1 = $1.08, 1 SOL = €100.
        let read = rates(100.0, 1.08);
        // 10 EURC = €10 = 10.80 USDC.
        assert_eq!(
            convert_amount(10_000_000, "eurc", "usdc", Some(&read)),
            Some(10_800_000)
        );
        // $10.80 = €10, so EURC comes back at par.
        assert_eq!(
            convert_amount(10_800_000, "usdc", "eurc", Some(&read)),
            Some(10_000_000)
        );
        // €10 at €100 per SOL is 0.1 SOL.
        assert_eq!(
            convert_amount(10_000_000, "eurc", "sol", Some(&read)),
            Some(100_000_000)
        );
        // A fractional base unit rounds up, never down.
        let odd = convert_amount(1, "usdc", "eurc", Some(&read));
        assert_eq!(odd, Some(1));
        assert_eq!(convert_amount(3, "usdc", "eurc", Some(&read)), Some(3));
    }

    #[test]
    fn needs_a_rate_only_when_the_currencies_differ() {
        assert_eq!(convert_amount(5, "sol", "usdc", None), None);
        assert_eq!(convert_amount(5, "sol", "sol", None), Some(5));
    }
}
