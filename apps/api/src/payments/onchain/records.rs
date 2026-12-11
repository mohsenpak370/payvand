//! Builds the API record from a marker or a settlement event.

use solana_pubkey::Pubkey;

use super::{
    super::config::currency_for_mint,
    super::model::{
        PaymentOption, PaymentRecord, PaymentStatus, SOL_CURRENCY, SOL_DECIMALS, STABLE_DECIMALS,
    },
    accounts::{OnchainReceipt, ReceiptMarker},
};

/// Placeholder returned for an address with no marker — to every watcher it is
/// an invoice that has not been paid yet.
///
/// `Missing` is deliberately not used here: an address that derives an invoice
/// is a real invoice, whether or not anyone has paid it. Invalid input is a
/// rejected request, not a status.
pub(crate) fn pending_record(pubkey: Pubkey, cluster: String, endpoint: String) -> PaymentRecord {
    PaymentRecord {
        id: pubkey.to_string(),
        status: PaymentStatus::Pending,
        payment_pda: pubkey.to_string(),
        seller: String::new(),
        seller_user: None,
        reference: String::new(),
        amount_lamports: 0,
        options: Vec::new(),
        memo: String::new(),
        name: String::new(),
        description: String::new(),
        items: Vec::new(),
        discount: None,
        allow_discounts: false,
        cluster,
        endpoint,
        settled_by: None,
        created_at_unix: 0,
        settled_at_unix: 0,
        fee: None,
        seller_proceeds: None,
    }
}

/// The record for a settled invoice whose settlement could not be read back:
/// the marker says "settled" and who it belongs to, which is the part the
/// cluster cannot lose. A status read still answers, it just cannot name the
/// payer or the price until the next attempt.
pub(crate) fn marker_record(
    marker: ReceiptMarker,
    cluster: String,
    endpoint: String,
) -> PaymentRecord {
    PaymentRecord {
        id: marker.invoice.to_string(),
        status: PaymentStatus::Settled,
        payment_pda: marker.invoice.to_string(),
        seller: String::new(),
        seller_user: None,
        reference: String::new(),
        amount_lamports: 0,
        options: Vec::new(),
        memo: String::new(),
        name: String::new(),
        description: String::new(),
        items: Vec::new(),
        discount: None,
        allow_discounts: false,
        cluster,
        endpoint,
        settled_by: None,
        created_at_unix: 0,
        settled_at_unix: marker.settled_at,
        fee: None,
        seller_proceeds: None,
    }
}

/// The record for a settled invoice, built from its event. The marker outlives
/// the invoice account, so this is what a watcher sees after payment.
pub(crate) fn receipt_record(
    receipt: OnchainReceipt,
    cluster: String,
    endpoint: String,
) -> PaymentRecord {
    let invoice = receipt.invoice.to_string();
    let (currency, mint, decimals, amount_lamports) = if receipt.mint == Pubkey::default() {
        (
            SOL_CURRENCY.to_string(),
            String::new(),
            SOL_DECIMALS,
            receipt.amount,
        )
    } else {
        (
            currency_for_mint(&receipt.mint, &cluster)
                .unwrap_or("token")
                .to_string(),
            receipt.mint.to_string(),
            STABLE_DECIMALS,
            0,
        )
    };

    PaymentRecord {
        id: invoice.clone(),
        status: PaymentStatus::Settled,
        payment_pda: invoice.clone(),
        seller: receipt.seller.to_string(),
        seller_user: None,
        reference: receipt.reference.to_string(),
        amount_lamports,
        options: vec![PaymentOption {
            currency,
            mint,
            decimals,
            amount: receipt.amount,
            payment_pda: invoice,
        }],
        memo: receipt.memo,
        name: String::new(),
        description: String::new(),
        items: Vec::new(),
        discount: None,
        allow_discounts: false,
        cluster,
        endpoint,
        settled_by: (receipt.payer != Pubkey::default()).then(|| receipt.payer.to_string()),
        created_at_unix: receipt.created_at,
        settled_at_unix: receipt.settled_at,
        fee: receipt.fee,
        seller_proceeds: receipt.seller_proceeds,
    }
}

#[cfg(test)]
mod tests;
