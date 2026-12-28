//! Plan 0034: a private progress tracker and cosmetic badges.
//!
//! XP and badges come only from useful actions: linking a wallet, opening a
//! shop, adding a product, creating a reusable code, paying, selling and
//! recording a refund. They change no fee, limit, price or priority. The
//! ledger never holds money amounts, wallet addresses or emails.
//!
//! Two routes let the browser report something, and neither can grant XP: a
//! visit to a Learn, terms or privacy page, which counts toward a badge only,
//! and "look for my allowance", which this API answers from the chain.
//!
//! This file is the public surface. Implementation lives in the `progress/`
//! directory:
//!
//! - `rules`: XP values, daily limits, UTC-day windows, levels, badge
//!   definitions and the self-payment check
//! - `store`: the idempotent ledger writes, badge recalculation and reads
//! - `handler`: `GET /api/me/progress` and the two reports
//! - `triggers`: the best-effort awards the real actions call

mod backfill;
mod handler;
mod rules;
mod store;
mod triggers;

#[cfg(test)]
mod tests;

pub use backfill::{backfill, BackfillReport};
pub use handler::{progress, report_allowance, report_page};
pub use rules::{
    is_self_payment, level_for_xp, next_level, utc_day_bounds, EventKind, Level, BADGES, LEVELS,
};
pub use store::{award, read, Award, AwardOutcome, BadgeProgress, ProgressLevel, ProgressResponse};
pub use triggers::{
    airdrop_received, product_added, refund_issued, reusable_created, settlement_recorded,
    shop_created, shop_designed, wallet_linked,
};
