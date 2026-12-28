//! `GET /api/me/progress`: the signed-in account's private XP, level and
//! badges, and the two reports the browser may make toward a badge.

use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::auth;
use crate::payments::{self, bad, ApiResult};

use super::rules::{page_event, EventKind};
use super::store::{self, award, Award};
use super::triggers::ACCOUNT_KEY;

/// The endpoint is private and cacheable only by the account: no shared cache
/// may keep it.
pub async fn progress(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let user = auth::require_user(&state.db, &headers).await?;
    let body = store::read(&state.db, &user.id).await?;
    let mut response = axum::Json(body).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}

/// A page the browser opened: `terms`, `privacy` or `learn/<slug>`.
#[derive(Debug, Deserialize)]
pub struct PageVisit {
    pub page: String,
}

/// Whether the account now has the event, so the browser can stop reporting it.
#[derive(Debug, Serialize)]
pub struct Reported {
    pub recorded: bool,
}

/// `POST /api/me/progress/pages` — a page a badge counts was opened. Nothing
/// proves it was read, which is why these events give no XP. Only known pages
/// are taken, so an account can write a few dozen rows at most.
pub async fn report_page(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
    Json(visit): Json<PageVisit>,
) -> ApiResult<Json<Reported>> {
    let user = auth::require_user(&state.db, &headers).await?;
    let (kind, source_key) =
        page_event(&visit.page).ok_or_else(|| bad("No badge counts that page."))?;
    award(
        &state.db,
        Award {
            user_id: &user.id,
            kind,
            source_key,
            created_at: auth::unix_now(),
        },
    )
    .await?;
    Ok(Json(Reported { recorded: true }))
}

/// `POST /api/me/progress/allowance` — the app sees a monthly allowance open.
/// An allowance can be opened without this API sending anything, so the app says
/// when to look; what counts is the linked wallet's budget account on chain.
pub async fn report_allowance(
    State(state): State<crate::AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Reported>> {
    let user = auth::require_user(&state.db, &headers).await?;
    if store::has_event(&state.db, &user.id, EventKind::AllowanceSet).await? {
        return Ok(Json(Reported { recorded: true }));
    }
    let Some(wallet) = user.wallet.filter(|wallet| !wallet.trim().is_empty()) else {
        return Ok(Json(Reported { recorded: false }));
    };
    // Each look is a cluster read, and a client may ask as often as it likes.
    crate::rate_limit::hit(
        &state.db,
        "progress-allowance",
        &user.id,
        6,
        crate::rate_limit::MINUTE,
    )
    .await?;
    let cluster = payments::default_cluster();
    let endpoint = payments::resolve_endpoint(None, &cluster)?;
    let buyer = payments::parse_pubkey(&wallet, "wallet")?;
    let recorded = payments::detect_allowance(&state.db, &endpoint, &cluster, &buyer)
        .await
        .is_some_and(|keys| !keys.is_empty());
    if recorded {
        award(
            &state.db,
            Award {
                user_id: &user.id,
                kind: EventKind::AllowanceSet,
                source_key: ACCOUNT_KEY,
                created_at: auth::unix_now(),
            },
        )
        .await?;
    }
    Ok(Json(Reported { recorded }))
}
