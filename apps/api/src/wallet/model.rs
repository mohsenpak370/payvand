//! The request and response bodies of the wallet routes.

use serde::{Deserialize, Serialize};

use crate::payments::{self, PaymentStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengePurpose {
    /// Attach the wallet to the account that is signed in right now.
    Link,
    /// Open a session for the account this wallet is linked to.
    Signin,
}

/// `POST /api/auth/wallet/link-ticket` — a one-time ticket for the wallet's own
/// browser, which has no session to link with.
#[derive(Debug, Serialize)]
pub struct LinkTicketResponse {
    pub ticket: String,
    pub expires_at: i64,
}

/// `POST /api/wallet/allowance-tickets` — the allowance the installed app wants
/// approved for its own session key (plan 0030).
#[derive(Debug, Deserialize)]
pub struct AllowanceTicketRequest {
    pub session_key: String,
    /// `sol`, `usdc` or `eurc`.
    pub currency: String,
    /// The monthly limit in the currency's display units, as the budget page
    /// takes it.
    pub limit: f64,
    /// `save`, `refill` or `rotate`, as the budget page's three buttons.
    pub intent: String,
}

/// `GET /api/wallet/allowance-tickets/{ticket}` — what the wallet's browser is
/// asked to approve, and the only wallet that may sign it.
#[derive(Debug, Serialize)]
pub struct AllowanceTicket {
    pub session_key: String,
    pub currency: String,
    pub limit: f64,
    pub intent: String,
    pub wallet: String,
    pub expires_at: i64,
}

/// `POST /api/auth/wallet/link-ticket/complete` — the wallet's signature and the
/// ticket that says which account to attach it to.
#[derive(Debug, Deserialize)]
pub struct TicketLinkRequest {
    pub ticket: String,
    pub address: String,
    pub signature: String,
    /// As in `WalletSignatureRequest`.
    pub nonce: String,
}

impl ChallengePurpose {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Signin => "signin",
        }
    }

    pub(super) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "link" => Some(Self::Link),
            "signin" => Some(Self::Signin),
            _ => None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct WalletSignatureRequest {
    pub address: String,
    pub signature: String,
    /// The nonce of the Sign In With Solana fields the wallet signed, as
    /// `sign-in-input` issued them.
    pub nonce: String,
}

#[derive(Debug, Serialize)]
pub struct MyTransaction {
    pub id: String,
    /// `"sent"` or `"received"`.
    pub direction: String,
    /// Who paid, or who was paid.
    pub counterparty: String,
    /// `sol`, `usdc` or `eurc`: the currency this invoice was paid in.
    pub currency: String,
    /// The amount in that currency's base units, which is what a total per
    /// coin needs; `amount_lamports` is zero on a token invoice.
    pub amount: u64,
    /// Decimals of `amount`: 9 for SOL, 6 for the stablecoins.
    pub decimals: u8,
    pub amount_lamports: u64,
    pub memo: String,
    /// What the invoice was called and what it was for, when it was made in
    /// this app. The chain stores neither, so an invoice made elsewhere — or
    /// before this was recorded — has empty strings.
    pub name: String,
    pub description: String,
    /// Whether this invoice was made in one of the seller's shops: priced from
    /// its products, or opened by one of its reusable codes. The chain has no
    /// such notion — it is read back from the row written when the code was
    /// made — so a payment found only by the scan is false.
    pub from_shop: bool,
    /// The shop this payment belongs to: the invoice's own shop, or the shop a
    /// reusable code is filed under. `null` for a personal payment, and the
    /// refund button is only offered when it is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop_id: Option<String>,
    /// This buyer's own 1 to 5 star rating of the shop, when the payment has
    /// been rated. Only sent for a payment that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<u8>,
    /// The receipt lines the invoice was priced from in the seller's shop, in
    /// the order they were written. Empty for a hand-priced invoice, and for
    /// one made before the app started keeping them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<payments::PaymentItem>,
    pub status: PaymentStatus,
    /// How much of this payment the seller refunded, in `amount`'s base units.
    /// A fully refunded payment has status `refunded`; a partial one keeps
    /// `settled` and carries this figure.
    #[serde(default)]
    pub refunded_amount: u64,
    /// When the latest refund was recorded, `null` when none was.
    #[serde(default)]
    pub refunded_at_unix: Option<i64>,
    pub created_at_unix: i64,
    pub settled_at_unix: i64,
    /// What the settlement charged the seller, in `amount`'s base units, as the
    /// program logged it; `null` when it is not known (an unsettled invoice, or
    /// a settlement stored before the fee was kept), in which case the app shows
    /// an estimate.
    pub fee: Option<u64>,
    /// What the seller actually kept, in the same units, as the program logged
    /// it: the price less the fee and, on SOL, less the permanent receipt's
    /// rent. `null` where `fee` is `null`; the app then falls back to the price
    /// less the fee, which is the best it can know (`docs/payment-costs.md`).
    ///
    /// It is on the row rather than in the app's arithmetic because the rent is
    /// a cluster fact: only the settlement knows it.
    pub seller_proceeds: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct TransactionsResponse {
    pub wallet: String,
    pub items: Vec<MyTransaction>,
    /// How many payments the feed holds in total, across every page — never
    /// fewer than the rows `items` shows. Null past the first page, where the
    /// count is not read again: the card keeps the one it opened with.
    pub total: Option<usize>,
    /// The whole history's figures, in base units per coin. Null past the first
    /// page for the same reason: a "load more" reads rows and nothing else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub totals: Option<payments::HistoryTotals>,
    pub cluster: String,
}

/// The page a history lists when the request names none.
pub(super) const PAGE_DEFAULT: usize = 50;
/// The most one request may ask for at once.
pub(super) const PAGE_MAX: usize = 100;
/// The deepest page this API reads to: every source is asked for `limit +
/// offset` rows, and one read answers at most `HISTORY_READ_MAX` of them.
pub(super) const PAGE_OFFSET_MAX: usize = payments::HISTORY_READ_MAX - PAGE_MAX;

/// `?scan=1` asks for the program scan even when our rows could answer, and
/// `?limit=` / `?offset=` name the page to list.
#[derive(Debug, Deserialize)]
pub struct FeedQuery {
    /// Only the allowance needs it today: a payment signed by a session key is
    /// one this API never wrote an invoice row for, and which wallet owns that
    /// key is knowable only from the chain.
    #[serde(default)]
    pub scan: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub offset: Option<usize>,
}

/// `POST /api/wallet/sessions` — where to bring a wallet's answer, and the two
/// secrets that let the app and the return page prove who they are.
#[derive(Debug, Serialize)]
pub struct SessionCreated {
    pub id: String,
    /// The app polls with this. Stored only as a digest.
    pub poll_token: String,
    /// The return page carries this. Stored only as a digest.
    pub answer_key: String,
    pub expires_at: i64,
}

/// `POST /api/wallet/sessions/{id}/answer` — what the wallet opened with.
#[derive(Debug, Deserialize)]
pub struct SessionAnswerRequest {
    pub key: String,
    /// The query string, as the return page saw it.
    pub answer: String,
}

/// `POST /api/wallet/sessions/{id}/answer` — the answer is stored.
#[derive(Debug, Serialize)]
pub struct SessionAccepted {
    pub stored: bool,
}

/// `GET /api/wallet/sessions/{id}` — the app's poll.
#[derive(Debug, Serialize)]
pub struct SessionPoll {
    /// `pending` or `answered`; a consumed session answers 409 instead.
    pub state: &'static str,
    /// Present once, on the read that answers it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
}

impl FeedQuery {
    /// The page this request reads, as `(limit, offset)`. `None` is an offset
    /// past the deepest page there is: answering it with the last rows would
    /// repeat rows the card already shows, so it is no page at all.
    pub fn page(&self) -> Option<(usize, usize)> {
        let limit = self.limit.unwrap_or(PAGE_DEFAULT).clamp(1, PAGE_MAX);
        let offset = self.offset.unwrap_or(0);
        if offset > PAGE_OFFSET_MAX {
            return None;
        }
        Some((limit, offset))
    }
}
