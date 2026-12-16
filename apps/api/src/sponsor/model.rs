//! The request and response bodies of `/api/sponsor`.

use serde::{Deserialize, Serialize};

/// The invoice a sponsored settle pays, as the buyer's page knows it. The relayer
/// builds the whole settlement from these fields and nothing else.
#[derive(Debug, Deserialize)]
pub struct SettleFields {
    pub buyer: String,
    pub seller: String,
    pub reference: String,
    /// The invoice's mint. Empty means a SOL invoice, which has no token
    /// accounts and is settled by `settle_payment` instead.
    #[serde(default)]
    pub mint: String,
    pub amount: u64,
    #[serde(default)]
    pub memo: String,
    pub cluster: String,
    pub endpoint: Option<String>,
}

/// `POST /api/sponsor/prepare` — the invoice to build a settle for.
pub type PrepareRequest = SettleFields;

/// The settle the relayer built and signed as fee payer, base64 wire bytes. The
/// buyer's slot is empty; the wallet signs it and the page sends it back to
/// `POST /api/sponsor/settle` unchanged.
#[derive(Debug, Serialize)]
pub struct PrepareResponse {
    pub transaction: String,
    /// The relayer's signature, which is the transaction's id once it lands.
    pub signature: String,
}

/// `POST /api/sponsor/settle` — the prepared transaction with the buyer's
/// signature added, and the invoice it was prepared for.
#[derive(Debug, Deserialize)]
pub struct SettleRequest {
    /// The fully signed wire transaction, base64. Its message must be the one
    /// `prepare` built for these fields, byte for byte.
    pub transaction: String,
    #[serde(flatten)]
    pub fields: SettleFields,
}

#[derive(Debug, Serialize)]
pub struct SettleResponse {
    pub signature: String,
}

/// The allowance a request sets up, as the buyer's page knows it. The relayer
/// builds the whole transaction from these fields and nothing else.
#[derive(Debug, Deserialize)]
pub struct BudgetFields {
    pub buyer: String,
    /// The allowance's mint. Empty means a SOL allowance.
    #[serde(default)]
    pub mint: String,
    /// The monthly ceiling, in the currency's base units.
    pub monthly_limit: u64,
    /// This device's session key: the only key that can spend afterwards.
    pub session_key: String,
    /// Retire the allowance first, which is how a new limit starts the month
    /// over; a plain top-up keeps the month's counter.
    #[serde(default)]
    pub restart: bool,
    #[serde(default)]
    pub memo: String,
    pub cluster: String,
    pub endpoint: Option<String>,
}

/// `POST /api/sponsor/budget/prepare` — the allowance to build a transaction for.
pub type BudgetPrepareRequest = BudgetFields;

/// The allowance transaction the relayer built and signed as fee payer. The
/// buyer's slot is empty; the wallet signs it and the page sends it back to
/// `POST /api/sponsor/budget/settle` unchanged.
pub type BudgetPrepareResponse = PrepareResponse;

/// `POST /api/sponsor/budget/settle` — the prepared transaction with the buyer's
/// signature added, and the allowance it was prepared for.
#[derive(Debug, Deserialize)]
pub struct BudgetSettleRequest {
    /// The fully signed wire transaction, base64. Its message must be the one
    /// `prepare` built for these fields, byte for byte.
    pub transaction: String,
    #[serde(flatten)]
    pub fields: BudgetFields,
}

pub type BudgetSettleResponse = SettleResponse;

/// The allowances a close request reclaims, as the buyer's page knows them. The
/// relayer builds the closes from these fields and nothing else.
#[derive(Debug, Deserialize)]
pub struct CloseFields {
    pub buyer: String,
    /// One allowance's mint. Empty means a SOL allowance. Used when `mints` is
    /// absent, so an older page can still close one allowance.
    #[serde(default)]
    pub mint: String,
    /// Every allowance to close in one transaction. An empty string means a SOL
    /// allowance.
    #[serde(default)]
    pub mints: Vec<String>,
    #[serde(default)]
    pub memo: String,
    pub cluster: String,
    pub endpoint: Option<String>,
}

/// `POST /api/sponsor/budget/close/prepare` — the allowance to close.
pub type ClosePrepareRequest = CloseFields;

/// The close the relayer built and signed as fee payer. The buyer's slot is
/// empty; the wallet signs it and the page sends it back to
/// `POST /api/sponsor/budget/close/settle` unchanged.
pub type ClosePrepareResponse = PrepareResponse;

/// `POST /api/sponsor/budget/close/settle` — the prepared close with the buyer's
/// signature added, and the allowance it was prepared for.
#[derive(Debug, Deserialize)]
pub struct CloseSettleRequest {
    /// The fully signed wire transaction, base64. Its message must be the one
    /// `prepare` built for these fields, byte for byte.
    pub transaction: String,
    #[serde(flatten)]
    pub fields: CloseFields,
}

pub type CloseSettleResponse = SettleResponse;

#[derive(Debug, Serialize)]
pub struct InfoResponse {
    pub available: bool,
    /// Whether the relayer can still pay an allowance open for the named
    /// wallet in the last rolling day. The open caps are separate from the
    /// settle limits, so the page reads this before it quotes a covered fee.
    pub open_available: bool,
    /// Whether the relayer can still pay an allowance close for the named
    /// wallet in the last rolling day. A close has its own caps too, so a page
    /// that quotes a covered close reads this one.
    pub close_available: bool,
    pub address: Option<String>,
    /// Lamports the relayer fronts for one settle — both record rents and the
    /// two signatures — all of which the same transaction refunds to it.
    pub needs_lamports: u64,
    /// Set when this caller is paused from relayer-paid payments because
    /// several of theirs failed on chain: `anonymous` (not signed in; signing in
    /// lifts it) or `account`. The page explains it and offers no payment.
    pub paused: Option<super::blocks::Who>,
    /// When the pause ends, in unix seconds.
    pub paused_until: Option<i64>,
}

/// `?wallet=` — the address the daily cap is counted against. A signed-in
/// caller's linked wallet stands in when the query omits one.
#[derive(Debug, Deserialize)]
pub struct InfoQuery {
    pub wallet: Option<String>,
}
