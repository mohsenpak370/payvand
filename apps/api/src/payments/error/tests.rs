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
