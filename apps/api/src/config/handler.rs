//! The `GET /api/config` route.

use axum::extract::Query;
use axum::http::header;
use axum::response::IntoResponse;
use axum::Json;

use super::cache::{cached_config, remember_config};
use super::model::ConfigQuery;
use super::read::read_config;
use crate::payments::{self, ApiResult};

/// The minute this answer is kept for, the same minute a CDN in front of the API
/// may keep it (`s-maxage`), and the five it may keep serving a stale one while
/// it revalidates. A fee change is an admin instruction, not a market move, so
/// the minute costs a quote nothing.
///
/// Safe to share because the CORS layer answers each allowed origin with its own
/// `Access-Control-Allow-Origin` and a `Vary: origin`, so a cache keeps one copy
/// per origin rather than handing the first caller's header to the next.
const CACHE_CONTROL: &str = "public, max-age=60, s-maxage=60, stale-while-revalidate=300";

/// The fee policy, the mints and the rent minimums, from one read a minute.
///
/// Public, because a checkout quotes before anyone signs in. The response is
/// cacheable for the same minute it is kept: a CDN in front of the API then
/// answers every tab of every buyer for free.
pub async fn config(Query(query): Query<ConfigQuery>) -> ApiResult<impl IntoResponse> {
    let cluster = query.cluster.unwrap_or_else(payments::default_cluster);
    let payload = match cached_config(&cluster) {
        Some(cached) => cached,
        None => {
            let endpoint = payments::resolve_endpoint(None, &cluster)?;
            let read = read_config(&endpoint, &cluster).await?;
            remember_config(&cluster, &read);
            read
        }
    };
    Ok(([(header::CACHE_CONTROL, CACHE_CONTROL)], Json(payload)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::test_support::sample_config;

    /// A CDN may hold the answer for the same minute the API itself keeps it,
    /// and keep serving the stale one while it revalidates.
    #[tokio::test]
    async fn the_config_answer_names_a_shared_cache() {
        remember_config("cdn-cache-test", &sample_config());

        let response = config(Query(ConfigQuery {
            cluster: Some("cdn-cache-test".to_string()),
        }))
        .await
        .expect("a cached cluster needs no cluster read")
        .into_response();

        let cache = response
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|value| value.to_str().ok())
            .expect("a cache-control header");
        assert!(cache.contains("s-maxage=60"), "{cache}");
        assert!(cache.contains("stale-while-revalidate=300"), "{cache}");
    }
}
