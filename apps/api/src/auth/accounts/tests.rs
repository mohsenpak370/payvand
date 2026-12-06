use super::*;
use crate::auth::test_support::test_state;
use std::time::Duration;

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
        let _ = signup(
            State(state.clone()),
            Json(SignupRequest {
                email: email.into(),
                password: "correct horse battery staple".into(),
            }),
        )
        .await
        .expect("signup");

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
