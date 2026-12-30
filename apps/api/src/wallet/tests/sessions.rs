//! Plan 0022: a wallet's answer waiting in the API for the app that asked.

use axum::extract::{Json as JsonExtractor, State as StateExtractor};
use axum::http::HeaderMap;

use crate::auth;
use crate::payments::ApiError;
use crate::wallet::fixtures::test_state;

/// Plan 0022, Phase 2: the app reads its answer once, and only with the token it
/// kept. The secrets never sit in the row, and the answer waits sealed.
#[tokio::test]
async fn a_wallet_session_is_read_once_by_its_own_app() {
    use crate::wallet::model::SessionAnswerRequest;
    use crate::wallet::sessions::{answer, create, poll, POLL_HEADER};
    use axum::extract::Path as PathExtractor;

    let (state, _path) = test_state().await;

    let created = create(StateExtractor(state.clone()), HeaderMap::new())
        .await
        .expect("create")
        .0;
    assert_ne!(created.poll_token, created.answer_key);

    // The row holds digests and nothing else the caller gave it.
    let connection = state.db.connect().expect("db");
    let (poll_hash, answer_hash, stored_answer) = {
        let mut rows = connection
            .query(
                "SELECT poll_hash, answer_hash, answer FROM wallet_sessions WHERE id = ?1",
                [created.id.clone()],
            )
            .await
            .expect("query");
        let row = rows.next().await.expect("next").expect("row");
        (
            row.get::<String>(0).expect("poll"),
            row.get::<String>(1).expect("answer"),
            row.get::<Option<String>>(2).expect("answer"),
        )
    };
    assert_ne!(poll_hash, created.poll_token);
    assert_ne!(answer_hash, created.answer_key);
    assert_eq!(stored_answer, None);

    let poll_with = |token: &str| {
        let mut map = HeaderMap::new();
        map.insert(POLL_HEADER, token.parse().expect("header"));
        map
    };

    // A wrong token cannot read a pending session.
    let refused = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        poll_with("not-the-token"),
    )
    .await;
    assert!(matches!(refused, Err(ApiError::NotFound(_))));

    // A wrong answer key writes nothing.
    let mismatched = answer(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        JsonExtractor(SessionAnswerRequest {
            key: "not-the-key".into(),
            answer: "?data=x".into(),
        }),
    )
    .await;
    assert!(matches!(mismatched, Err(ApiError::NotFound(_))));
    let still_pending = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        poll_with(&created.poll_token),
    )
    .await
    .expect("poll")
    .0;
    assert_eq!(still_pending.state, "pending");

    // The right key stores it, once.
    let _ = answer(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        JsonExtractor(SessionAnswerRequest {
            key: created.answer_key.clone(),
            answer: "?data=sealed&nonce=n".into(),
        }),
    )
    .await
    .expect("answer");
    let twice = answer(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        JsonExtractor(SessionAnswerRequest {
            key: created.answer_key.clone(),
            answer: "?data=other".into(),
        }),
    )
    .await;
    assert!(
        matches!(twice, Err(ApiError::Conflict(_))),
        "a second answer must not replace the first"
    );

    // The app reads it once.
    let read = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        poll_with(&created.poll_token),
    )
    .await
    .expect("poll")
    .0;
    assert_eq!(read.state, "answered");
    assert_eq!(read.answer.as_deref(), Some("?data=sealed&nonce=n"));

    // And not again.
    let again = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        poll_with(&created.poll_token),
    )
    .await;
    assert!(matches!(again, Err(ApiError::Conflict(_))));
}

/// Two requests racing on one session: only one answer is stored, and only one
/// poll receives it.
#[tokio::test]
async fn racing_requests_cannot_store_or_read_the_answer_twice() {
    use crate::wallet::model::SessionAnswerRequest;
    use crate::wallet::sessions::{answer, create, poll, POLL_HEADER};
    use axum::extract::Path as PathExtractor;

    let (state, _path) = test_state().await;
    let created = create(StateExtractor(state.clone()), HeaderMap::new())
        .await
        .expect("create")
        .0;

    let store = |text: &'static str| {
        let state = state.clone();
        let id = created.id.clone();
        let key = created.answer_key.clone();
        async move {
            answer(
                StateExtractor(state),
                PathExtractor(id),
                JsonExtractor(SessionAnswerRequest {
                    key,
                    answer: text.into(),
                }),
            )
            .await
        }
    };
    let (first, second) = tokio::join!(store("?data=one"), store("?data=two"));
    let stored = [first, second];
    assert_eq!(
        stored.iter().filter(|result| result.is_ok()).count(),
        1,
        "only one of two racing answers is stored"
    );
    assert_eq!(
        stored
            .iter()
            .filter(|result| matches!(result, Err(ApiError::Conflict(_))))
            .count(),
        1,
        "the loser hears the same conflict as a retry"
    );

    let read = || {
        let state = state.clone();
        let id = created.id.clone();
        let token = created.poll_token.clone();
        async move {
            let mut headers = HeaderMap::new();
            headers.insert(POLL_HEADER, token.parse().expect("header"));
            poll(StateExtractor(state), PathExtractor(id), headers).await
        }
    };
    let (first, second) = tokio::join!(read(), read());
    let reads = [first, second];
    assert_eq!(
        reads.iter().filter(|result| result.is_ok()).count(),
        1,
        "only one of two racing polls gets the answer"
    );
    assert_eq!(
        reads
            .iter()
            .filter(|result| matches!(result, Err(ApiError::Conflict(_))))
            .count(),
        1
    );
}

/// A session past its ten minutes is gone, and so is its row.
#[tokio::test]
async fn an_expired_wallet_session_is_gone() {
    use crate::wallet::sessions::{create, poll, POLL_HEADER};
    use axum::extract::Path as PathExtractor;

    let (state, _path) = test_state().await;
    let created = create(StateExtractor(state.clone()), HeaderMap::new())
        .await
        .expect("create")
        .0;

    let connection = state.db.connect().expect("db");
    connection
        .execute(
            "UPDATE wallet_sessions SET expires_at = ?1 WHERE id = ?2",
            (auth::unix_now() - 1, created.id.clone()),
        )
        .await
        .expect("age the session");

    let mut headers = HeaderMap::new();
    headers.insert(POLL_HEADER, created.poll_token.parse().expect("header"));
    let gone = poll(
        StateExtractor(state.clone()),
        PathExtractor(created.id.clone()),
        headers,
    )
    .await;
    assert!(matches!(gone, Err(ApiError::NotFound(_))));

    let mut rows = connection
        .query(
            "SELECT COUNT(*) FROM wallet_sessions WHERE id = ?1",
            [created.id],
        )
        .await
        .expect("count");
    let row = rows.next().await.expect("next").expect("row");
    assert_eq!(row.get::<i64>(0).expect("count"), 0);
}
