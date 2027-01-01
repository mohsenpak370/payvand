//! Small pieces both payment paths need: the calendar month a budget resets
//! on, the fee a settlement owes, and the treasury moves that pay for it.

use anchor_lang::prelude::*;

use crate::constants::{
    MAX_NETWORK_FEE_BASE_UNITS, MAX_NETWORK_FEE_LAMPORTS, MAX_SETTLE_SIGNATURES,
    MAX_SOL_FEE_LAMPORTS, MAX_SOL_PRICE_MICROS, MAX_TOKEN_FEE_BASE_UNITS, MICROS,
    MINT_DECIMALS_OFFSET, MIN_SESSION_FEE_FLOAT, PRICE_ANCHOR_BAND_BPS, SIGNATURE_FEE_LAMPORTS,
    TREASURY_SEED,
};
use crate::errors::PaymentError;
use crate::state::{Config, FeeMode, FeePolicy};

/// `year * 12 + month` (month 1-based) for the current clock, so a monthly
/// allowance resets on a real calendar-month boundary rather than every 30
/// days. Howard Hinnant's civil-from-days, without pulling in a date crate.
pub fn current_month_index() -> Result<u64> {
    let ts = Clock::get()?.unix_timestamp.max(0) as u64;
    let z = (ts / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    Ok(year as u64 * 12 + month as u64)
}

/// The fee a settlement of `amount` owes under `config`.
///
/// `mint` is `None` on the SOL paths and the invoice's mint on the token ones.
/// The rate is chosen by the size of the amount and applies to the whole of it:
/// an amount at or below the currency's boundary pays `fee_bps_below` on the
/// whole amount, and one above it pays `fee_bps_above` on the whole amount. The
/// fee at the boundary is a floor above it, so the price never pays less after
/// crossing the boundary: with 100/50 bps the fee stays flat at 0.001 SOL from
/// 0.1 to 0.2 SOL (or 0.1 USDC/EURC from 10 to 20) and then grows at 0.5% of
/// the whole price.
///
/// The floor is what the payment costs us, expressed in the currency the seller
/// is charged in: the permanent record's rent plus the network fee we paid.
///
/// A token seller cannot be charged lamports, so both costs are the currency's
/// `flat` and `network_fee_*_base_units`, the treasury funds them in SOL, and the
/// fee is the larger of that sum and the percentage. A payment too small for the
/// percentage but still above that floor is charged exactly the costs and nothing
/// else, and the treasury neither loses on it nor takes a margin for it. A
/// payment below the floor is refused by the token split (`InvoiceTooSmall`)
/// instead of charging less than the record and network costs. A payment big
/// enough for the percentage to cover them is charged the percentage, and the
/// difference is the protocol's revenue.
///
/// A SOL seller is charged in lamports, so its two costs are the marker's rent
/// (`receipt_rent`, paid straight to the marker by the sponsor) and
/// `network_fee_lamports`; the floor is their sum, applied the only way a lamport
/// amount can carry it — by taking both off the percentage. `fee` is therefore
/// the seller's deduction above the marker's rent, and the settlement splits it
/// into the sponsor's reimbursement and the platform's margin.
///
/// The result is capped twice. `MAX_SOL_FEE_LAMPORTS` (0.1 SOL) or
/// `MAX_TOKEN_FEE_BASE_UNITS` (10 USDC/EURC) is the ceiling a percentage fee may
/// reach, so a large invoice pays a plausibly-sized fee rather than a slice of
/// itself that keeps growing — the ceiling is applied last, after the rate and
/// the rent, so nothing can carry the fee past it. On SOL the ceiling covers the
/// seller's whole deduction: the fee above the marker's rent is capped at the
/// ceiling less that rent, so the receipt's rent comes out of the 0.1 SOL rather
/// than sitting on top of it. Then
/// `amount - 1` keeps the guard on the price (`amount > rent + fee`) from being
/// satisfiable by taking the whole invoice; that one is a safety net, not a
/// policy.
pub fn fee_for(
    config: &Config,
    amount: u64,
    mint: Option<&Pubkey>,
    receipt_rent: u64,
) -> Result<u64> {
    fee_for_signatures(config, amount, mint, receipt_rent, 1)
}

/// The token floor a settlement of `mint` must cover, in the mint's base units:
/// the permanent receipt's flat plus the network fee of every signature. A mint
/// the policy does not price has no floor, matching `fee_for_signatures`.
pub(crate) fn token_floor(config: &Config, mint: &Pubkey, signatures: u64) -> Result<u64> {
    let policy = &config.policy;
    let signatures = signatures.max(1) as u128;
    let (flat, network) = if *mint == policy.usdc_mint {
        (
            policy.flat_usdc_base_units as u128,
            policy.network_fee_usdc_base_units as u128,
        )
    } else if *mint == policy.eurc_mint {
        (
            policy.flat_eurc_base_units as u128,
            policy.network_fee_eurc_base_units as u128,
        )
    } else {
        (0u128, 0u128)
    };
    let network = network
        .checked_mul(signatures)
        .ok_or(PaymentError::FeeOverflow)?;
    let floor = flat.checked_add(network).ok_or(PaymentError::FeeOverflow)?;
    u64::try_from(floor).map_err(|_| PaymentError::FeeOverflow.into())
}

/// The network fee a settlement of `signatures` signatures costs, and therefore
/// what it charges the seller and refunds the sponsor.
///
/// `FeePolicy::network_fee_lamports` is one signature's cost. A settle that a
/// sponsor signs as fee payer carries two — the payer's and the sponsor's — and
/// one that pays its own way carries one, so the cost is multiplied rather than
/// guessed. Charging and refunding the same number is what keeps a refund from
/// handing back more lamports than the path spent.
pub fn fee_for_signatures(
    config: &Config,
    amount: u64,
    mint: Option<&Pubkey>,
    receipt_rent: u64,
    signatures: u64,
) -> Result<u64> {
    let policy = &config.policy;
    let signatures = signatures.max(1);
    let (boundary, flat, network) = match mint {
        // The SOL floor's two terms are both lamports, added after the rate is
        // taken down by the marker's rent rather than before it.
        None => (
            policy.sol_tier_lamports as u128,
            0u128,
            (policy.network_fee_lamports as u128)
                .checked_mul(signatures as u128)
                .ok_or(PaymentError::FeeOverflow)?,
        ),
        Some(mint) if *mint == policy.usdc_mint => (
            policy.token_tier_base_units as u128,
            policy.flat_usdc_base_units as u128,
            (policy.network_fee_usdc_base_units as u128)
                .checked_mul(signatures as u128)
                .ok_or(PaymentError::FeeOverflow)?,
        ),
        Some(mint) if *mint == policy.eurc_mint => (
            policy.token_tier_base_units as u128,
            policy.flat_eurc_base_units as u128,
            (policy.network_fee_eurc_base_units as u128)
                .checked_mul(signatures as u128)
                .ok_or(PaymentError::FeeOverflow)?,
        ),
        // A mint the policy does not price has no live conversion to charge a
        // lamport cost in, so it pays the percentage alone.
        Some(_) => (policy.token_tier_base_units as u128, 0u128, 0u128),
    };

    let amount = amount as u128;
    let rate = if amount <= boundary {
        policy.fee_bps_below as u128
    } else {
        policy.fee_bps_above as u128
    };
    let mut proportional = amount.checked_mul(rate).ok_or(PaymentError::FeeOverflow)? / 10_000;
    if amount > boundary {
        let tier_fee = boundary
            .checked_mul(policy.fee_bps_below as u128)
            .ok_or(PaymentError::FeeOverflow)?
            / 10_000;
        proportional = proportional.max(tier_fee);
    }

    let fee = match mint {
        // The floor is everything the payment costs us, in this mint's units:
        // the record's rent and the network fee the sponsor paid.
        Some(_) => proportional.max(flat.saturating_add(network)),
        // The rent is already off the percentage (the seller pays it to the
        // marker through this same split), so the fee only has to carry the
        // network fee from here.
        None => proportional
            .saturating_sub(receipt_rent as u128)
            .max(network),
    };
    let ceiling = match mint {
        // The SOL ceiling is the whole seller deduction, which includes the
        // marker's rent paid beside `fee` in the split.
        None => MAX_SOL_FEE_LAMPORTS.saturating_sub(receipt_rent) as u128,
        Some(_) => MAX_TOKEN_FEE_BASE_UNITS as u128,
    };
    Ok(fee.min(ceiling).min(amount.saturating_sub(1)) as u64)
}

/// Refuses an invoice whose mint has no floor in the fee policy.
///
/// `fee_for_signatures` can only charge a record's cost in a currency the
/// policy has a flat for, and only the two mints named there have one. Any other
/// mint would settle with a floor of zero: the treasury would advance the
/// marker's rent and the sponsor's network fee and charge the seller nothing for
/// them, so every such settlement would be a payout from the pool. Nothing else
/// restricts the mint a caller may name, so this is where it is restricted.
///
/// A named mint with a zero flat is refused for the same reason. The flats are
/// price-derived: `migrate_config` zeroes them until the admin anchors a price,
/// and `update_config` writes whatever policy it is handed, so "named" is not
/// the same as "priced". The two errors stay apart because the fixes differ —
/// an admin adds the mint, or anchors its price.
pub fn ensure_priced_mint(config: &Config, mint: &Pubkey) -> Result<()> {
    let policy = &config.policy;
    let flat = if *mint == policy.usdc_mint {
        policy.flat_usdc_base_units
    } else if *mint == policy.eurc_mint {
        policy.flat_eurc_base_units
    } else {
        return Err(PaymentError::MintNotPriced.into());
    };
    require!(flat > 0, PaymentError::FeeNotPriced);
    Ok(())
}

/// The decimals of the mint an invoice is priced in.
///
/// Every token context keeps its mint an `UncheckedAccount`, so that an
/// unsupported mint is refused with the program's own error instead of Anchor's
/// generic deserialization failure — which means the transfer CPIs cannot read
/// decimals from a checked account, and this is the one place they do. Both
/// token programs keep the base mint layout, `SPL_MINT_LEN` already pins the
/// length, and `MINT_DECIMALS_OFFSET` is where `decimals` sits in it.
pub fn mint_decimals(mint: &UncheckedAccount) -> Result<u8> {
    let data = mint.try_borrow_data()?;
    data.get(MINT_DECIMALS_OFFSET)
        .copied()
        .ok_or_else(|| error!(PaymentError::Token2022Unsupported))
}

/// The flat a marker's rent implies at a SOL price in micros, in the mint's base
/// units.
///
/// `receipt_rent` lamports are `receipt_rent / 1e9` SOL, which at
/// `price_micros` a unit is `receipt_rent * price_micros / 1e9` whole units, and
/// a six-decimal stablecoin is a million base units a unit — so the two
/// millions cancel and nothing else has to be assumed about the mint. That last
/// step is why only the named, six-decimal currencies carry a flat.
pub fn flat_for_rent(receipt_rent: u64, price_micros: u64) -> Result<u64> {
    let product = (receipt_rent as u128)
        .checked_mul(price_micros as u128)
        .ok_or(PaymentError::FeeOverflow)?;
    let flat = product / (MICROS * 1_000);
    u64::try_from(flat).map_err(|_| PaymentError::FeeOverflow.into())
}

/// A price `refresh_fee_price` will accept: positive, and under a ceiling that
/// only a unit mistake would cross.
pub fn validate_price(price_micros: u64) -> Result<()> {
    require!(
        price_micros > 0 && price_micros <= MAX_SOL_PRICE_MICROS,
        PaymentError::InvalidFeePrice
    );
    Ok(())
}

/// Refuses a price whose implied token floor would cross the fee ceiling.
///
/// The floor a token seller pays is `flat + network_fee_base_units * signatures`
/// and the ceiling is `MAX_TOKEN_FEE_BASE_UNITS`; the fee is the smaller of the
/// two, so once the floor passes the ceiling the seller is undercharged for the
/// record the treasury forwarded and the difference comes out of the pool on
/// every settlement. Both terms are priced from one SOL price, so bounding the
/// sum is bounding the price: the caller passes the rent and the network fee it
/// is about to re-peg, and this is the price past which the two no longer fit.
/// The sum uses `MAX_SETTLE_SIGNATURES`, because a relayer settle carries two.
///
/// The bound is reached only at an implausible price — at the cluster's 6,960
/// lamports a byte the cap allows a SOL worth thousands of dollars — so a refusal
/// here is a unit mistake, the same class as `validate_price`'s own ceiling.
pub fn validate_price_fits_ceiling(
    receipt_rent: u64,
    network_fee_lamports: u64,
    price_micros: u64,
) -> Result<()> {
    let cost =
        receipt_rent.saturating_add(network_fee_lamports.saturating_mul(MAX_SETTLE_SIGNATURES));
    require!(
        flat_for_rent(cost, price_micros)? <= MAX_TOKEN_FEE_BASE_UNITS,
        PaymentError::InvalidFeePrice
    );
    Ok(())
}

/// Bounds a permissionless refresh against the admin's anchor price.
///
/// The band is measured from `anchor_micros`, the price the admin wrote, and
/// never from the flat the last refresh left behind. That is the whole point: a
/// band relative to the current flat can be walked, one call per cooldown, so a
/// caller could ratchet the flats until the record fee no longer matched the rent
/// the treasury refunds. Anchored, every accepted price lies in the same window
/// and the flats it writes stay within `PRICE_ANCHOR_BAND_BPS` of the admin's
/// price however many refreshes run.
///
/// An anchor of zero means the admin has not priced this deployment yet, and
/// nothing may be written against it.
pub fn ensure_anchor_band(anchor_micros: u64, price_micros: u64) -> Result<()> {
    require!(anchor_micros > 0, PaymentError::InvalidFeePrice);
    let anchor = anchor_micros as u128;
    let price = price_micros as u128;
    let low = anchor * (10_000 - PRICE_ANCHOR_BAND_BPS as u128) / 10_000;
    let high = anchor * (10_000 + PRICE_ANCHOR_BAND_BPS as u128) / 10_000;
    require!(price >= low && price <= high, PaymentError::InvalidFeePrice);
    Ok(())
}

/// Refuses a fee mode the settle paths do not implement.
///
/// `BuyerPays` is accepted by the enum but refused by every split function, so
/// a config written with it could not settle a single payment. Refusing it where
/// the policy is written makes the mistake fail in the admin's own transaction
/// instead of in the first buyer's.
pub fn validate_fee_mode(fee_mode: FeeMode) -> Result<()> {
    require!(
        fee_mode == FeeMode::SellerPays,
        PaymentError::FeeModeUnsupported
    );
    Ok(())
}

/// Policy validation shared by `initialize_config`, `update_config` and
/// `migrate_config`.
pub fn validate_fee_policy(policy: &FeePolicy) -> Result<()> {
    require!(
        policy.fee_bps_below <= 10_000 && policy.fee_bps_above <= 10_000,
        PaymentError::InvalidFeeBps
    );
    // The network fee is a cost the sponsor pays and the settlement refunds, so
    // a policy below one signature's base fee would refund less than the fee
    // payer spent and every sponsored settle would lose the difference. The
    // upper bound is the mirror guard against a mistyped unit; together they say
    // the field is a signature's worth of lamports, not a fraction or a multiple
    // of a SOL.
    require!(
        policy.network_fee_lamports >= SIGNATURE_FEE_LAMPORTS,
        PaymentError::InvalidNetworkFee
    );
    require!(
        policy.network_fee_lamports <= MAX_NETWORK_FEE_LAMPORTS
            && policy.network_fee_usdc_base_units <= MAX_NETWORK_FEE_BASE_UNITS
            && policy.network_fee_eurc_base_units <= MAX_NETWORK_FEE_BASE_UNITS,
        PaymentError::InvalidNetworkFee
    );
    Ok(())
}

/// The session float's floor, shared by the same three instructions.
pub fn validate_session_float(session_fee_float: u64) -> Result<()> {
    require!(
        session_fee_float >= MIN_SESSION_FEE_FLOAT,
        PaymentError::InvalidSessionFloat
    );
    Ok(())
}

/// Refuses to settle unless the treasury can fund the records it is about to
/// refund and keep its own rent-exempt minimum, so a settle never leaves the
/// treasury short.
///
/// Only the token paths call this since revision 23: a token settlement cannot
/// charge its non-signing seller lamports, so the treasury still funds the
/// marker's rent there. The SOL paths pay it out of the seller's proceeds and
/// ask the treasury for nothing.
pub fn ensure_treasury_funded(treasury: &AccountInfo, receipt_rent: u64) -> Result<()> {
    let floor = Rent::get()?.minimum_balance(0);
    require!(
        treasury.lamports() >= receipt_rent.saturating_add(floor),
        PaymentError::TreasuryUnderfunded
    );
    Ok(())
}

/// Moves lamports out of the treasury. The treasury is a system account, so the
/// program cannot subtract its lamports directly; it signs a system transfer
/// with the seed it was derived from instead.
pub fn pay_from_treasury<'info>(
    treasury: &AccountInfo<'info>,
    destination: &AccountInfo<'info>,
    amount: u64,
    bump: u8,
) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    anchor_lang::system_program::transfer(
        CpiContext::new_with_signer(
            anchor_lang::system_program::ID,
            anchor_lang::system_program::Transfer {
                from: treasury.clone(),
                to: destination.clone(),
            },
            &[&[TREASURY_SEED, &[bump][..]]],
        ),
        amount,
    )
}
