//! Shared API errors and pubkey parsing.

use solana_pubkey::Pubkey;
use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("{0}")]
    BadRequest(String),
    /// A price below what the program will settle. The body carries
    /// a stable `code` (below), the currency and the minimum in its base units,
    /// so a client words the refusal itself and never parses the sentence.
    #[error("{message}")]
    PriceTooSmall {
        message: String,
        currency: String,
        minimum: u64,
        /// The price itself is fine and a discount code took it below.
        discounted: bool,
    },
    /// A fixed discount that would leave nothing to pay: `amount` base units of
    /// `currency` off a price that is no higher.
    #[error("That discount code takes off as much as this costs, or more.")]
    DiscountExceedsPrice { currency: String, amount: u64 },
    #[error("authentication required")]
    Unauthorized,
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{message}")]
    TooManyRequests {
        message: String,
        /// The wait in seconds, when the route can promise one. A response
        /// with it carries `Retry-After`, so a client backs off by the number
        /// instead of parsing the sentence.
        retry_after: Option<u64>,
    },
    /// Today's kids airdrops are all given out. A `code` of its own, so the page
    /// can tell a child this apart from a caller who asked too often.
    #[error("Today's test money is all given out. Try again tomorrow.")]
    KidsDailyLimit,
    #[error("{0}")]
    Internal(String),
    /// A dependency this request needed — the mail relay — did not deliver, and
    /// asking again may work.
    #[error("{0}")]
    BadGateway(String),
    /// A dependency this request needed to decide something — the rate-limit
    /// store — is not answering. The request was not wrong, so this is not a
    /// 429: asking again later is the only thing a caller can do. Reported once
    /// per process, not once per response.
    #[error("{0}")]
    ServiceUnavailable(String),
}

/// The `code`s of a `PriceTooSmall` answer: the price's own, and a discount's.
/// Clients match on them: they never change.
const PRICE_TOO_SMALL_CODE: &str = "price_too_small";
const DISCOUNT_TOO_LARGE_CODE: &str = "discount_too_large";
/// The `code` of a `DiscountExceedsPrice` answer, as stable as the two above.
const DISCOUNT_EXCEEDS_PRICE_CODE: &str = "discount_exceeds_price";
/// The `code` of a `KidsDailyLimit` answer, just as stable.
const KIDS_DAILY_LIMIT_CODE: &str = "kids_daily_limit";

impl axum::response::IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        // Only the two 5xx variants that mean our own code or an outbound call
        // failed are reported here: a 400, a 401 and a 429 are answers, and the
        // free quota is a budget
        // (`plans/0012-observability-and-rent-preflight.md`, D7). The 503 a
        // failed rate-limit store produces is not reported per response — one
        // outage fails every attempt, so `rate_limit` reports it once per
        // process instead (`telemetry::report_rate_limit_store`).
        match &self {
            Self::Internal(_) => crate::telemetry::report_failure("internal"),
            Self::BadGateway(_) => crate::telemetry::report_failure("bad_gateway"),
            _ => {}
        }
        let status = match &self {
            Self::BadRequest(_)
            | Self::PriceTooSmall { .. }
            | Self::DiscountExceedsPrice { .. } => axum::http::StatusCode::BAD_REQUEST,
            Self::Unauthorized => axum::http::StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => axum::http::StatusCode::FORBIDDEN,
            Self::NotFound(_) => axum::http::StatusCode::NOT_FOUND,
            Self::Conflict(_) => axum::http::StatusCode::CONFLICT,
            Self::TooManyRequests { .. } | Self::KidsDailyLimit => {
                axum::http::StatusCode::TOO_MANY_REQUESTS
            }
            Self::Internal(_) => axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Self::BadGateway(_) => axum::http::StatusCode::BAD_GATEWAY,
            Self::ServiceUnavailable(_) => axum::http::StatusCode::SERVICE_UNAVAILABLE,
        };
        // An internal failure can name a table, a query or a file, so it is
        // logged where the operator can read it and answered with a sentence
        // that tells the caller only what to do next.
        let body = match &self {
            Self::Internal(message) => {
                tracing::error!(%message, "internal error");
                axum::Json(serde_json::json!({
                    "error": "Something went wrong on our side. Try again."
                }))
            }
            Self::PriceTooSmall {
                message,
                currency,
                minimum,
                discounted,
            } => axum::Json(serde_json::json!({
                "error": message,
                "code": if *discounted { DISCOUNT_TOO_LARGE_CODE } else { PRICE_TOO_SMALL_CODE },
                "currency": currency,
                "minimum": minimum,
            })),
            Self::DiscountExceedsPrice { currency, amount } => axum::Json(serde_json::json!({
                "error": self.to_string(),
                "code": DISCOUNT_EXCEEDS_PRICE_CODE,
                "currency": currency,
                "amount": amount,
            })),
            Self::KidsDailyLimit => axum::Json(serde_json::json!({
                "error": self.to_string(),
                "code": KIDS_DAILY_LIMIT_CODE,
            })),
            other => axum::Json(serde_json::json!({ "error": other.to_string() })),
        };
        let mut response = (status, body).into_response();
        // The message names the wait in words; the header lets a client obey
        // it without parsing that sentence.
        if let Self::TooManyRequests {
            retry_after: Some(seconds),
            ..
        } = &self
        {
            response.headers_mut().insert(
                axum::http::header::RETRY_AFTER,
                axum::http::HeaderValue::from(*seconds),
            );
        }
        response
    }
}

impl ApiError {
    /// A 429 whose route cannot promise a wait. A route that knows how long
    /// builds `TooManyRequests` with `retry_after: Some` and its response
    /// carries `Retry-After`.
    pub(crate) fn too_many(message: impl Into<String>) -> Self {
        Self::TooManyRequests {
            message: message.into(),
            retry_after: None,
        }
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

pub(crate) fn bad(message: impl Into<String>) -> ApiError {
    ApiError::BadRequest(message.into())
}

pub(crate) fn parse_pubkey(value: &str, field: &str) -> ApiResult<Pubkey> {
    Pubkey::from_str(value).map_err(|_| bad(format!("{field} is not a valid solana address")))
}

#[cfg(test)]
mod tests;
