//! The invoice behind a short payment link.
//!
//! A link names the invoice's address, a key and its prices, and nothing else;
//! the seller, the texts and the receipt are read back from here. The page then
//! re-derives every address from what it read and compares the prices with the
//! link, so a row that was edited is refused rather than paid.

use super::error::{ApiError, ApiResult};
use super::model::PaymentRecord;

/// Bytes of randomness in a link's key. The address of a paid invoice is public
/// on chain, and this is what keeps its receipt from being public with it.
const KEY_BYTES: usize = 8;
/// Longer than any key: 8 bytes are at most 11 base58 characters.
const MAX_KEY_LEN: usize = 16;

/// Stores the invoice's payload under a fresh key and returns it, key included.
///
/// Not best effort, unlike the history rows: a short link whose row was never
/// written opens nothing, so the caller must not hand one out.
pub(crate) async fn issue_code(
    db: &libsql::Database,
    record: &PaymentRecord,
    shop_id: Option<&str>,
) -> ApiResult<String> {
    let mut bytes = [0u8; KEY_BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|error| ApiError::Internal(format!("link key randomness: {error}")))?;
    let key = bs58::encode(bytes).into_string();
    let payload = record.qr_payload(&key, shop_id);

    let written = async {
        let connection = db.connect()?;
        connection
            .execute(
                "INSERT INTO invoice_codes (id, key, payload, created_at) VALUES (?1, ?2, ?3, ?4)",
                libsql::params![
                    record.id.clone(),
                    key,
                    payload.clone(),
                    crate::auth::unix_now()
                ],
            )
            .await
    }
    .await;
    written.map_err(|error| ApiError::Internal(format!("invoice code not stored: {error}")))?;
    Ok(payload)
}

/// The payload a link names. A wrong key is told the same as an unknown
/// address: whether the invoice exists is not the caller's business.
pub(crate) async fn read_code(db: &libsql::Database, id: &str, key: &str) -> ApiResult<String> {
    let unknown = || ApiError::NotFound("This payment link does not exist.".into());
    if key.is_empty() || key.len() > MAX_KEY_LEN {
        return Err(unknown());
    }
    let read = async {
        let connection = db.connect()?;
        let mut rows = connection
            .query(
                "SELECT payload FROM invoice_codes WHERE id = ?1 AND key = ?2",
                libsql::params![id.to_string(), key.to_string()],
            )
            .await?;
        match rows.next().await? {
            Some(row) => row.get::<String>(0).map(Some),
            None => Ok(None),
        }
    }
    .await;
    read.map_err(|error: libsql::Error| {
        ApiError::Internal(format!("invoice code not readable: {error}"))
    })?
    .ok_or_else(unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::payments::create_payment;
    use crate::payments::test_support::{sample_request, temp_db};

    #[tokio::test]
    async fn a_code_is_read_back_only_with_its_key() {
        let (db, path) = temp_db().await;
        let record = create_payment(sample_request()).expect("valid request");
        let payload = issue_code(&db, &record, None).await.expect("stored");
        let json: serde_json::Value = serde_json::from_str(&payload).expect("json");
        let key = json["key"].as_str().expect("key");
        assert_eq!(json["id"], record.id);

        let read = read_code(&db, &record.id, key).await.expect("read");
        assert_eq!(read, payload);
        for wrong in ["", "nope", &"a".repeat(MAX_KEY_LEN + 1)] {
            assert!(matches!(
                read_code(&db, &record.id, wrong).await,
                Err(ApiError::NotFound(_))
            ));
        }

        // The same invoice posted again gets its own key and leaves the first
        // link as it was.
        let again = issue_code(&db, &record, None).await.expect("stored again");
        assert_ne!(again, payload);
        assert_eq!(
            read_code(&db, &record.id, key).await.expect("still there"),
            payload
        );
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn a_code_that_cannot_be_stored_is_an_error() {
        let (db, path) = temp_db().await;
        db.connect()
            .expect("connection")
            .execute("DROP TABLE invoice_codes", ())
            .await
            .expect("drop");
        let record = create_payment(sample_request()).expect("valid request");
        assert!(issue_code(&db, &record, None).await.is_err());
        let _ = std::fs::remove_file(path);
    }
}
