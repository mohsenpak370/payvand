//! The invoice a QR code carries: decoding it, proving it was not edited, and
//! pricing what the buyer actually pays.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;
use std::str::FromStr;

use crate::discounts::{discounted_lamports, resolve_for_seller};
use crate::payments::{
    bad, mint_for, parse_pubkey, ApiError, ApiResult, PaymentDiscount, PaymentOption, MAX_MEMO_LEN,
    MAX_OPTIONS, PAYMENT_SEED, PAYVAND_PROGRAM_ID, QR_PAYLOAD_VERSION, SOL_CURRENCY, SOL_DECIMALS,
    STABLE_DECIMALS, TOKEN_PAYMENT_SEED,
};

/// The invoice a QR code hands out. Unknown fields in the token are ignored,
/// so the web app can add detail without breaking an older API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invoice {
    pub v: u8,
    pub id: String,
    pub seller: String,
    pub reference: String,
    pub amount_lamports: u64,
    #[serde(default)]
    pub memo: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The seller's account, when the code carries one. A hint for the buyer's
    /// screen — "this seller offers codes", nothing more. It prices nothing:
    /// the account is looked up from `seller`, which `verify()` has proven.
    #[serde(default)]
    pub seller_user: Option<String>,
    /// A code the invoice carries. Its percentage is never taken from the
    /// token: a buyer can edit a QR, so the code is re-priced server-side.
    #[serde(default)]
    pub discount: Option<PaymentDiscount>,
    /// Every currency the invoice accepts, each bound to its own address.
    /// Absent on a SOL-only code, whose `id` and `amount_lamports` say it all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<PaymentOption>,
    pub cluster: String,
}

/// One currency a wallet can pay the invoice in: the price and the mint are
/// taken from the verified option, and the mint from the cluster's own list,
/// never from the code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charge {
    /// `sol`, `usdc` or `eurc`.
    pub currency: String,
    /// `None` is native SOL.
    pub mint: Option<Pubkey>,
    pub decimals: u8,
    /// The full price in the currency's base units, before any discount.
    pub amount: u64,
}

impl Charge {
    /// `SOL`, `USDC`, `EURC` — what the wallet shows beside the number.
    pub fn symbol(&self) -> String {
        self.currency.to_ascii_uppercase()
    }

    /// `1.5 USDC` — an amount in this currency, without trailing zeroes.
    pub fn format(&self, amount: u64) -> String {
        format!("{} {}", format_units(amount, self.decimals), self.symbol())
    }
}

/// Decodes the base64url token from the QR path back into an invoice.
pub fn decode_invoice(token: &str) -> ApiResult<Invoice> {
    let bytes = URL_SAFE_NO_PAD
        .decode(token.trim_end_matches('='))
        .map_err(|_| bad("This is not a Payvand payment code."))?;
    let text = String::from_utf8(bytes).map_err(|_| bad("This is not a Payvand payment code."))?;
    parse_invoice(&text)
}

/// Reads an invoice's JSON and proves its details belong together.
pub(super) fn parse_invoice(text: &str) -> ApiResult<Invoice> {
    let invoice: Invoice =
        serde_json::from_str(text).map_err(|_| bad("This is not a Payvand payment code."))?;

    if invoice.v != QR_PAYLOAD_VERSION {
        return Err(bad("This payment code version is not supported."));
    }
    if invoice.memo.len() > MAX_MEMO_LEN {
        return Err(bad("This payment code has an overlong memo."));
    }
    // Proves the address and the full price were not edited apart.
    invoice.verify()?;

    Ok(invoice)
}

impl Invoice {
    pub(super) fn seller(&self) -> ApiResult<Pubkey> {
        parse_pubkey(&self.seller, "seller")
    }

    pub(super) fn reference(&self) -> ApiResult<Pubkey> {
        parse_pubkey(&self.reference, "reference")
    }

    /// Every currency this code can be paid in, read from the code and checked
    /// against what the program settles: a code made before currencies existed
    /// is one SOL price. The mint comes from the cluster's list for the
    /// currency, so an option cannot point the settle at a mint of its own.
    fn charges(&self) -> ApiResult<Vec<(Charge, &str)>> {
        if self.options.is_empty() {
            if self.amount_lamports == 0 {
                return Err(bad("This payment code has no price."));
            }
            let sol = Charge {
                currency: SOL_CURRENCY.to_string(),
                mint: None,
                decimals: SOL_DECIMALS,
                amount: self.amount_lamports,
            };
            return Ok(vec![(sol, self.id.as_str())]);
        }
        if self.options.len() > MAX_OPTIONS {
            return Err(bad("This payment code offers too many currencies."));
        }

        let mut charges: Vec<(Charge, &str)> = Vec::with_capacity(self.options.len());
        for option in &self.options {
            let currency = option.currency.trim().to_ascii_lowercase();
            if option.amount == 0 {
                return Err(bad("This payment code has no price."));
            }
            if charges
                .iter()
                .any(|(charge, _)| charge.currency == currency)
            {
                return Err(bad("This payment code offers a currency twice."));
            }
            let charge = if currency == SOL_CURRENCY {
                Charge {
                    currency,
                    mint: None,
                    decimals: SOL_DECIMALS,
                    amount: option.amount,
                }
            } else {
                let mint = mint_for(&currency, &self.cluster).ok_or_else(|| {
                    bad("This payment code names a currency this network cannot settle.")
                })?;
                if !option.mint.trim().is_empty() && option.mint.trim() != mint.to_string() {
                    return Err(bad(
                        "This payment code does not match its details. Ask the seller for a new one.",
                    ));
                }
                Charge {
                    currency,
                    mint: Some(mint),
                    decimals: STABLE_DECIMALS,
                    amount: option.amount,
                }
            };
            charges.push((charge, option.payment_pda.as_str()));
        }
        Ok(charges)
    }

    /// The invoice address for a currency at a given price. The amount (and,
    /// for a token, the mint) is part of the PDA seeds, so each price — full or
    /// discounted — has its own address.
    pub(super) fn address_for(&self, charge: &Charge, amount: u64) -> ApiResult<Pubkey> {
        let seller = self.seller()?;
        let reference = self.reference()?;
        let amount = amount.to_le_bytes();
        let seeds: Vec<&[u8]> = match &charge.mint {
            None => vec![PAYMENT_SEED, seller.as_ref(), reference.as_ref(), &amount],
            Some(mint) => vec![
                TOKEN_PAYMENT_SEED,
                seller.as_ref(),
                reference.as_ref(),
                mint.as_ref(),
                &amount,
            ],
        };
        let (address, _) = Pubkey::find_program_address(&seeds, &program_id()?);
        Ok(address)
    }

    /// Proves every address, the seller, the reference and every full price
    /// were not edited apart before anything is built from them, and that the
    /// code's own `id` is one of those addresses.
    fn verify(&self) -> ApiResult<()> {
        let mismatch =
            || bad("This payment code does not match its details. Ask the seller for a new one.");
        let declared_id = parse_pubkey(&self.id, "id")?;
        let mut id_found = false;
        for (charge, declared) in self.charges()? {
            let derived = self.address_for(&charge, charge.amount)?;
            if derived != parse_pubkey(declared, "id")? {
                return Err(mismatch());
            }
            id_found |= derived == declared_id;
        }
        if !id_found {
            return Err(mismatch());
        }
        Ok(())
    }

    /// The currency the wallet was sent to pay in. A link that names none is
    /// the SOL price when the invoice takes SOL — every link made before
    /// currencies existed — and otherwise the invoice's first currency.
    pub fn charge(&self, currency: Option<&str>) -> ApiResult<Charge> {
        let charges = self.charges()?;
        let picked = match currency.map(|value| value.trim().to_ascii_lowercase()) {
            Some(wanted) => charges
                .into_iter()
                .find(|(charge, _)| charge.currency == wanted)
                .ok_or_else(|| {
                    bad(format!(
                        "This invoice cannot be paid in {}.",
                        wanted.to_ascii_uppercase()
                    ))
                })?,
            None => {
                let sol = charges
                    .iter()
                    .position(|(charge, _)| charge.currency == SOL_CURRENCY)
                    .unwrap_or(0);
                charges
                    .into_iter()
                    .nth(sol)
                    .ok_or_else(|| bad("This payment code has no price."))?
            }
        };
        Ok(picked.0)
    }

    /// What the buyer actually pays in `charge`'s currency. A discount code is re-priced against the
    /// seller's own list rather than trusting the percentage in the code: a
    /// QR is data a buyer can edit, and an invented discount must never turn
    /// into a cheaper transaction.
    ///
    /// The seller's account is found from the **wallet address** the invoice
    /// was derived from, not from `seller_user` in the token. That field is
    /// writable by anyone who edits the code, so trusting it here would let a
    /// buyer attach a 99% code of their own to someone else's invoice.
    pub(super) async fn payable(&self, db: &libsql::Database, charge: &Charge) -> ApiResult<u64> {
        let Some(discount) = &self.discount else {
            return Ok(charge.amount);
        };
        let seller_user = crate::auth::seller_account(db, &self.seller)
            .await?
            .ok_or_else(|| {
                bad("This payment's discount cannot be checked. Open the payment page to pay.")
            })?;

        let resolved = resolve_for_seller(db, &seller_user, &discount.code)
            .await
            .map_err(|error| match error {
                ApiError::BadRequest(_) => {
                    bad("This discount code is no longer valid. Open the payment page to pay.")
                }
                other => other,
            })?;
        // The same percentage on every currency, as the checkout applies it.
        let discounted = discounted_lamports(charge.amount, resolved.percent_off);
        let config = crate::config::config_for_cluster(&self.cluster).await?;
        crate::payments::ensure_discount_above_floor(
            &config,
            &charge.currency,
            charge.amount,
            discounted,
        )?;
        Ok(discounted)
    }

    pub(super) fn label(&self) -> String {
        let name = self.name.trim();
        if !name.is_empty() {
            return name.to_string();
        }
        let memo = self.memo.trim();
        if !memo.is_empty() {
            return memo.to_string();
        }
        "Payvand payment".to_string()
    }

    pub(super) fn description(&self, charge: &Charge, payable: u64) -> String {
        let description = self.description.trim();
        if !description.is_empty() {
            return description.to_string();
        }
        format!(
            "{} — scan with a Solana wallet to pay",
            charge.format(payable)
        )
    }
}

pub(super) fn program_id() -> ApiResult<Pubkey> {
    Pubkey::from_str(PAYVAND_PROGRAM_ID)
        .map_err(|error| ApiError::Internal(format!("bad program id: {error}")))
}

/// An amount in base units at `decimals`, without trailing zeroes: `0.01`
/// rather than `0.010000000`, the number the seller typed.
pub(super) fn format_units(amount: u64, decimals: u8) -> String {
    let scale = 10u64.pow(u32::from(decimals));
    let whole = amount / scale;
    let fraction = amount % scale;
    if fraction == 0 {
        return whole.to_string();
    }
    let digits = format!("{fraction:0width$}", width = usize::from(decimals));
    format!("{whole}.{}", digits.trim_end_matches('0'))
}

#[cfg(test)]
mod tests;
