//! Batched JSON-RPC posts for settlement history.

use std::sync::OnceLock;

/// One HTTP client for the batched history reads; building one per request
/// would pay the TLS handshake for every page.
static RPC_HTTP: OnceLock<Option<reqwest::Client>> = OnceLock::new();

fn rpc_http() -> Option<&'static reqwest::Client> {
    RPC_HTTP
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                // HTTP/1.1 on purpose: the public cluster answers a batch sent
                // over HTTP/2 with 429 while the same batch over HTTP/1.1 is
                // served, and single requests are unaffected either way.
                .http1_only()
                .build()
                .ok()
        })
        .as_ref()
}

/// Requests one batch may carry. The public cluster answers a bigger batch with
/// 429 rather than an error, so this is the size that keeps a page of history
/// from being refused outright.
const RPC_BATCH_LIMIT: usize = 10;

/// Posts every call, in batches the node accepts, on the cluster's fallback when
/// the provider refuses the first endpoint.
///
/// A batch that fails costs its invoices their detail — the caller answers those
/// from their markers — so the result is whatever was answered, and the whole
/// set is retried on the fallback only when the provider, not the chain, is what
/// failed.
pub(crate) async fn rpc_batch_all(
    cluster: &str,
    endpoint: &str,
    calls: Vec<serde_json::Value>,
) -> Vec<serde_json::Value> {
    let batches: Vec<Vec<serde_json::Value>> = calls
        .chunks(RPC_BATCH_LIMIT)
        .map(<[serde_json::Value]>::to_vec)
        .collect();
    let answered = super::provider::with_fallback(cluster, endpoint, |url| {
        let batches = batches.clone();
        async move {
            let mut results = Vec::new();
            for batch in batches {
                results.extend(rpc_batch(&url, batch).await?);
            }
            Ok::<Vec<serde_json::Value>, String>(results)
        }
    })
    .await;
    answered.unwrap_or_default()
}

/// One `getTransaction` read, through the same fallback the history reads use.
///
/// `Ok(None)` is the cluster answering that it has no such transaction;
/// `Err(())` is the cluster not answering at all. The parsed JSON keeps the
/// instructions readable, which is what lets a refund be checked by the
/// program that moved the money rather than by re-decoding its bytes.
pub(crate) async fn get_transaction(
    cluster: &str,
    endpoint: &str,
    signature: &str,
) -> Result<Option<serde_json::Value>, ()> {
    let calls = vec![serde_json::json!({
        "jsonrpc": "2.0",
        "id": 0,
        "method": "getTransaction",
        "params": [signature, {
            "encoding": "jsonParsed",
            "commitment": "confirmed",
            "maxSupportedTransactionVersion": 0,
        }],
    })];
    let results = rpc_batch_all(cluster, endpoint, calls).await;
    let Some(entry) = results.into_iter().next() else {
        return Err(());
    };
    if entry.get("error").is_some() {
        return Err(());
    }
    Ok(entry
        .get("result")
        .cloned()
        .filter(|value| !value.is_null()))
}

/// Posts a JSON-RPC batch and returns its entries. One retry, because the
/// public cluster answers a batch it is pacing with 429 and a retry usually
/// lands after the window; the refusal's own text comes back so the caller can
/// tell a paced provider from a chain that had nothing to say.
async fn rpc_batch(
    endpoint: &str,
    calls: Vec<serde_json::Value>,
) -> Result<Vec<serde_json::Value>, String> {
    let Some(client) = rpc_http() else {
        return Err("no http client".to_string());
    };
    let body =
        serde_json::to_vec(&serde_json::Value::Array(calls)).map_err(|error| error.to_string())?;

    for attempt in 0..2 {
        let response = client
            .post(endpoint)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.clone())
            .send()
            .await;
        let Ok(response) = response else {
            continue;
        };
        if response.status().is_success() {
            let text = response.text().await.map_err(|error| error.to_string())?;
            return serde_json::from_str::<serde_json::Value>(&text)
                .map_err(|error| error.to_string())?
                .as_array()
                .cloned()
                .ok_or_else(|| "batch answer was not a list".to_string());
        }
        let status = response.status();
        tracing::info!(status = %status, attempt, "settlement history batch was refused");
        if attempt == 1 {
            return Err(format!("HTTP {status}"));
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    Err("the batch was refused".to_string())
}
