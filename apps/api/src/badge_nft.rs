//! The NFT of an earned badge: a keepsake in the account's own wallet.
//!
//! Each one is a Token-2022 mint with a supply of one and the `NonTransferable`
//! extension, so the token program itself refuses to move it: it cannot be sold
//! or sent, only burned by its holder. That is the point. A badge says what an
//! account did, and one that could be bought would say nothing.
//!
//! The platform pays for the mint, so nobody signs anything to get one. The key
//! is `BADGE_NFT_KEYPAIR`. On a test network the faucet's treasury stands in for
//! it; on mainnet, where each mint costs real SOL, nothing is handed out until
//! that key is set on purpose.
//!
//! - `mint`: the instructions, and the address a badge's mint always has
//! - `claims`: the once-per-badge record in `badge_nfts`
//! - `handler`: `GET /api/me/badge-nfts` and `POST /api/me/badge-nfts/{badge}`
//! - `names`: the name each token carries

mod claims;
mod handler;
mod mint;
mod names;

#[cfg(test)]
mod tests;

pub use handler::{claim, status};
