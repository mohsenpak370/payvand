//! Small helpers the rest of the crate leans on: random ids, the clock,
//! error mapping and row decoding.

use crate::payments::{ApiError, ApiResult};

/// 16 random bytes, hex encoded — used for user ids and session tokens.
pub(crate) fn random_id() -> String {
    hex(&random_bytes::<16>())
}

pub(super) fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    // `getrandom` is already in the tree through argon2; it reads the OS CSPRNG.
    getrandom::fill(&mut bytes).expect("the operating system RNG failed");
    bytes
}

pub(super) fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub(crate) fn internal(error: impl std::fmt::Display) -> ApiError {
    ApiError::Internal(error.to_string())
}

pub(crate) fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

/// SQLite's extended result codes for a duplicate key: a unique index or a
/// primary key. The primary `SQLITE_CONSTRAINT` (19) covers every constraint —
/// NOT NULL, CHECK, foreign key too — so it is not enough on its own and those
/// answers fall through to the message check below.
const SQLITE_CONSTRAINT_PRIMARYKEY: i32 = 1555;
const SQLITE_CONSTRAINT_UNIQUE: i32 = 2067;

fn is_duplicate_key(code: i32) -> bool {
    code == SQLITE_CONSTRAINT_PRIMARYKEY || code == SQLITE_CONSTRAINT_UNIQUE
}

/// Whether an insert or update lost a duplicate-key race.
///
/// Matched on the driver's code first: an upgraded libSQL that rephrases the
/// message must not turn a duplicate wallet or code into a 500. The text check
/// stays as a fallback for a path that answers without a code — a remote server
/// speaks its own error shape — and for one release after this change.
pub(crate) fn is_unique_violation(error: &libsql::Error) -> bool {
    match error {
        libsql::Error::SqliteFailure(code, _) => is_duplicate_key(*code),
        // The remote shape carries the code and the extended code; on either
        // side of the pair, a duplicate key is a duplicate key.
        libsql::Error::RemoteSqliteFailure(code, extended, _) => {
            is_duplicate_key(*code) || is_duplicate_key(*extended)
        }
        _ => error.to_string().contains("UNIQUE constraint failed"),
    }
}

pub(crate) fn nullable_text(row: &libsql::Row, index: i32) -> ApiResult<Option<String>> {
    match row.get::<libsql::Value>(index).map_err(internal)? {
        libsql::Value::Null => Ok(None),
        libsql::Value::Text(text) => Ok(Some(text)),
        other => Err(ApiError::Internal(format!(
            "unexpected value in column {index}: {other:?}"
        ))),
    }
}

/// Where emailed links point. `FRONTEND_BASE_URL` in production (Beacon
/// names it the same), localhost in development.
pub(crate) fn frontend_base_url() -> String {
    std::env::var("FRONTEND_BASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(|value| value.trim_end_matches('/').to_string())
        .unwrap_or_else(|| "http://localhost:3000".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The code decides, even when the message says nothing: this is the
    /// libSQL upgrade the old text match would have broken on.
    #[test]
    fn a_duplicate_key_is_matched_by_code_alone() {
        assert!(is_unique_violation(&libsql::Error::SqliteFailure(
            SQLITE_CONSTRAINT_UNIQUE,
            String::new()
        )));
        assert!(is_unique_violation(&libsql::Error::SqliteFailure(
            SQLITE_CONSTRAINT_PRIMARYKEY,
            String::new()
        )));
        assert!(is_unique_violation(&libsql::Error::RemoteSqliteFailure(
            19,
            SQLITE_CONSTRAINT_UNIQUE,
            String::new()
        )));
    }

    /// Another constraint is not a duplicate key: a NOT NULL or CHECK failure
    /// keeps its 500 rather than being reported as "already exists".
    #[test]
    fn another_constraint_is_not_a_duplicate() {
        assert!(!is_unique_violation(&libsql::Error::SqliteFailure(
            275,
            "NOT NULL constraint failed: users.email".to_string()
        )));
        assert!(!is_unique_violation(&libsql::Error::SqliteFailure(
            19,
            "FOREIGN KEY constraint failed".to_string()
        )));
    }

    /// The text check is still there for an answer that carries no code.
    #[test]
    fn the_message_remains_a_fallback() {
        assert!(is_unique_violation(&libsql::Error::Misuse(
            "UNIQUE constraint failed: users.email".to_string()
        )));
    }

    /// And the shape the driver actually raises was checked against the driver
    /// itself, not only against the variants this file constructs: a libSQL
    /// release that moves the code to another field would fail here.
    #[tokio::test]
    async fn the_drivers_own_duplicate_error_matches() {
        let db = libsql::Builder::new_local(":memory:")
            .build()
            .await
            .expect("in-memory db");
        let connection = db.connect().expect("connection");
        connection
            .execute(
                "CREATE TABLE t (id TEXT PRIMARY KEY, email TEXT NOT NULL UNIQUE)",
                (),
            )
            .await
            .expect("table");
        connection
            .execute("INSERT INTO t VALUES ('1', 'a@example.com')", ())
            .await
            .expect("first row");

        let duplicate = connection
            .execute("INSERT INTO t VALUES ('2', 'a@example.com')", ())
            .await
            .expect_err("a duplicate email must be refused");
        assert!(
            is_unique_violation(&duplicate),
            "the driver's own duplicate error was not recognised: {duplicate:?}"
        );

        let not_null = connection
            .execute("INSERT INTO t VALUES ('3', NULL)", ())
            .await
            .expect_err("a null email must be refused");
        assert!(
            !is_unique_violation(&not_null),
            "a NOT NULL failure is not a duplicate key: {not_null:?}"
        );
    }
}
