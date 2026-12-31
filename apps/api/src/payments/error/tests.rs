use super::*;

/// An internal failure names a table, a query or a file. The caller gets a
/// sentence instead; the detail goes to the log.
#[tokio::test]
async fn an_internal_error_keeps_its_detail_to_the_log() {
    use axum::response::IntoResponse;
    let response = ApiError::Internal("no such table: secret_ledger".into()).into_response();
    assert_eq!(
        response.status(),
        axum::http::StatusCode::INTERNAL_SERVER_ERROR
    );
    let body = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("body");
    let text = String::from_utf8(body.to_vec()).expect("utf8");
    assert!(!text.contains("secret_ledger"), "leaked: {text}");
    assert!(text.contains("Something went wrong"));
}

/// The limiter's 429 names the wait twice: in the sentence a person reads,
/// and in `Retry-After`, which a client can obey without parsing it. A route
/// that cannot name a wait sends no header rather than a wrong one.
#[tokio::test]
async fn a_limited_answer_names_its_wait_in_the_header() {
    use axum::response::IntoResponse;
    let response = ApiError::TooManyRequests {
        message: "Too many attempts. Wait a minute and try again.".into(),
        retry_after: Some(60),
    }
    .into_response();
    assert_eq!(response.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        response.headers().get(axum::http::header::RETRY_AFTER),
        Some(&axum::http::HeaderValue::from_static("60"))
    );

    let response = ApiError::too_many("Payvand is busy right now.").into_response();
    assert_eq!(
        response.headers().get(axum::http::header::RETRY_AFTER),
        None
    );
}

/// The web app translates this refusal from `code`, `currency` and `minimum`,
/// so those are the contract; the sentence is free to change.
#[tokio::test]
async fn a_price_below_the_floor_answers_with_a_code_and_the_minimum() {
    use axum::response::IntoResponse;
    for (discounted, code) in [(false, "price_too_small"), (true, "discount_too_large")] {
        let response = ApiError::PriceTooSmall {
            message: "Too small.".into(),
            currency: "usdc".into(),
            minimum: 63_485,
            discounted,
        }
        .into_response();
        assert_eq!(response.status(), axum::http::StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .expect("body");
        let body: serde_json::Value = serde_json::from_slice(&body).expect("json");
        assert_eq!(
            body,
            serde_json::json!({
                "error": "Too small.",
                "code": code,
                "currency": "usdc",
                "minimum": 63_485
            })
        );
    }
}

/// The cart words this one from `code`, `currency` and `amount`.
#[tokio::test]
async fn a_discount_above_the_price_answers_with_a_code_and_the_amount() {
    use axum::response::IntoResponse;
    let response = ApiError::DiscountExceedsPrice {
        currency: "usdc".into(),
        amount: 10_000_000,
    }
    .into_response();
    assert_eq!(response.status(), axum::http::StatusCode::BAD_REQUEST);
    let body = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("body");
    let body: serde_json::Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(body["code"], "discount_exceeds_price");
    assert_eq!(body["currency"], "usdc");
    assert_eq!(body["amount"], 10_000_000);
}

/// The kids page words this refusal itself, by its `code`.
#[tokio::test]
async fn the_kids_daily_limit_answers_with_its_code() {
    use axum::response::IntoResponse;
    let response = ApiError::KidsDailyLimit.into_response();
    assert_eq!(response.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
    let body = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("body");
    let body: serde_json::Value = serde_json::from_slice(&body).expect("json");
    assert_eq!(body["code"], "kids_daily_limit");
}
