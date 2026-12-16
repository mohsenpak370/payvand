//! The settle a request names, checked before anything is rebuilt from it.

use std::str::FromStr;

use solana_sdk::pubkey::Pubkey;

use crate::payments::{bad, currency_for_mint, ApiResult};

use super::model::{BudgetFields, CloseFields, SettleFields};

fn key(address: &str, what: &str) -> ApiResult<Pubkey> {
    Pubkey::from_str(address.trim())
        .map_err(|_| bad(format!("That {what} is not a valid Solana address.")))
}

/// The parameters the rebuilt message is made of, after validation.
pub(super) struct Params {
    pub(super) buyer: Pubkey,
    pub(super) seller: Pubkey,
    pub(super) reference: Pubkey,
    /// `None` is a SOL invoice.
    pub(super) mint: Option<Pubkey>,
    pub(super) amount: u64,
    pub(super) memo: String,
}

impl Params {
    /// Everything a request may name, checked against what the program will
    /// accept: a known stablecoin mint for the cluster, a positive price, a
    /// memo the invoice can hold, and real keys. The settle the relayer signs is
    /// built from these fields alone, never from bytes a caller sent.
    pub(super) fn read(request: &SettleFields) -> ApiResult<Self> {
        if request.amount == 0 {
            return Err(bad("The price must be greater than zero."));
        }
        if request.memo.len() > 96 {
            return Err(bad("The invoice note is too long."));
        }
        // No mint is a SOL invoice: the price itself is lamports, so there is
        // nothing to check against the cluster's stablecoins.
        let mint = if request.mint.trim().is_empty() {
            None
        } else {
            let mint = key(&request.mint, "mint")?;
            if currency_for_mint(&mint, &request.cluster).is_none() {
                return Err(bad("Sponsored payments cover USDC, EURC and SOL only."));
            }
            Some(mint)
        };
        Ok(Self {
            buyer: key(&request.buyer, "buyer")?,
            seller: key(&request.seller, "seller")?,
            reference: key(&request.reference, "reference")?,
            mint,
            amount: request.amount,
            memo: request.memo.clone(),
        })
    }
}

/// The allowance a budget request names, after validation.
pub(super) struct BudgetParams {
    pub(super) buyer: Pubkey,
    /// `None` is a SOL allowance.
    pub(super) mint: Option<Pubkey>,
    pub(super) monthly_limit: u64,
    pub(super) session_key: Pubkey,
    /// Retire the allowance before reopening it, so a new limit starts a fresh
    /// month rather than raising the ceiling over what was already spent.
    pub(super) restart: bool,
    pub(super) memo: String,
}

impl BudgetParams {
    /// Everything a budget request may name, checked against what the program
    /// will accept: a real wallet and session key that differ, a positive
    /// limit, a known stablecoin mint for the cluster, and a memo the wallet
    /// can show. The transaction the relayer signs is built from these fields
    /// alone, never from bytes a caller sent.
    pub(super) fn read(request: &BudgetFields) -> ApiResult<Self> {
        if request.monthly_limit == 0 {
            return Err(bad("The allowance must be greater than zero."));
        }
        if request.memo.len() > crate::payments::MAX_MEMO_LEN {
            return Err(bad("The allowance note is too long."));
        }
        let buyer = key(&request.buyer, "wallet")?;
        let session_key = key(&request.session_key, "session key")?;
        if session_key == buyer || session_key == Pubkey::default() {
            return Err(bad(
                "The allowance's session key must be a key of its own, not the wallet.",
            ));
        }
        let mint = if request.mint.trim().is_empty() {
            None
        } else {
            let mint = key(&request.mint, "mint")?;
            if currency_for_mint(&mint, &request.cluster).is_none() {
                return Err(bad("Allowances cover USDC, EURC and SOL only."));
            }
            Some(mint)
        };
        Ok(Self {
            buyer,
            mint,
            monthly_limit: request.monthly_limit,
            session_key,
            restart: request.restart,
            memo: request.memo.clone(),
        })
    }
}

/// The allowances a close request names, after validation.
pub(super) struct CloseParams {
    pub(super) buyer: Pubkey,
    /// Each allowance to close in one transaction; `None` is a SOL allowance.
    pub(super) mints: Vec<Option<Pubkey>>,
    pub(super) memo: String,
}

impl CloseParams {
    /// Everything a close may name: a real wallet, known stablecoin mints for
    /// the cluster, and a memo the wallet can show. The closes the relayer signs
    /// are built from these fields alone, never from bytes a caller sent.
    pub(super) fn read(request: &CloseFields) -> ApiResult<Self> {
        if request.memo.len() > crate::payments::MAX_MEMO_LEN {
            return Err(bad("The allowance note is too long."));
        }
        let requested = if request.mints.is_empty() {
            vec![request.mint.clone()]
        } else {
            request.mints.clone()
        };
        let mut mints = Vec::with_capacity(requested.len());
        for value in requested {
            let mint = if value.trim().is_empty() {
                None
            } else {
                let mint = key(&value, "mint")?;
                if currency_for_mint(&mint, &request.cluster).is_none() {
                    return Err(bad("Allowances cover USDC, EURC and SOL only."));
                }
                Some(mint)
            };
            if mints.contains(&mint) {
                return Err(bad("Each allowance can be closed only once."));
            }
            mints.push(mint);
        }
        Ok(Self {
            buyer: key(&request.buyer, "wallet")?,
            mints,
            memo: request.memo.clone(),
        })
    }
}

/// A token settle the tests build messages from: USDC on devnet.
#[cfg(test)]
pub(super) fn fixture(memo: &str) -> Params {
    Params {
        buyer: Pubkey::new_from_array([1; 32]),
        seller: Pubkey::new_from_array([2; 32]),
        reference: Pubkey::new_from_array([3; 32]),
        mint: Some(crate::payments::mint_for("usdc", "devnet").expect("USDC on devnet")),
        amount: 4_500_000,
        memo: memo.into(),
    }
}

#[cfg(test)]
mod tests;
