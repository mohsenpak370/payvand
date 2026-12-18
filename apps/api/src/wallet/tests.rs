//! The wallet routes end to end, one file per flow. The shared setup (a
//! migrated database, signed-in accounts, deterministic wallets) is in
//! `fixtures`.

mod account;
mod allowance_ticket;
mod link;
mod sessions;
mod sign_in;
mod ticket;
