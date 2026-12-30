//! The account handlers: signup, signin, signout and `me`.

use axum::extract::{Json, State};
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};

use super::credentials::{
    hash_off_thread, hash_password, normalize_email, normalize_username, validate_password,
    verify_off_thread, MAX_SIGNIN_PASSWORD_BYTES,
};
use super::session::{bearer_token, issue_session, require_user, token_hash};
use super::support::{frontend_base_url, internal, is_unique_violation, random_id, unix_now};
use super::users::{read_user, read_user_with_hash, User};
use crate::payments::{ApiError, ApiResult};

#[derive(Debug, Deserialize)]
pub struct SignupRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct SigninRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub user: User,
    pub token: String,
}

pub async fn signup(
    State(state): State<crate::AppState>,
    Json(request): Json<SignupRequest>,
) -> ApiResult<Json<AuthResponse>> {
    let email = normalize_email(&request.email)?;
    let password = validate_password(&request.password)?;
    let hash = hash_off_thread(password).await?;

    let connection = state.db.connect().map_err(internal)?;
    let now = unix_now();
    let user_id = random_id();

    let inserted = connection
        .execute(
            "INSERT INTO users (id, email, password_hash, wallet, created_at) \
             VALUES (?1, ?2, ?3, NULL, ?4)",
            (user_id.clone(), email.clone(), hash, now),
        )
        .await;

    match inserted {
        Ok(_) => {}
        Err(error) if is_unique_violation(&error) => {
            // The caller is told plainly — a signup form that answers "maybe"
            // is worse for the person who forgot they had an account — and the
            // address is told too, so an attempt to reuse it is not silent.
            // What keeps this from being a way to enumerate the user table is
            // the rate limit in front of the endpoint, not the wording.
            if crate::rate_limit::hit(
                &state.db,
                "signup-notice",
                &email,
                3,
                crate::rate_limit::HOUR,
            )
            .await
            .is_ok()
            {
                notice_existing_account(&email).await;
            }
            return Err(ApiError::BadRequest(
                "An account with that email already exists.".to_string(),
            ));
        }
        Err(error) => return Err(internal(error)),
    }

    let user = read_user(&connection, &user_id)
        .await?
        .ok_or_else(|| ApiError::Internal("the new account could not be read back".into()))?;
    let token = issue_session(&connection, &user.id).await?;

    Ok(Json(AuthResponse { user, token }))
}

pub async fn signin(
    State(state): State<crate::AppState>,
    Json(request): Json<SigninRequest>,
) -> ApiResult<Json<AuthResponse>> {
    let identifier = if request.email.contains('@') {
        normalize_email(&request.email)?
    } else {
        normalize_username(&request.email)?
            .ok_or_else(|| ApiError::BadRequest("Enter your username or email address.".into()))?
    };
    let connection = state.db.connect().map_err(internal)?;

    let Some((user, hash)) = read_user_with_hash(&connection, &identifier).await? else {
        // An identifier that names no account is paced by what was typed.
        crate::rate_limit::hit(
            &state.db,
            crate::rate_limit::SIGNIN_EMAIL,
            &identifier,
            10,
            15 * 60,
        )
        .await?;
        // Run the same password check as a real account, against a hash that
        // matches nothing, so the answer does not arrive faster and reveal
        // which identifiers exist.
        static DUMMY_HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let dummy = DUMMY_HASH
            .get_or_init(|| hash_password("payvand sign-in dummy").unwrap_or_default())
            .clone();
        if request.password.len() <= MAX_SIGNIN_PASSWORD_BYTES {
            let _ = verify_off_thread(request.password.clone(), dummy).await;
        }
        return Err(invalid_credentials());
    };
    // Per account, not just per address: one caller behind many proxies must
    // not turn a password into a guessing game either. The key is the account,
    // so typing its email and its username does not double the guesses, and a
    // new username does not reset them.
    crate::rate_limit::hit(
        &state.db,
        crate::rate_limit::SIGNIN_EMAIL,
        &user.id,
        10,
        15 * 60,
    )
    .await?;

    if request.password.len() > MAX_SIGNIN_PASSWORD_BYTES
        || !verify_off_thread(request.password, hash).await
    {
        return Err(invalid_credentials());
    }

    // Opportunistic cleanup keeps the sessions table from growing forever.
    let _ = connection
        .execute("DELETE FROM sessions WHERE expires_at <= ?", [unix_now()])
        .await;

    let token = issue_session(&connection, &user.id).await?;
    Ok(Json(AuthResponse { user, token }))
}

pub async fn signout(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<serde_json::Value>> {
    if let Some(token) = bearer_token(&headers) {
        let connection = state.db.connect().map_err(internal)?;
        let _ = connection
            .execute(
                "DELETE FROM sessions WHERE token_hash = ?",
                [token_hash(token)],
            )
            .await;
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

pub async fn me(State(state): State<crate::AppState>, headers: HeaderMap) -> ApiResult<Json<User>> {
    let user = require_user(&state.db, &headers).await?;
    Ok(Json(user))
}

#[derive(Debug, Deserialize)]
pub struct UpdateMeRequest {
    pub username: Option<String>,
}

pub async fn update_me(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Json(request): Json<UpdateMeRequest>,
) -> ApiResult<Json<User>> {
    let user = require_user(&state.db, &headers).await?;
    let username = normalize_username(&request.username.unwrap_or_default())?;

    let connection = state.db.connect().map_err(internal)?;
    let result = connection
        .execute(
            "UPDATE users SET username = ?1 WHERE id = ?2",
            (username, user.id.clone()),
        )
        .await;
    match result {
        Ok(_) => {}
        Err(error) if is_unique_violation(&error) => {
            return Err(ApiError::BadRequest(
                "That username is already taken.".to_string(),
            ));
        }
        Err(error) => return Err(internal(error)),
    }

    let updated = read_user(&connection, &user.id)
        .await?
        .ok_or_else(|| ApiError::Internal("the account could not be read back".into()))?;
    Ok(Json(updated))
}

/// Tells an address that someone tried to sign up with it, with the way back
/// in for the person who owns it. Deliberately fire-and-forget: a mail server
/// hiccup must not change what the caller is told.
async fn notice_existing_account(email: &str) {
    let recipient = email.to_string();
    let signin = format!("{}/signin", frontend_base_url());
    let text = format!(
        "Someone tried to create a Payvand account with this email address.\n\n\
         If that was you, you already have an account — sign in here:\n\n\
         {signin}\n\n\
         If you have forgotten your password, use \"Forgot password?\" on that page.\n\n\
         If it was not you, nothing has changed and you can ignore this message."
    );
    let html = crate::email::template::Layout::new(
        "Someone tried to sign up with this address. You already have an account.",
    )
    .heading("You already have an account")
    .paragraph("Someone tried to create a Payvand account with this email address.")
    .paragraph("If that was you, there is no need to sign up again. Sign in instead:")
    .button("Sign in to Payvand", &signin)
    .divider()
    .note("Forgotten your password? Use \"Forgot password?\" on the sign-in page.")
    .note("If it was not you, nothing has changed and you can ignore this message.")
    .footer("You are getting this because a signup was attempted with this address.")
    .finish();
    let message = crate::email::Email {
        subject: "A signup attempt for your Payvand account".to_string(),
        text,
        html,
    };
    match tokio::task::spawn_blocking(move || crate::email::send(&recipient, &message)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "[email] the signup notice could not be sent"),
        Err(error) => tracing::warn!(%error, "[email] the signup notice task failed"),
    }
}

fn invalid_credentials() -> ApiError {
    ApiError::BadRequest("That username or email and password combination is not valid.".into())
}

#[cfg(test)]
mod tests;
