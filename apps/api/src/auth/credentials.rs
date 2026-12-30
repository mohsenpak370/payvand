//! What a person types in: email normalisation and password rules/hashing.

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};

use crate::payments::{ApiError, ApiResult};

pub const MIN_PASSWORD_LEN: usize = 8;
/// The longest password a new account or a reset may choose, in characters.
pub const MAX_PASSWORD_LEN: usize = 128;
/// The longest password a sign-in hashes, in bytes. Wider than the rule above,
/// so an account made before that rule can still sign in.
pub(super) const MAX_SIGNIN_PASSWORD_BYTES: usize = 4 * 1024;

pub fn hash_password(password: &str) -> ApiResult<String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|error| ApiError::Internal(format!("could not hash the password: {error}")))
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    PasswordHash::new(stored)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

/// A handler must not run Argon2 on a worker thread — a handful of sign-ins
/// would hold the threads the rest of the API answers on — so it goes to the
/// blocking pool the email sends use. The pure functions stay synchronous for
/// their tests.
pub(super) async fn hash_off_thread(password: String) -> ApiResult<String> {
    tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|error| ApiError::Internal(format!("the password hash task failed: {error}")))?
}

/// As `hash_off_thread`. A panicked task reads as a wrong password: the same
/// refusal an unusable stored hash already gets.
pub(super) async fn verify_off_thread(password: String, stored: String) -> bool {
    tokio::task::spawn_blocking(move || verify_password(&password, &stored))
        .await
        .unwrap_or(false)
}

pub(crate) fn normalize_username(username: &str) -> ApiResult<Option<String>> {
    let trimmed = username.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let normalized = trimmed.to_lowercase();
    if normalized.len() < 3 || normalized.len() > 32 {
        return Err(ApiError::BadRequest(
            "A username must be between 3 and 32 characters.".into(),
        ));
    }
    if !normalized
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(ApiError::BadRequest(
            "A username may only use letters, numbers, dots, hyphens and underscores.".into(),
        ));
    }
    Ok(Some(normalized))
}

pub(crate) fn normalize_email(email: &str) -> ApiResult<String> {
    let normalized = email.trim().to_lowercase();
    if !normalized.is_empty()
        && normalized.len() <= 254
        && !normalized.chars().any(char::is_whitespace)
        && normalized.matches('@').count() == 1
        && {
            let (local, domain) = normalized.split_once('@').expect("one @ above");
            !local.is_empty() && domain.contains('.') && !domain.starts_with('.')
        }
    {
        return Ok(normalized);
    }
    Err(ApiError::BadRequest("Enter a valid email address.".into()))
}

pub(super) fn validate_password(password: &str) -> ApiResult<String> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(ApiError::BadRequest(format!(
            "The password must be at least {MIN_PASSWORD_LEN} characters."
        )));
    }
    if password.chars().count() > MAX_PASSWORD_LEN {
        return Err(ApiError::BadRequest(format!(
            "The password must be at most {MAX_PASSWORD_LEN} characters."
        )));
    }
    Ok(password.to_string())
}

#[cfg(test)]
mod tests;
