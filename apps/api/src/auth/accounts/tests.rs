use super::*;
use crate::auth::test_support::test_state;
use axum::http::{header, HeaderMap};
use std::time::Duration;

const PASSWORD: &str = "correct horse battery staple";

fn bearer(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        format!("Bearer {token}").parse().expect("header"),
    );
    headers
}

async fn signed_up(state: &crate::AppState, email: &str) -> AuthResponse {
    signup(
        State(state.clone()),
        Json(SignupRequest {
            email: email.into(),
            password: PASSWORD.into(),
        }),
    )
    .await
    .expect("signup")
    .0
}

/// The check runs on the blocking pool, so a busy pool can only delay it: a
/// wrong password keeps the refusal the contract documents (400 for
/// `/api/auth/signin`), never a 500 from the wait.
#[test]
fn a_wrong_password_is_refused_while_the_blocking_pool_is_busy() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        let (state, path) = test_state().await;
        let email = "blocked@example.com";
        let _ = signed_up(&state, email).await;

        // The pool's only thread, held until this test lets it go.
        let (release, held) = std::sync::mpsc::channel::<()>();
        let busy = tokio::task::spawn_blocking(move || {
            let _ = held.recv_timeout(Duration::from_secs(10));
        });
        let mut signin = Box::pin(signin(
            State(state.clone()),
            Json(SigninRequest {
                email: email.into(),
                password: "wrong password".into(),
            }),
        ));
        assert!(
            tokio::time::timeout(Duration::from_millis(100), &mut signin)
                .await
                .is_err(),
            "the check waits for the blocking pool instead of hashing on a worker"
        );

        release.send(()).expect("release the pool");
        assert!(
            matches!(signin.await, Err(ApiError::BadRequest(_))),
            "a wrong password keeps the answer it gave before the wait"
        );
        busy.await.expect("blocking task");

        let _ = std::fs::remove_file(path);
    });
}

#[tokio::test]
async fn a_username_can_be_set() {
    let (state, path) = test_state().await;
    let session = signed_up(&state, "ada@example.com").await;
    assert_eq!(session.user.username, None);

    let updated = update_me(
        State(state.clone()),
        bearer(&session.token),
        Json(UpdateMeRequest {
            username: Some("  Ada_Dev ".into()),
        }),
    )
    .await
    .expect("update")
    .0;
    assert_eq!(updated.username.as_deref(), Some("ada_dev"));

    let me = me(State(state.clone()), bearer(&session.token))
        .await
        .expect("me")
        .0;
    assert_eq!(me.username.as_deref(), Some("ada_dev"));

    std::fs::remove_file(path).expect("cleanup");
}

#[tokio::test]
async fn a_username_already_taken_is_refused() {
    let (state, path) = test_state().await;
    let first = signed_up(&state, "ada@example.com").await;
    let second = signed_up(&state, "grace@example.com").await;

    let _ = update_me(
        State(state.clone()),
        bearer(&first.token),
        Json(UpdateMeRequest {
            username: Some("ada".into()),
        }),
    )
    .await
    .expect("first takes the username");

    let refused = update_me(
        State(state.clone()),
        bearer(&second.token),
        Json(UpdateMeRequest {
            username: Some("ada".into()),
        }),
    )
    .await;
    assert!(
        matches!(refused, Err(ApiError::BadRequest(message)) if message.contains("taken")),
        "a duplicate username must be refused with a 400 that says it is taken"
    );

    let me = me(State(state.clone()), bearer(&second.token))
        .await
        .expect("me")
        .0;
    assert_eq!(
        me.username, None,
        "the refused change leaves the account as it was"
    );

    std::fs::remove_file(path).expect("cleanup");
}

#[tokio::test]
async fn a_username_can_be_cleared() {
    let (state, path) = test_state().await;
    let session = signed_up(&state, "ada@example.com").await;

    let _ = update_me(
        State(state.clone()),
        bearer(&session.token),
        Json(UpdateMeRequest {
            username: Some("ada".into()),
        }),
    )
    .await
    .expect("set");

    let cleared = update_me(
        State(state.clone()),
        bearer(&session.token),
        Json(UpdateMeRequest {
            username: Some("   ".into()),
        }),
    )
    .await
    .expect("clear")
    .0;
    assert_eq!(cleared.username, None);

    let by_old_username = signin(
        State(state.clone()),
        Json(SigninRequest {
            email: "ada".into(),
            password: PASSWORD.into(),
        }),
    )
    .await;
    assert!(
        matches!(by_old_username, Err(ApiError::BadRequest(_))),
        "a cleared username no longer signs in"
    );

    let by_email = signin(
        State(state.clone()),
        Json(SigninRequest {
            email: "ada@example.com".into(),
            password: PASSWORD.into(),
        }),
    )
    .await
    .expect("email still signs in")
    .0;
    assert_eq!(by_email.user.id, session.user.id);

    std::fs::remove_file(path).expect("cleanup");
}

#[tokio::test]
async fn signs_in_with_the_username_and_the_email() {
    let (state, path) = test_state().await;
    let session = signed_up(&state, "ada@example.com").await;
    let _ = update_me(
        State(state.clone()),
        bearer(&session.token),
        Json(UpdateMeRequest {
            username: Some("ada_dev".into()),
        }),
    )
    .await
    .expect("set");

    let by_username = signin(
        State(state.clone()),
        Json(SigninRequest {
            email: "ada_dev".into(),
            password: PASSWORD.into(),
        }),
    )
    .await
    .expect("username sign-in")
    .0;
    assert_eq!(by_username.user.id, session.user.id);
    assert_eq!(by_username.user.username.as_deref(), Some("ada_dev"));

    let by_upper = signin(
        State(state.clone()),
        Json(SigninRequest {
            email: "ADA_DEV".into(),
            password: PASSWORD.into(),
        }),
    )
    .await
    .expect("case-insensitive username sign-in")
    .0;
    assert_eq!(by_upper.user.id, session.user.id);

    let by_email = signin(
        State(state.clone()),
        Json(SigninRequest {
            email: "ada@example.com".into(),
            password: PASSWORD.into(),
        }),
    )
    .await
    .expect("email sign-in")
    .0;
    assert_eq!(by_email.user.id, session.user.id);

    std::fs::remove_file(path).expect("cleanup");
}

/// Setting a username needs a session: an anonymous request is refused.
#[tokio::test]
async fn setting_a_username_needs_a_session() {
    let (state, path) = test_state().await;
    let refused = update_me(
        State(state.clone()),
        HeaderMap::new(),
        Json(UpdateMeRequest {
            username: Some("ada".into()),
        }),
    )
    .await;
    assert!(matches!(refused, Err(ApiError::Unauthorized)));
    std::fs::remove_file(path).expect("cleanup");
}
