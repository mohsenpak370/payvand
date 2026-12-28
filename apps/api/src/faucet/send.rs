//! Signing, sending and confirming a transaction this server pays for: the
//! starter tokens, and a badge's NFT.

use solana_commitment_config::CommitmentConfig;
use solana_rpc_client::nonblocking::rpc_client::RpcClient;
use solana_sdk::instruction::Instruction;
use solana_sdk::signature::Signature;
use solana_sdk::signer::keypair::Keypair;
use solana_sdk::signer::Signer;
use solana_sdk::transaction::Transaction;
use std::time::Duration;

use crate::payments::{self, ApiError, ApiResult};

/// What became of a transaction this server sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Submitted {
    /// The cluster has it, and it succeeded.
    Landed(String),
    /// It was refused, or it reached a block and failed: nothing it asked for
    /// happened.
    Failed,
    /// Sent, or perhaps sent, and not seen in time. It may still land.
    Unseen(String),
}

/// Sends the starter tokens and answers with the signature. A failure is an
/// error, so the caller gives the claim back; a transfer that may have gone out
/// unseen keeps the claim rather than risk paying the same account twice.
pub(super) async fn send(
    cluster: &str,
    treasury: &Keypair,
    instructions: Vec<Instruction>,
) -> ApiResult<String> {
    match submit(cluster, treasury, &[], &instructions).await? {
        Submitted::Landed(signature) | Submitted::Unseen(signature) => Ok(signature),
        Submitted::Failed => Err(ApiError::Internal(
            "The starter tokens could not be sent. Try again in a moment.".into(),
        )),
    }
}

/// Builds, signs and sends one transaction paid by `payer`, and waits for the
/// cluster's verdict. An error means nothing was sent.
///
/// The signature is checked rather than assumed: a send that errors can still
/// have reached the cluster, so it only counts as failed after the cluster has
/// been asked and says it has no such transaction, and never when the send broke
/// off without an answer.
pub(crate) async fn submit(
    cluster: &str,
    payer: &Keypair,
    signers: &[&Keypair],
    instructions: &[Instruction],
) -> ApiResult<Submitted> {
    let endpoint = payments::resolve_endpoint(None, cluster)?;
    let blockhash = payments::with_fallback(cluster, &endpoint, |url| async move {
        RpcClient::new_with_commitment(url, CommitmentConfig::confirmed())
            .get_latest_blockhash()
            .await
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|reason| {
        tracing::warn!(
            reason = %payments::redact_urls(&reason),
            "no blockhash for a server-paid transaction"
        );
        ApiError::Internal("The cluster did not answer. Try again.".into())
    })?;
    let mut all = vec![payer];
    all.extend_from_slice(signers);
    let transaction =
        Transaction::new_signed_with_payer(instructions, Some(&payer.pubkey()), &all, blockhash);
    let Some(signature) = transaction.signatures.first().copied() else {
        return Err(ApiError::Internal(
            "A server-paid transaction was not signed.".into(),
        ));
    };

    // The same signed bytes on the fallback: a provider refusal is not a
    // verdict, and resending cannot pay twice because the signature is fixed.
    let send = |url: String| {
        let transaction = transaction.clone();
        async move {
            RpcClient::new_with_commitment(url, CommitmentConfig::confirmed())
                .send_transaction(&transaction)
                .await
                .map_err(|error| error.to_string())
        }
    };
    let sent = payments::send_with_fallback(cluster, &endpoint, signature, send).await;
    if let Err(reason) = &sent {
        // Preflight rejections are the common case here (an empty treasury, a
        // frozen token account). Give the cluster a moment to prove otherwise.
        tracing::warn!(
            reason = %payments::redact_urls(reason),
            "a server-paid transaction was not accepted"
        );
    }
    // A send that went through is worth half a minute of waiting; one that
    // errored gets three tries to prove it landed anyway, then counts as failed.
    let waits = if sent.is_ok() { 15 } else { 3 };
    let rpc = RpcClient::new_with_commitment(endpoint, CommitmentConfig::confirmed());
    if let Some(verdict) = settle(&rpc, &signature, waits).await {
        return Ok(verdict);
    }
    if sent.is_err_and(|reason| !broke_off(&reason)) {
        return Ok(Submitted::Failed);
    }
    tracing::warn!(%signature, "a server-paid transaction was not confirmed in time");
    Ok(Submitted::Unseen(signature.to_string()))
}

/// Whether a send ended without an answer, so the bytes may have been forwarded.
/// A refusal, from the chain or from a provider's rate limit, is an answer.
fn broke_off(reason: &str) -> bool {
    let reason = reason.to_lowercase();
    !reason.contains("429")
        && [
            "timed out",
            "timeout",
            "error sending request",
            "error decoding response body",
            "connection reset",
            "http status server error",
        ]
        .iter()
        .any(|marker| reason.contains(marker))
}

/// Waits for the cluster's verdict on a submitted transaction: `None` when it
/// never saw one.
async fn settle(rpc: &RpcClient, signature: &Signature, waits: usize) -> Option<Submitted> {
    for _ in 0..waits {
        match rpc.get_signature_statuses(&[*signature]).await {
            Ok(statuses) => {
                if let Some(status) = statuses.value.into_iter().next().flatten() {
                    return Some(match status.err {
                        None => Submitted::Landed(signature.to_string()),
                        Some(error) => {
                            tracing::error!(%error, %signature, "a server-paid transaction failed");
                            Submitted::Failed
                        }
                    });
                }
            }
            Err(error) => tracing::warn!(%error, "signature status read failed"),
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::broke_off;

    #[test]
    fn only_a_send_without_an_answer_may_still_land() {
        for reason in [
            "operation timed out",
            "error sending request for url (https://rpc.example)",
            "HTTP status server error (502 Bad Gateway) for url (https://rpc.example)",
        ] {
            assert!(broke_off(reason), "{reason}");
        }
        for reason in [
            "RPC response error -32002: Transaction simulation failed: custom program error: 0x1",
            "HTTP status client error (429 Too Many Requests) for url (https://rpc.example)",
        ] {
            assert!(!broke_off(reason), "{reason}");
        }
    }
}
