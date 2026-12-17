//! Wallet linking and wallet sign-in.
//!
//! A wallet proves it belongs to an account with Sign In With Solana:
//! `POST /api/auth/wallet/sign-in-input` issues the fields (single use, five
//! minute expiry), the wallet signs the standard message built from them, and
//! the follow-up call rebuilds that message, verifies the signature against the
//! address, checks the purpose, and consumes the nonce — so a signature can
//! never be replayed, nor reused for a different request. The wallet itself
//! checks the message's domain against the page asking, which a plain message
//! signature could not offer.
//!
//! `GET /api/me/transactions` lists the invoices that involve the linked wallet
//! — as seller, as payer, or as the buyer behind a budget's session key. It lists
//! them from the rows this API wrote when it made each invoice, asks the cluster
//! only whether they settled, and falls back to the program scan for anything it
//! did not record.
//!
//! This file is the public surface. Implementation and tests live in the
//! `wallet/` directory:
//!
//! - `sign_in`: issuing, checking and consuming that proof
//! - `account`: linking, signing in with and unlinking a wallet
//! - `ticket`: finishing a link in the wallet's own browser, which has no
//!   session of this app
//! - `allowance_ticket`: approving the installed app's allowance key from the
//!   wallet's own browser (plan 0030)
//! - `transactions`: `GET /api/me/transactions`
//! - `shop_transactions`: `GET /api/shops/{id}/transactions`, one shop's share
//!   of the same rows
//! - `shop_export`: `GET /api/shops/{id}/transactions.csv`, those settlements as
//!   a file a bookkeeper can open
//! - `matching`: which payments are the wallet's, and in which direction
//! - `meta`: the names and receipt lines the chain does not keep
//! - `model`: the request and response bodies

mod account;
mod allowance_ticket;
mod matching;
mod meta;
mod model;
mod sessions;
mod sign_in;
// Plan 0022, Phase 1: throwaway probe, in a development build only. A release
// build has no module and no route, so a production deploy cannot expose it.
// Delete with `probe.rs`.
#[cfg(debug_assertions)]
pub mod probe;
mod shop_export;
mod shop_transactions;
mod ticket;
mod transactions;

pub use sessions::{answer as session_answer, create as session_create, poll as session_poll};

#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod tests;

pub use account::{link, signin, unlink};
pub use allowance_ticket::{
    done as allowance_ticket_done, issue as allowance_ticket_issue, read as allowance_ticket_read,
    ALLOWANCE_TICKET_TTL_SECS,
};
pub use model::{
    AllowanceTicket, AllowanceTicketRequest, ChallengePurpose, FeedQuery, LinkTicketResponse,
    MyTransaction, TicketLinkRequest, TransactionsResponse, WalletSignatureRequest,
};
pub use shop_export::shop_transactions_csv;
pub use shop_transactions::shop_transactions;
pub use sign_in::{
    sign_in_input, SignInInput, SignInInputRequest, SignInInputResponse, SIGN_IN_TTL_SECS,
};
pub use ticket::{issue_ticket, link_with_ticket};
pub use transactions::transactions;
