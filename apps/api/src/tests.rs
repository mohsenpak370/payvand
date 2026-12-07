use super::*;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

async fn get(
    app: Router,
    uri: &str,
    origin: Option<&str>,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut request = Request::builder().uri(uri);
    if let Some(origin) = origin {
        request = request.header("origin", origin);
    }
    let response = app
        .oneshot(request.body(Body::empty()).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let body = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("body");
    (status, headers, String::from_utf8_lossy(&body).into_owned())
}

/// The API is up either way: a database it cannot reach leaves every route
/// answering 503 with a sentence a client can show, and a database it can reach
/// serves the real routes as before.
#[tokio::test]
async fn the_api_comes_up_with_or_without_its_database() {
    let previous = std::env::var("DATABASE_URL").ok();

    // A path whose parent is a file: the embedded database cannot be opened
    // there, which is the cold-start failure a panic used to end the process on.
    std::env::set_var("DATABASE_URL", "/dev/null/payvand.db");
    let down = app().await;
    // Liveness is about the process, which is up: it never waits on the database.
    let (status, _, body) = get(down.clone(), "/health", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // Readiness says which dependency is missing, and still reaches a browser.
    let (status, headers, body) = get(down, "/api/ready", Some("http://localhost:3000")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("database"), "{body}");
    // The browser can still read the answer, and it still says nothing was
    // sniffed: the CORS and header layers wrap the fallback too.
    assert_eq!(
        headers
            .get("access-control-allow-origin")
            .and_then(|value| value.to_str().ok()),
        Some("http://localhost:3000")
    );
    assert_eq!(
        headers
            .get("x-content-type-options")
            .and_then(|value| value.to_str().ok()),
        Some("nosniff")
    );

    // The same boot over a database it can open still serves.
    let path = std::env::temp_dir().join(format!("payvand-app-test-{}.db", auth::random_id()));
    std::env::set_var("DATABASE_URL", path.to_string_lossy().as_ref());
    let (status, _, body) = get(app().await, "/health", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");

    match previous {
        Some(value) => std::env::set_var("DATABASE_URL", value),
        None => std::env::remove_var("DATABASE_URL"),
    }
    let _ = std::fs::remove_file(path);
}
