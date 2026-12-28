//! Handlers that do not belong to a feature module.

mod meta;
mod payments;

pub(crate) use meta::{docs, health, index, openapi, ready, ready_unavailable};
pub(crate) use payments::{create_payment, get_payment, payment_code, watch_payments};
