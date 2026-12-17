//! Solana Pay transaction requests.
//!
//! The QR code is a `solana:` URL, so a wallet recognizes it and offers to pay.
//! The URL points back here with the invoice base64url-encoded in its path:
//! the wallet POSTs its account and gets the settle transaction to sign and
//! send — `settle_payment` for SOL, `settle_token_payment` for USDC or EURC — already signed by Payvand's relayer as fee payer when one is
//! available (`sponsor::solana_pay_settle`). The invoice itself is never stored — it rides in the
//! token and is verified against its own PDA — so a scan works on any isolate
//! and after any restart.
//!
//! Payvand's own scanner reads the same string: the web app decodes the token
//! back into the invoice instead of asking a wallet to sign anything.
//!
//! This file is the public surface. Implementation and unit tests live in the
//! `solana_pay/` directory:
//!
//! - `handler`: `GET`/`POST /api/solana-pay/{token}` (and
//!   `/{currency}/{token}`) and the wallet icon
//! - `invoice`: decoding and verifying the token, and pricing its discount
//! - `model`: the request and response bodies of the spec

mod handler;
mod invoice;
mod model;

pub use handler::{icon, info, info_in, transaction, transaction_in};
pub use invoice::{decode_invoice, Charge, Invoice};
pub use model::{AccountQuery, AccountRequest, RequestInfo, TransactionRequest};
