//! Plan 0022, Phase 1 probe: does a wallet's answer, posted in the browser the
//! wallet opened, reach the installed app?
//!
//! One slot in memory and no database: the return page posts the query string it
//! was opened with, the app reads it once. Enough to prove the road end to end.
//!
//! Throwaway. Delete this file, its `pub mod probe;` line in `wallet.rs` and the
//! two routes in `router.rs` when plan 0022's Phase 3 replaces it.

use axum::{http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Long enough to switch back to the app, short enough to hold nothing for long.
const KEEP: Duration = Duration::from_secs(10 * 60);
/// A connect answer is a few kilobytes of base58; a larger body is not one.
const MAX_ANSWER: usize = 16 * 1024;

/// The last answer, and when it arrived. One slot: this proves a road, and two
/// people probing at once is not a case worth a map.
#[derive(Default)]
struct Slot(Option<(String, Instant)>);

fn slot() -> &'static Mutex<Slot> {
    static SLOT: OnceLock<Mutex<Slot>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(Slot::default()))
}

/// A lock poisoned by a panic in another request still holds a valid slot.
fn locked() -> std::sync::MutexGuard<'static, Slot> {
    slot()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Deserialize)]
pub struct AnswerBody {
    /// The query string the wallet opened, as the page saw it.
    pub answer: String,
}

#[derive(Serialize)]
pub struct Posted {
    pub posted: bool,
}

#[derive(Serialize)]
pub struct Latest {
    pub answer: Option<String>,
}

/// `POST /api/wallet/probe` — the return page, in whichever browser it runs.
pub async fn post_answer(
    Json(body): Json<AnswerBody>,
) -> Result<Json<Posted>, (StatusCode, String)> {
    if body.answer.len() > MAX_ANSWER {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "the answer is larger than a connect answer".into(),
        ));
    }
    *locked() = Slot(Some((body.answer, Instant::now())));
    Ok(Json(Posted { posted: true }))
}

/// `GET /api/wallet/probe` — the app reads the answer once it is there.
pub async fn get_answer() -> Json<Latest> {
    let answer = match locked().0.take() {
        Some((answer, at)) if at.elapsed() <= KEEP => Some(answer),
        _ => None,
    };
    Json(Latest { answer })
}
