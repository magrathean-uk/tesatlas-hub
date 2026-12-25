// SPDX-License-Identifier: AGPL-3.0-only

//! A `setup complete` that never reached the token endpoint keeps the pending
//! sign-in and its code; one that may have reached it does not.

use super::*;

/// A loopback token endpoint where nothing listens.
fn closed_endpoint() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("loopback port");
    format!("http://{}/oauth2/v3/token", listener.local_addr().expect("address"))
}

async fn complete_to(entry: &CredentialVaultEntry, slot: &OwnerSignInSlot, line: &str, url: &str) -> Result<OwnerSignIn, CredentialCommandError> {
    complete_at(entry, slot, parse_owner_return(line.as_bytes())?, url, now_ms()).await
}

#[tokio::test]
async fn owner_session_unsent_exchange_keeps_the_sign_in_and_the_code() {
    let (root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, valid_answer())).await;
    let closed = closed_endpoint();
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    let _closed_route = window.route(&closed);
    let slot = OwnerSignInSlot::default();
    let state = begin(&entry, &slot, &stub);
    let line = returned("code-session-unsent", &state);
    // Twice at one endpoint: the second would be `sign_in_code_reused` if the
    // code had stayed used, and `sign_in_state_used` if the sign-in had.
    for _ in 0..2 {
        let error = complete_to(&entry, &slot, &line, &closed).await.unwrap_err();
        assert_eq!(error.code(), "sign_in_unavailable");
        let text = error.to_string();
        assert!(text.contains("HTTP/2 and TLS 1.3"), "the owner learns what the connection needs: {text}");
    }
    assert_eq!(bindings(root.path()), 0, "no binding left behind");
    complete(&entry, &slot, &line, &stub).await.expect("the same address finishes the sign-in");
    assert_eq!(stub.accepted(), 1);
    assert_eq!(complete(&entry, &slot, &line, &stub).await.unwrap_err().code(), SIGN_IN_STATE_USED);
}

#[tokio::test]
async fn owner_session_sent_and_unanswered_stays_used() {
    let (_root, _store, entry) = fixture();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("loopback stub");
    let url = format!("http://{}/oauth2/v3/token", listener.local_addr().expect("address"));
    let server = tokio::spawn(async move { while let Ok((socket, _)) = listener.accept().await { drop(socket); } });
    let window = TestWindow::open(600);
    let _route = window.route(&url);
    let slot = OwnerSignInSlot::default();
    let binding = begin_at(&entry, &url).expect("begin");
    let line = returned("code-session-unanswered", &query(&binding)["state"]);
    slot.publish(&entry, binding).expect("publish");
    assert_eq!(complete_to(&entry, &slot, &line, &url).await.unwrap_err().code(), "sign_in_answer_invalid");
    assert_eq!(complete_to(&entry, &slot, &line, &url).await.unwrap_err().code(), SIGN_IN_STATE_USED);
    server.abort();
}

#[tokio::test]
async fn owner_session_unsent_sign_in_does_not_replace_a_newer_one() {
    let (_root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, valid_answer())).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    let slot = OwnerSignInSlot::default();
    let first = begin(&entry, &slot, &stub);
    let line = returned("code-session-older", &first);
    let older = slot.take(&parse_owner_return(line.as_bytes()).expect("parsed"), now_ms()).expect("taken");
    let second = begin(&entry, &slot, &stub);
    slot.restore(older);
    assert_eq!(complete(&entry, &slot, &line, &stub).await.unwrap_err().code(), SIGN_IN_STATE_USED);
    complete(&entry, &slot, &returned("code-session-newer", &second), &stub).await.expect("the newer one");
}

/// `setup complete` without a window keeps the sign-in, and says to run it
/// again, not to start again.
#[tokio::test]
async fn owner_session_closed_window_says_to_run_setup_complete_again() {
    let (_root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, valid_answer())).await;
    let window = TestWindow::open(600);
    let route = window.route(&stub.url);
    let slot = OwnerSignInSlot::default();
    let state = begin(&entry, &slot, &stub);
    let line = returned("code-session-closed", &state);
    window.close();
    let error = complete(&entry, &slot, &line, &stub).await.unwrap_err();
    assert_eq!(error.code(), "window_closed");
    let text = error.to_string();
    assert!(text.contains("run setup complete again") && !text.contains("start the sign-in again"), "{text}");
    assert!(!text.contains("code-session-closed") && !text.contains(&state), "{text}");
    assert_eq!(stub.accepted(), 0, "nothing sent");
    drop(route);
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    complete(&entry, &slot, &line, &stub).await.expect("the second try");
    assert_eq!(stub.accepted(), 1);
}
