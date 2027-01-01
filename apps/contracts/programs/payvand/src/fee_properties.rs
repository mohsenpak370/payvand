//! Property tests for the fee arithmetic: the bounds every settlement must meet
//! at any amount and under any policy the admin can write.
//!
//! They run in `cargo test` with no validator and no network, over a
//! deterministic pseudo-random grid, so the same policies and amounts run every
//! time and a failure reproduces without a seed to hunt for. The two ceilings
//! below are written out as the product's numbers rather than read from the
//! program's constants: raising a constant past them fails as loudly as
//! lowering one below the floor.
//!
//! The properties are the ones a mistake in the cap, the ceiling or the floor
//! would break: `fee <= amount - 1` (no settlement may take the whole invoice),
//! `fee + receipt rent <= ceiling` on SOL and `fee <= ceiling` on tokens, the fee
//! never falls as the amount grows across the tier boundary or anywhere else, a
//! priced mint's fee covers its floor wherever the amount can carry it, a token
//! split refuses a price below that floor, and the SOL split hands out exactly
//! the price.

use anchor_lang::prelude::*;

use crate::constants::*;
use crate::helpers::{fee_for_signatures, flat_for_rent, validate_price_fits_ceiling};
use crate::instructions::sol::settle::split::settle_split_with_rents;
use crate::instructions::token::token_split_with_rents;
use crate::state::{Config, FeeMode, FeePolicy};

/// 0.1 SOL: the most a SOL settlement may deduct from the seller, rent included.
const SOL_CEILING: u64 = 100_000_000;
/// 10 USDC or 10 EURC, in six-decimal base units: the same ceiling in a token.
const TOKEN_CEILING: u64 = 10_000_000;

/// A linear congruential sequence. It is not cryptographic — it only has to
/// spread the cases across the policy and amount ranges, the same way every run.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn in_range(&mut self, low: u64, high: u64) -> u64 {
        low + self.next() % (high - low + 1)
    }
}

/// A policy `update_config` would accept: rates inside `0..=10_000`, a network
/// fee of at least one signature and at most its ceiling, and flats and token
/// network fees that together cannot pass the token ceiling.
fn policy_from(generator: &mut Generator) -> FeePolicy {
    FeePolicy {
        fee_bps_below: generator.in_range(0, 10_000) as u16,
        fee_bps_above: generator.in_range(0, 10_000) as u16,
        sol_tier_lamports: generator.in_range(0, 200_000_000),
        token_tier_base_units: generator.in_range(0, 20_000_000),
        flat_usdc_base_units: generator.in_range(0, 8_000_000),
        flat_eurc_base_units: generator.in_range(0, 8_000_000),
        usdc_mint: Pubkey::new_unique(),
        eurc_mint: Pubkey::new_unique(),
        network_fee_lamports: generator.in_range(SIGNATURE_FEE_LAMPORTS, MAX_NETWORK_FEE_LAMPORTS),
        network_fee_usdc_base_units: generator.in_range(0, MAX_NETWORK_FEE_BASE_UNITS),
        network_fee_eurc_base_units: generator.in_range(0, MAX_NETWORK_FEE_BASE_UNITS),
    }
}

fn config_with(policy: FeePolicy) -> Config {
    Config {
        admin: Pubkey::new_unique(),
        policy,
        fee_mode: FeeMode::SellerPays,
        session_fee_float: SESSION_FEE_FLOAT,
        flats_updated_at: 0,
        bump: 255,
        treasury_bump: 254,
        version: CONFIG_VERSION,
    }
}

fn fee(config: &Config, amount: u64, mint: Option<&Pubkey>, rent: u64, signatures: u64) -> u64 {
    fee_for_signatures(config, amount, mint, rent, signatures)
        .expect("a grid amount and policy are well inside u128")
}

/// The amounts a SOL invoice can carry: both ends of the range, the boundary
/// and its neighbours, and a sample of the space between.
fn sol_amounts(generator: &mut Generator, boundary: u64) -> Vec<u64> {
    let mut amounts = vec![
        1,
        2,
        5_000,
        1_000_000,
        1_000_000_000,
        100 * 1_000_000_000,
        1_000 * 1_000_000_000,
        boundary.saturating_sub(1).max(1),
        boundary.max(1),
        boundary.saturating_add(1).max(1),
        boundary.saturating_mul(2).saturating_sub(1).max(1),
        boundary.saturating_mul(2).max(1),
        boundary.saturating_mul(2).saturating_add(1),
    ];
    for _ in 0..6 {
        amounts.push(generator.in_range(1, 1_000 * 1_000_000_000));
    }
    amounts
}

/// The same for a token invoice, in base units.
fn token_amounts(generator: &mut Generator, boundary: u64) -> Vec<u64> {
    let mut amounts = vec![
        1,
        2,
        89_400,
        TOKEN_CEILING,
        TOKEN_CEILING + 1,
        boundary.saturating_sub(1).max(1),
        boundary.max(1),
        boundary.saturating_add(1).max(1),
        boundary.saturating_mul(2).saturating_sub(1).max(1),
        boundary.saturating_mul(2).max(1),
        boundary.saturating_mul(2).saturating_add(1),
    ];
    for _ in 0..6 {
        amounts.push(generator.in_range(1, TOKEN_CEILING));
    }
    amounts
}

#[test]
fn the_fee_never_breaks_its_bounds() {
    let rent = Rent::default();
    let receipt_rent = rent.minimum_balance(PAYMENT_RECEIPT_SPACE);
    let payment_rent = rent.minimum_balance(PAYMENT_SPACE);
    let mut generator = Generator(0x5eed);

    for case in 0..40 {
        let policy = policy_from(&mut generator);
        let config = config_with(policy);
        let unpriced = Pubkey::new_unique();

        for signatures in [1, 2] {
            let network = policy.network_fee_lamports * signatures;
            for amount in sol_amounts(&mut generator, policy.sol_tier_lamports) {
                let charged = fee(&config, amount, None, receipt_rent, signatures);
                assert!(
                    charged <= amount.saturating_sub(1),
                    "C1: case {case}, {amount} lamports charged {charged}"
                );
                assert!(
                    charged.saturating_add(receipt_rent) <= SOL_CEILING,
                    "C4: case {case}, {amount} lamports charged {charged} plus rent {receipt_rent}"
                );
                assert!(
                    charged <= fee(&config, amount + 1, None, receipt_rent, signatures),
                    "monotonic: case {case}, {amount} lamports"
                );
                // The floor is the network fee; the rent is already off the
                // percentage. It applies only while the price can carry it.
                if amount > network {
                    assert!(
                        charged >= network,
                        "floor: case {case}, {amount} lamports charged {charged}, network {network}"
                    );
                }

                let Ok(split) = settle_split_with_rents(
                    &config,
                    amount,
                    signatures,
                    payment_rent,
                    receipt_rent,
                ) else {
                    continue;
                };
                let distributed =
                    split.to_seller as u128 + split.to_sponsor as u128 + split.to_treasury as u128;
                assert_eq!(
                    distributed, amount as u128,
                    "split: case {case}, {amount} lamports"
                );
                assert_eq!(split.to_treasury + network, split.fee);
            }

            for mint in [policy.usdc_mint, policy.eurc_mint] {
                let flat = if mint == policy.usdc_mint {
                    policy.flat_usdc_base_units
                } else {
                    policy.flat_eurc_base_units
                };
                let network_fee = if mint == policy.usdc_mint {
                    policy.network_fee_usdc_base_units
                } else {
                    policy.network_fee_eurc_base_units
                } * signatures;
                let floor = flat.saturating_add(network_fee);

                for amount in token_amounts(&mut generator, policy.token_tier_base_units) {
                    let charged = fee(&config, amount, Some(&mint), receipt_rent, signatures);
                    assert!(
                        charged <= amount.saturating_sub(1),
                        "C1: case {case}, {amount} base units charged {charged}"
                    );
                    assert!(
                        charged <= TOKEN_CEILING,
                        "C4: case {case}, {amount} base units charged {charged}"
                    );
                    assert!(
                        charged <= fee(&config, amount + 1, Some(&mint), receipt_rent, signatures),
                        "monotonic: case {case}, {amount} base units"
                    );
                    if amount > floor {
                        assert!(
                            charged >= floor,
                            "floor: case {case}, {amount} base units charged {charged}, floor {floor}"
                        );
                    }

                    let Ok(split) = token_split_with_rents(
                        &config,
                        amount,
                        &mint,
                        signatures,
                        payment_rent,
                        receipt_rent,
                    ) else {
                        continue;
                    };
                    assert!(
                        split.fee >= floor && split.fee < amount,
                        "split: case {case}, {amount} base units charged {}, floor {floor}",
                        split.fee
                    );
                    assert_eq!(
                        split.refund,
                        payment_rent
                            .saturating_add(receipt_rent)
                            .saturating_add(policy.network_fee_lamports * signatures)
                    );
                }
            }

            // A mint the policy does not price pays no floor, and the ceiling and
            // the cap still hold.
            for amount in token_amounts(&mut generator, policy.token_tier_base_units) {
                let charged = fee(&config, amount, Some(&unpriced), receipt_rent, signatures);
                assert!(
                    charged <= amount.saturating_sub(1),
                    "C1: unpriced, case {case}, {amount} base units charged {charged}"
                );
                assert!(
                    charged <= TOKEN_CEILING,
                    "C4: unpriced, case {case}, {amount} base units charged {charged}"
                );
            }
        }
    }
}

/// The price ceiling protects the largest floor a token settle can carry:
/// the receipt's flat plus two signatures of network fee.
#[test]
fn the_price_ceiling_counts_two_signatures_of_network_fee() {
    let receipt_rent = 453_200u64;
    let network_fee = 5_000u64;
    let cost = receipt_rent + network_fee * MAX_SETTLE_SIGNATURES;
    let max_price = ((MAX_TOKEN_FEE_BASE_UNITS as u128 + 1) * 1_000_000_000 - 1) / cost as u128;
    let max_price = u64::try_from(max_price).expect("fits in u64");

    assert!(validate_price_fits_ceiling(receipt_rent, network_fee, max_price).is_ok());
    assert!(validate_price_fits_ceiling(receipt_rent, network_fee, max_price + 1).is_err());
    // The old one-signature sum would have accepted the next price.
    let one_signature = receipt_rent + network_fee;
    assert!(flat_for_rent(one_signature, max_price + 1).expect("fits") <= MAX_TOKEN_FEE_BASE_UNITS);
}

/// A token price below its record floor is refused by the split instead of
/// charging a fee that cannot repay the receipt rent and the network fee.
#[test]
fn the_token_split_refuses_a_price_below_its_floor() {
    let mut generator = Generator(0xf00d);
    let mut policy = policy_from(&mut generator);
    policy.fee_bps_below = 200;
    policy.fee_bps_above = 200;
    policy.token_tier_base_units = 10_000_000;
    policy.flat_usdc_base_units = 89_400;
    policy.network_fee_usdc_base_units = 2_000;
    let config = config_with(policy);
    let mint = policy.usdc_mint;
    let payment_rent = 350_200;
    let receipt_rent = 453_200;

    for signatures in [1, 2] {
        let floor = 89_400 + 2_000 * signatures;
        assert!(
            token_split_with_rents(
                &config,
                floor,
                &mint,
                signatures,
                payment_rent,
                receipt_rent,
            )
            .is_err(),
            "a price equal to the floor must be refused"
        );
        let split = token_split_with_rents(
            &config,
            floor + 1,
            &mint,
            signatures,
            payment_rent,
            receipt_rent,
        )
        .expect("one base unit over the floor carries the costs and leaves the seller one");
        assert_eq!(split.fee, floor);
    }
}
