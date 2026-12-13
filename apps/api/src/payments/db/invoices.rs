//! Our own rows for the invoices this API created — one per address an invoice
//! can be paid at. The feeds list from them and ask the cluster only whether
//! each one settled.
//!
//! - `write`: recording an invoice, what a scan found, and a paid lookup
//! - `read`: one seller's rows, for the history and for the watch
//! - `shop`: which of those rows a shop's page lists

mod read;
mod shop;
mod write;

pub(crate) use read::LISTED;
pub use read::{
    invoice_created_at, recorded_invoices, recorded_invoices_page, reusable_invoices_awaiting,
    AWAITING_REUSABLE_LIMIT,
};
pub(crate) use shop::in_shop;
pub use shop::{shop_invoices, shop_invoices_page, shop_reusable_awaiting};
pub use write::{mark_reusable_paid, remember_invoice, remember_scanned};

#[cfg(test)]
mod tests;
