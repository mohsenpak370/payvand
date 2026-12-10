//! Borsh layouts of the program's accounts and settlement event.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use solana_pubkey::Pubkey;

use super::{
    super::model::BudgetAccount,
    reader::{account_discriminator, discriminator_for, event_discriminator_for, Reader},
};

pub(crate) struct OnchainPayment {
    pub(crate) seller: Pubkey,
    pub(crate) reference: Pubkey,
    pub(crate) amount: u64,
    pub(crate) memo: String,
    pub(crate) state: u8,
    pub(crate) payer: Pubkey,
    pub(crate) created_at: i64,
    pub(crate) settled_at: i64,
}

/// Borsh layout of the `Payment` account: 8 byte discriminator, then the
/// struct fields in declaration order.
pub(crate) fn decode_payment(data: &[u8]) -> Option<OnchainPayment> {
    let mut reader = Reader::new(data);

    if reader.take(8)? != account_discriminator() {
        return None;
    }

    Some(OnchainPayment {
        seller: reader.pubkey()?,
        reference: reader.pubkey()?,
        amount: reader.u64()?,
        memo: reader.string()?,
        state: reader.u8()?,
        payer: reader.pubkey()?,
        created_at: reader.i64()?,
        settled_at: reader.i64()?,
    })
}

pub(crate) struct OnchainTokenPayment {
    pub(crate) seller: Pubkey,
    pub(crate) reference: Pubkey,
    pub(crate) mint: Pubkey,
    pub(crate) amount: u64,
    pub(crate) memo: String,
    pub(crate) state: u8,
    pub(crate) payer: Pubkey,
    pub(crate) created_at: i64,
    pub(crate) settled_at: i64,
}

/// Borsh layout of the `TokenPayment` account: discriminator, then the fields
/// in declaration order — the mint sits between the reference and the amount.
pub(crate) fn decode_token_payment(data: &[u8]) -> Option<OnchainTokenPayment> {
    let mut reader = Reader::new(data);

    if reader.take(8)? != discriminator_for("TokenPayment") {
        return None;
    }

    Some(OnchainTokenPayment {
        seller: reader.pubkey()?,
        reference: reader.pubkey()?,
        mint: reader.pubkey()?,
        amount: reader.u64()?,
        memo: reader.string()?,
        state: reader.u8()?,
        payer: reader.pubkey()?,
        created_at: reader.i64()?,
        settled_at: reader.i64()?,
    })
}

/// The permanent `PaymentReceipt` account as it now exists: the invoice it
/// closed and the `settled_at` replay guard, nothing more. The payment's own
/// fields are in the `PaymentSettled` event the settle transaction logged, and
/// `settled_from_history` reads them from there.
#[derive(Clone, Copy)]
pub(crate) struct ReceiptMarker {
    pub(crate) invoice: Pubkey,
    pub(crate) settled_at: i64,
}

/// One settlement, assembled from its event. The field names are the
/// `PaymentReceipt` account's old ones on purpose: every consumer of a settled
/// invoice below already speaks this shape, and where the facts live is the
/// only thing that changed.
#[derive(Clone, Debug)]
pub(crate) struct OnchainReceipt {
    pub(crate) invoice: Pubkey,
    pub(crate) seller: Pubkey,
    pub(crate) reference: Pubkey,
    /// `Pubkey::default()` for a SOL invoice.
    pub(crate) mint: Pubkey,
    pub(crate) amount: u64,
    pub(crate) memo: String,
    pub(crate) payer: Pubkey,
    pub(crate) created_at: i64,
    pub(crate) settled_at: i64,
    /// The fee the settlement charged the seller, as `PaymentSettled` logged
    /// it, in the invoice's currency. `None` when it is not known: a row stored
    /// before the fee was kept, or a settlement read from somewhere other than
    /// its event. A relayer-paid settle and a self-paid one differ by a
    /// signature's network fee, so this is the only exact figure — a re-quote is
    /// an estimate (`docs/payment-costs.md`).
    pub(crate) fee: Option<u64>,
    /// What the seller actually kept, as `PaymentSettled` logged it: the price
    /// less the fee and, on SOL, less the permanent receipt's rent. `None` for
    /// the same settlements as `fee`, and for the same reason.
    ///
    /// This is the number the wallet's totals need: `amount - fee` is short by
    /// the receipt rent on SOL, and the app cannot derive that rent.
    pub(crate) seller_proceeds: Option<u64>,
    /// The treasury's share, as `PaymentSettled` logged it since contract plan
    /// 0021 (task 3.2). `None` on a settle logged before the event grew: the
    /// three fields below are trailing, so history from either program version
    /// decodes.
    ///
    /// Read by the decoder's tests. No reader below asks for them yet, so the
    /// lint is told so rather than the fields dropped: they are what a ledger
    /// needs beside `seller_proceeds`, not a re-derivation from `Config`.
    #[allow(dead_code)]
    pub(crate) to_treasury: Option<u64>,
    /// Who the treasury repaid for the rents and the transaction fee: the
    /// sponsor on a wallet settle, the session key on an allowance spend.
    #[allow(dead_code)]
    pub(crate) sponsor: Option<Pubkey>,
    /// How many signatures the settlement charged and refunded: 2 on a sponsoring
    /// relayer's wallet settle, 1 otherwise.
    #[allow(dead_code)]
    pub(crate) signatures: Option<u8>,
}

/// The marker's exact size: discriminator, invoice, `settled_at` — 48 bytes,
/// mirroring `PAYMENT_RECEIPT_SPACE` in the program.
const RECEIPT_MARKER_LEN: usize = 8 + 32 + 8;

/// Borsh layout of the `PaymentReceipt` account since revision 23:
/// discriminator, the invoice, and `settled_at`. It is a marker, not a record.
///
/// The length is checked rather than trusted. The pre-marker receipt carried the
/// same discriminator with the invoice at the same offset but a different store
/// of fields after it, so a 301-byte account read as a marker would report its
/// seller's first bytes as `settled_at`.
pub(crate) fn decode_receipt_marker(data: &[u8]) -> Option<ReceiptMarker> {
    if data.len() != RECEIPT_MARKER_LEN {
        return None;
    }
    let mut reader = Reader::new(data);

    if reader.take(8)? != discriminator_for("PaymentReceipt") {
        return None;
    }

    Some(ReceiptMarker {
        invoice: reader.pubkey()?,
        settled_at: reader.i64()?,
    })
}

/// Borsh body of the `PaymentSettled` event, as the program emits it:
/// `amount, fee, seller_proceeds, payer, seller, mint, reference, invoice, memo`,
/// then — since plan 0021, task 3.2 — `to_treasury, sponsor, signatures`.
///
/// The three trailing fields are read only when the body carries all of them. A
/// settle logged before they existed stops after its memo, so it decodes with
/// them unknown instead of being refused.
pub(crate) fn decode_payment_settled(data: &[u8]) -> Option<OnchainReceipt> {
    let mut reader = Reader::new(data);

    if reader.take(8)? != event_discriminator_for("PaymentSettled") {
        return None;
    }

    let amount = reader.u64()?;
    let fee = reader.u64()?;
    let seller_proceeds = reader.u64()?; // what the seller keeps after the fee
    let payer = reader.pubkey()?;
    let seller = reader.pubkey()?;
    let mint = reader.pubkey()?;
    let reference = reader.pubkey()?;
    let invoice = reader.pubkey()?;
    let memo = reader.string()?;

    // Read as one group, so a body cut short of them is an older shape rather
    // than three half-known numbers.
    const TRAILING_BYTES: usize = 8 + 32 + 1;
    let (to_treasury, sponsor, signatures) = if reader.remaining() >= TRAILING_BYTES {
        (reader.u64(), reader.pubkey(), reader.u8())
    } else {
        (None, None, None)
    };

    Some(OnchainReceipt {
        invoice,
        seller,
        reference,
        mint,
        amount,
        memo,
        payer,
        // Filled from the transaction's own block time by the caller.
        created_at: 0,
        settled_at: 0,
        fee: Some(fee),
        seller_proceeds: Some(seller_proceeds),
        to_treasury,
        sponsor,
        signatures,
    })
}

/// One log line, if it is this program's `PaymentSettled` event. An event is a
/// single `Program data: <base64>` line; another program's logs and the
/// program's own `msg!` lines sit beside it.
pub(crate) fn settled_event_in_log(line: &str) -> Option<OnchainReceipt> {
    let body = line.strip_prefix("Program data: ")?;
    let bytes = STANDARD.decode(body).ok()?;
    decode_payment_settled(&bytes)
}

/// Borsh layout of the `Budget` account: discriminator, buyer, session key,
/// then the allowance fields the chain enforces. Only the identities matter
/// to the API — the amounts are read from the chain by the client.
pub(crate) fn decode_budget(data: &[u8]) -> Option<BudgetAccount> {
    let mut reader = Reader::new(data);
    if reader.take(8)? != discriminator_for("Budget") {
        return None;
    }
    Some(BudgetAccount {
        buyer: reader.pubkey()?,
        session_key: reader.pubkey()?,
    })
}

/// A token allowance is a budget too: it holds the same buyer and session key at
/// the same offsets, with the mint after them. A payment made silently from a
/// USDC or EURC pot is signed by that session key, so a history that read only
/// the SOL pots could not show it at all.
pub(crate) fn decode_token_budget(data: &[u8]) -> Option<BudgetAccount> {
    let mut reader = Reader::new(data);
    if reader.take(8)? != discriminator_for("TokenBudget") {
        return None;
    }
    Some(BudgetAccount {
        buyer: reader.pubkey()?,
        session_key: reader.pubkey()?,
    })
}

#[cfg(test)]
mod tests;
