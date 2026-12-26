//! The `users` table: the account shape and the queries that read it.

use serde::{Deserialize, Serialize};

use super::support::{internal, nullable_text};
use crate::payments::ApiResult;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub email: String,
    pub username: Option<String>,
    pub wallet: Option<String>,
    pub created_at: i64,
}

pub(crate) async fn read_user(
    connection: &libsql::Connection,
    id: &str,
) -> ApiResult<Option<User>> {
    let mut rows = connection
        .query(
            "SELECT id, email, username, wallet, created_at FROM users WHERE id = ?",
            [id],
        )
        .await
        .map_err(internal)?;
    read_user_row(&mut rows).await
}

/// Reads an account by its email or its username, returning the hash alongside
/// it so the caller can check the password. `identifier` must already be
/// normalised (trimmed and lowercased) by the caller. The two sets cannot
/// overlap: an email holds `@`, which a username may not.
pub(super) async fn read_user_with_hash(
    connection: &libsql::Connection,
    identifier: &str,
) -> ApiResult<Option<(User, String)>> {
    let mut rows = connection
        .query(
            "SELECT id, email, username, wallet, created_at, password_hash \
             FROM users WHERE email = ?1 OR username = ?1 LIMIT 1",
            [identifier],
        )
        .await
        .map_err(internal)?;

    match rows.next().await.map_err(internal)? {
        Some(row) => {
            let user = decode_user(&row)?;
            let hash: String = row.get(5).map_err(internal)?;
            Ok(Some((user, hash)))
        }
        None => Ok(None),
    }
}

/// Decodes the next row of an `id, email, username, wallet, created_at`
/// selection.
pub(super) async fn read_user_row(rows: &mut libsql::Rows) -> ApiResult<Option<User>> {
    match rows.next().await.map_err(internal)? {
        Some(row) => Ok(Some(decode_user(&row)?)),
        None => Ok(None),
    }
}

fn decode_user(row: &libsql::Row) -> ApiResult<User> {
    Ok(User {
        id: row.get(0).map_err(internal)?,
        email: row.get(1).map_err(internal)?,
        username: nullable_text(row, 2)?,
        wallet: nullable_text(row, 3)?,
        created_at: row.get(4).map_err(internal)?,
    })
}

/// The account a seller's wallet address belongs to, if one is linked to it.
///
/// Invoices name a wallet, and the API looks the account up from it, because a
/// payment code is data a stranger can edit: trusting an account id from one
/// would let the payer choose whose discount list prices an invoice.
pub(crate) async fn seller_account(
    db: &libsql::Database,
    wallet: &str,
) -> ApiResult<Option<String>> {
    let wallet = wallet.trim();
    if wallet.is_empty() {
        return Ok(None);
    }
    let connection = db.connect().map_err(internal)?;
    let mut rows = connection
        .query("SELECT id FROM users WHERE wallet = ?1", [wallet])
        .await
        .map_err(internal)?;
    match rows.next().await.map_err(internal)? {
        Some(row) => Ok(Some(row.get(0).map_err(internal)?)),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests;
