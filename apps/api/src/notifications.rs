//! In-app notifications for a signed-in account.
//!
//! Payment and allowance notices are mirrored here so a user still sees them
//! after a push was missed or closed. An admin can also send an internal notice
//! to chosen accounts or to every account; those are never pushed.

use std::collections::HashSet;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::admin;
use crate::auth;
use crate::payments::{bad, ApiError, ApiResult};

pub const KIND_PAYMENT: &str = "payment";
pub const KIND_ALLOWANCE: &str = "allowance";
pub const KIND_ADMIN: &str = "admin";

const LIST_LIMIT: i64 = 100;
const MAX_TITLE_CHARS: usize = 100;
const MAX_BODY_CHARS: usize = 1000;
const MAX_URL_CHARS: usize = 256;
const MAX_TARGETS: usize = 1000;

#[derive(Debug, Serialize)]
pub struct Notification {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub url: String,
    pub created_at: i64,
    pub read_at: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct NotificationsPage {
    pub items: Vec<Notification>,
    pub unread: i64,
}

/// Records one internal notification for an account.
pub async fn record(
    db: &libsql::Database,
    user_id: &str,
    kind: &str,
    title: &str,
    body: &str,
    url: &str,
) -> ApiResult<()> {
    let connection = db.connect().map_err(auth::internal)?;
    connection
        .execute(
            "INSERT INTO notifications (id, user_id, kind, title, body, url, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (
                auth::random_id(),
                user_id.to_string(),
                kind.to_string(),
                title.to_string(),
                body.to_string(),
                url.to_string(),
                auth::unix_now(),
            ),
        )
        .await
        .map_err(auth::internal)?;
    Ok(())
}

/// `GET /api/me/notifications`: latest notifications and the unread count.
pub async fn list(State(state): State<crate::AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;

    let mut rows = connection
        .query(
            "SELECT id, kind, title, body, url, created_at, read_at \
             FROM notifications WHERE user_id = ?1 \
             ORDER BY created_at DESC, rowid DESC LIMIT ?2",
            (user.id.clone(), LIST_LIMIT),
        )
        .await
        .map_err(auth::internal)?;
    let mut items = Vec::new();
    while let Some(row) = rows.next().await.map_err(auth::internal)? {
        items.push(Notification {
            id: row.get(0).map_err(auth::internal)?,
            kind: row.get(1).map_err(auth::internal)?,
            title: row.get(2).map_err(auth::internal)?,
            body: row.get(3).map_err(auth::internal)?,
            url: row.get(4).map_err(auth::internal)?,
            created_at: row.get(5).map_err(auth::internal)?,
            read_at: row.get(6).map_err(auth::internal)?,
        });
    }

    let mut unread_rows = connection
        .query(
            "SELECT COUNT(*) FROM notifications WHERE user_id = ?1 AND read_at IS NULL",
            [user.id.clone()],
        )
        .await
        .map_err(auth::internal)?;
    let unread: i64 = match unread_rows.next().await.map_err(auth::internal)? {
        Some(row) => row.get(0).map_err(auth::internal)?,
        None => 0,
    };

    let mut response = Json(NotificationsPage { items, unread }).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}

/// `POST /api/me/notifications/{id}/read`: marks one own notification read.
pub async fn mark_read(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    let affected = connection
        .execute(
            "UPDATE notifications SET read_at = COALESCE(read_at, ?1) \
             WHERE id = ?2 AND user_id = ?3",
            (auth::unix_now(), id, user.id),
        )
        .await
        .map_err(auth::internal)?;
    if affected == 0 {
        return Err(ApiError::NotFound(
            "No notification with that id.".to_string(),
        ));
    }
    Ok(Json(json!({ "ok": true })))
}

/// `POST /api/me/notifications/read-all`: marks every own notification read.
pub async fn mark_all_read(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let connection = state.db.connect().map_err(auth::internal)?;
    connection
        .execute(
            "UPDATE notifications SET read_at = ?1 \
             WHERE user_id = ?2 AND read_at IS NULL",
            (auth::unix_now(), user.id),
        )
        .await
        .map_err(auth::internal)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct AdminSendRequest {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub user_ids: Vec<String>,
    #[serde(default)]
    pub all_users: bool,
}

/// `POST /api/admin/notifications`: internal-only notice to selected accounts
/// or to every account. Nothing is sent to a push service.
pub async fn admin_send(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Json(request): Json<AdminSendRequest>,
) -> ApiResult<Json<Value>> {
    admin::require_admin(&state.db, &headers).await?;
    let sent = send_admin_notifications(&state.db, request).await?;
    Ok(Json(json!({ "ok": true, "sent": sent })))
}

async fn send_admin_notifications(
    db: &libsql::Database,
    request: AdminSendRequest,
) -> ApiResult<u64> {
    let title = clean_text(&request.title, MAX_TITLE_CHARS, "A title is required.")?;
    let body = clean_text(&request.body, MAX_BODY_CHARS, "A message is required.")?;
    let url = clean_url(request.url.as_deref().unwrap_or(""))?;

    let connection = db.connect().map_err(auth::internal)?;
    let now = auth::unix_now();

    let sent: u64 = if request.all_users {
        connection
            .execute(
                "INSERT INTO notifications (id, user_id, kind, title, body, url, created_at) \
                 SELECT lower(hex(randomblob(16))), u.id, ?1, ?2, ?3, ?4, ?5 FROM users u",
                (KIND_ADMIN, title, body, url, now),
            )
            .await
            .map_err(auth::internal)?
    } else {
        let mut seen = HashSet::new();
        let mut targets = Vec::new();
        for id in request.user_ids {
            let id = id.trim().to_string();
            if !id.is_empty() && seen.insert(id.clone()) {
                targets.push(id);
            }
        }
        if targets.is_empty() {
            return Err(bad("Choose at least one account."));
        }
        if targets.len() > MAX_TARGETS {
            return Err(bad("Choose at most 1000 accounts."));
        }
        let mut total = 0;
        for user_id in targets {
            total += connection
                .execute(
                    "INSERT INTO notifications (id, user_id, kind, title, body, url, created_at) \
                     SELECT lower(hex(randomblob(16))), u.id, ?1, ?2, ?3, ?4, ?5 \
                     FROM users u WHERE u.id = ?6",
                    (
                        KIND_ADMIN,
                        title.clone(),
                        body.clone(),
                        url.clone(),
                        now,
                        user_id,
                    ),
                )
                .await
                .map_err(auth::internal)?;
        }
        total
    };

    Ok(sent)
}

fn clean_text(raw: &str, max_chars: usize, empty_error: &str) -> ApiResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(bad(empty_error));
    }
    if trimmed.chars().count() > max_chars {
        return Err(bad(format!(
            "This text is too long. Use at most {max_chars} characters."
        )));
    }
    Ok(trimmed.to_string())
}

fn clean_url(raw: &str) -> ApiResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let valid = trimmed.chars().count() <= MAX_URL_CHARS
        && trimmed.starts_with('/')
        && !trimmed.starts_with("//")
        && !trimmed.chars().any(|c| c.is_whitespace() || c.is_control());
    if !valid {
        return Err(bad("The link must be an internal path that starts with /."));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn test_db() -> (libsql::Database, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!(
            "payvand-notifications-test-{}.db",
            auth::random_id()
        ));
        let db = libsql::Builder::new_local(&path)
            .build()
            .await
            .expect("temp db");
        crate::db::migrate(&db).await.expect("migrate");
        (db, path)
    }

    async fn user(db: &libsql::Database, id: &str) {
        db.connect()
            .expect("connect")
            .execute(
                "INSERT INTO users (id, email, password_hash, created_at) \
                 VALUES (?1, ?2, 'x', 0)",
                (id.to_string(), format!("{id}@example.com")),
            )
            .await
            .expect("user");
    }

    #[test]
    fn admin_copy_validation_checks_lengths_and_links() {
        assert!(clean_text("  Hello  ", 10, "A title is required.").is_ok());
        assert!(clean_text("   ", 10, "A title is required.").is_err());
        assert!(clean_text(&"x".repeat(11), 10, "A title is required.").is_err());
        assert!(clean_url("").is_ok());
        assert!(clean_url("/shops/1").is_ok());
        assert!(clean_url("https://example.com").is_err());
        assert!(clean_url("//evil.example").is_err());
        assert!(clean_url("/with space").is_err());
    }

    #[tokio::test]
    async fn record_lists_newest_first_and_marks_read() {
        let (db, path) = test_db().await;
        user(&db, "u1").await;
        user(&db, "u2").await;

        record(&db, "u1", KIND_PAYMENT, "One", "Body one", "/profile")
            .await
            .expect("record");
        record(&db, "u1", KIND_ADMIN, "Two", "Body two", "")
            .await
            .expect("record");
        record(&db, "u2", KIND_ADMIN, "Other", "Not u1", "")
            .await
            .expect("record");

        let connection = db.connect().expect("connect");
        let mut rows = connection
            .query(
                "SELECT id, title FROM notifications WHERE user_id = 'u1' \
                 ORDER BY created_at DESC, rowid DESC",
                (),
            )
            .await
            .expect("query");
        let row = rows.next().await.expect("next").expect("row");
        let latest_id: String = row.get(0).expect("id");
        assert_eq!(row.get::<String>(1).expect("title"), "Two");

        let affected = connection
            .execute(
                "UPDATE notifications SET read_at = 7 WHERE id = ?1 AND user_id = 'u1'",
                [latest_id],
            )
            .await
            .expect("mark");
        assert_eq!(affected, 1);
        let _ = std::fs::remove_file(path);
    }

    async fn notice_rows(
        db: &libsql::Database,
        user_id: &str,
    ) -> Vec<(String, String, String, String)> {
        let connection = db.connect().expect("connect");
        let mut rows = connection
            .query(
                "SELECT kind, title, body, url FROM notifications WHERE user_id = ?1",
                [user_id.to_string()],
            )
            .await
            .expect("query");
        let mut found = Vec::new();
        while let Some(row) = rows.next().await.expect("next") {
            found.push((
                row.get(0).expect("kind"),
                row.get(1).expect("title"),
                row.get(2).expect("body"),
                row.get(3).expect("url"),
            ));
        }
        found
    }

    #[tokio::test]
    async fn selected_accounts_get_one_trimmed_notice_each() {
        let (db, path) = test_db().await;
        user(&db, "u1").await;
        user(&db, "u2").await;
        user(&db, "u3").await;

        let sent = send_admin_notifications(
            &db,
            AdminSendRequest {
                title: "  Service update  ".into(),
                body: "  New features are live.  ".into(),
                url: Some("/profile".into()),
                user_ids: vec!["u1".into(), "u1".into(), "missing".into(), " u2 ".into()],
                all_users: false,
            },
        )
        .await
        .expect("send");
        assert_eq!(sent, 2);
        for id in ["u1", "u2"] {
            assert_eq!(
                notice_rows(&db, id).await,
                vec![(
                    KIND_ADMIN.to_string(),
                    "Service update".to_string(),
                    "New features are live.".to_string(),
                    "/profile".to_string(),
                )],
                "{id} gets one notice"
            );
        }
        assert!(notice_rows(&db, "u3").await.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn all_users_sends_to_every_account_and_empty_targets_are_refused() {
        let (db, path) = test_db().await;
        user(&db, "u1").await;
        user(&db, "u2").await;

        let sent = send_admin_notifications(
            &db,
            AdminSendRequest {
                title: "Hello".into(),
                body: "Everyone gets this".into(),
                url: None,
                user_ids: vec!["u1".into()],
                all_users: true,
            },
        )
        .await
        .expect("all users");
        assert_eq!(sent, 2);
        assert_eq!(notice_rows(&db, "u1").await.len(), 1);
        assert_eq!(notice_rows(&db, "u2").await.len(), 1);

        let none = send_admin_notifications(
            &db,
            AdminSendRequest {
                title: "Hello".into(),
                body: "No target".into(),
                url: None,
                user_ids: vec![],
                all_users: false,
            },
        )
        .await;
        assert!(matches!(none, Err(ApiError::BadRequest(_))));
        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn admin_copy_and_link_are_validated_before_any_insert() {
        let (db, path) = test_db().await;
        user(&db, "u1").await;

        for request in [
            AdminSendRequest {
                title: "  ".into(),
                body: "Body".into(),
                url: None,
                user_ids: vec!["u1".into()],
                all_users: false,
            },
            AdminSendRequest {
                title: "Title".into(),
                body: "x".repeat(MAX_BODY_CHARS + 1),
                url: None,
                user_ids: vec!["u1".into()],
                all_users: false,
            },
            AdminSendRequest {
                title: "Title".into(),
                body: "Body".into(),
                url: Some("https://example.com".into()),
                user_ids: vec!["u1".into()],
                all_users: false,
            },
        ] {
            let result = send_admin_notifications(&db, request).await;
            assert!(matches!(result, Err(ApiError::BadRequest(_))));
        }
        assert!(notice_rows(&db, "u1").await.is_empty());
        let _ = std::fs::remove_file(path);
    }
}
