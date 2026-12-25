// SPDX-License-Identifier: AGPL-3.0-only

//! The begun owner sign-in (`setup begin` and `setup complete`) against a
//! loopback stub token endpoint; nothing here reaches Tesla. The used-code
//! record is process-wide, so each test uses its own code.

use std::{collections::BTreeMap, os::unix::fs::MetadataExt, sync::{Arc, Mutex}};

use super::*;
use super::super::exchange::tests::{ACCESS, REFRESH, Reply, Stub, fixture, valid_answer};
use super::super::owner_client::{OWNER_AUTHORIZATION_ENDPOINT, OWNER_CLIENT_ID, OWNER_REDIRECT_URI, OWNER_SCOPE};
use super::super::{CredentialCommandError, pkce_challenge};
use crate::{
    auth::{credential_envelope::{CredentialOrigin, CredentialSlot, RefreshOwner}},
    fleet_api::egress::test_support::TestWindow,
};

fn now_ms() -> i64 { i64::try_from(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()).unwrap() }

fn query(binding: &OwnerSignInBinding) -> BTreeMap<String, String> {
    url::Url::parse(&binding.authorization_url()).expect("address").query_pairs().into_owned().collect()
}

/// Begins and publishes a sign-in, answering the state of its address.
fn begin(entry: &CredentialVaultEntry, slot: &OwnerSignInSlot, stub: &Stub) -> String {
    let binding = begin_at(entry, &stub.url).expect("begin");
    let state = query(&binding)["state"].clone();
    slot.publish(entry, binding).expect("publish");
    state
}

fn returned(code: &str, state: &str) -> String { format!("{OWNER_REDIRECT_URI}?code={code}&state={state}&issuer=synthetic") }

async fn complete(entry: &CredentialVaultEntry, slot: &OwnerSignInSlot, line: &str, stub: &Stub) -> Result<OwnerSignIn, CredentialCommandError> {
    complete_at(entry, slot, parse_owner_return(line.as_bytes())?, &stub.url, now_ms()).await
}

fn sent(stub: &Stub) -> serde_json::Value {
    let requests = stub.requests.lock().expect("requests");
    let request = std::str::from_utf8(&requests[0]).expect("request text");
    serde_json::from_str(request.split_once("\r\n\r\n").expect("body").1).expect("JSON body")
}

fn bindings(root: &std::path::Path) -> i64 {
    rusqlite::Connection::open(root.join("hub.sqlite")).expect("synthetic SQL")
        .query_row("SELECT count(*) FROM credential_sign_ins", [], |row| row.get(0)).expect("binding count")
}

#[tokio::test]
async fn owner_session_address_has_an_s256_challenge_the_public_redirect_a_state_and_no_verifier() {
    let (_root, _store, entry) = fixture();
    let window = TestWindow::open(600);
    let _route = window.route("http://127.0.0.1:9/oauth2/v3/token");
    let before = now_ms() / 1000;
    let binding = begin_at(&entry, "http://127.0.0.1:9/oauth2/v3/token").expect("begin");
    let address = binding.authorization_url();
    assert!(address.starts_with(&format!("{OWNER_AUTHORIZATION_ENDPOINT}?")));
    let query = query(&binding);
    let keys: Vec<&str> = query.keys().map(String::as_str).collect();
    assert_eq!(keys, ["client_id", "code_challenge", "code_challenge_method", "redirect_uri", "response_type", "scope", "state"]);
    assert_eq!((query["client_id"].as_str(), query["redirect_uri"].as_str(), query["scope"].as_str(), query["response_type"].as_str(), query["code_challenge_method"].as_str()),
        (OWNER_CLIENT_ID, OWNER_REDIRECT_URI, OWNER_SCOPE, "code", "S256"));
    assert_eq!((query["state"].len(), query["code_challenge"].len()), (43, 43));
    assert!((before + 590..=before + 610).contains(&binding.expires_at_s()), "a short life");
    assert!(!format!("{binding:?}").contains(&query["state"]));
}

#[tokio::test]
async fn owner_session_completion_stores_the_hub_login_with_the_challenged_verifier() {
    for form in ["address", "json"] {
        let (root, _store, entry) = fixture();
        let stub = Stub::spawn(Reply::Json(200, valid_answer())).await;
        let window = TestWindow::open(600);
        let _route = window.route(&stub.url);
        let slot = OwnerSignInSlot::default();
        let binding = begin_at(&entry, &stub.url).expect("begin");
        let query = query(&binding);
        slot.publish(&entry, binding).expect("publish");
        let code = format!("code-session-stores-{form}");
        let line = match form {
            "address" => format!("  {}\r\n", returned(&code, &query["state"])),
            _ => format!("{}\n", serde_json::json!({"code": code, "state": query["state"]})),
        };
        assert_eq!(complete(&entry, &slot, &line, &stub).await.expect(form), OwnerSignIn::Complete);
        assert_eq!(stub.accepted(), 1);
        let body = sent(&stub);
        assert_eq!((body["code"].as_str(), body["redirect_uri"].as_str()), (Some(code.as_str()), Some(OWNER_REDIRECT_URI)));
        assert_eq!(&*pkce_challenge(body["code_verifier"].as_str().expect("verifier")), query["code_challenge"].as_str());
        let pair = entry.vault().load(CredentialSlot::OwnerApi).expect("read").expect("own pair");
        assert_eq!((pair.origin, pair.refresh_owner, pair.access.as_str(), pair.refresh.as_str()),
            (Some(CredentialOrigin::HubLogin), RefreshOwner::Hub, ACCESS, REFRESH));
        assert_eq!(bindings(root.path()), 0, "no binding left behind");
    }
}

#[tokio::test]
async fn owner_session_wrong_missing_or_unbegun_state_sends_nothing_and_keeps_the_sign_in() {
    let (_root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, valid_answer())).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    let slot = OwnerSignInSlot::default();
    let error = complete(&entry, &slot, &returned("code-session-unbegun", "any"), &stub).await.unwrap_err();
    assert_eq!(error.code(), SIGN_IN_NOT_BEGUN);
    let state = begin(&entry, &slot, &stub);
    for (line, expected) in [
        (returned("code-session-wrong", "another-state"), "sign_in_state_mismatch"),
        (format!("{OWNER_REDIRECT_URI}?code=code-session-wrong"), SIGN_IN_STATE_MISSING),
        (format!("{OWNER_REDIRECT_URI}?code=code-session-wrong&state="), SIGN_IN_STATE_MISSING),
        (OWNER_REDIRECT_URI.to_owned(), SIGN_IN_STATE_MISSING),
        (r#"{"code":"code-session-wrong"}"#.to_owned(), SIGN_IN_STATE_MISSING),
        (format!("https://auth.tesla.com/void/callback?code=c&state={state}"), "sign_in_material_invalid"),
        (format!("{OWNER_REDIRECT_URI}?code=a&code=b&state={state}"), "sign_in_material_invalid"),
        (format!("{OWNER_REDIRECT_URI}?state={state}"), "sign_in_material_invalid"),
        (format!("{OWNER_REDIRECT_URI}?code=a%20b&state={state}"), "sign_in_material_invalid"),
        (format!("{OWNER_REDIRECT_URI}?error=access_denied&state={state}"), "sign_in_refused"),
        (format!(r#"{{"code":"c","state":"{state}","refresh_token":"x"}}"#), "source_credential_disabled"),
        ("code-session-bare".to_owned(), "sign_in_material_invalid"),
    ] {
        let error = complete(&entry, &slot, &line, &stub).await.unwrap_err();
        assert_eq!(error.code(), expected, "{line}");
        let shown = format!("{error} {error:?}");
        assert!(!shown.contains("code-session-wrong") && !shown.contains(&state), "{shown}");
    }
    assert_eq!(stub.accepted(), 0, "nothing sent");
    complete(&entry, &slot, &returned("code-session-after-wrong", &state), &stub).await.expect("the sign-in is kept");
}

#[tokio::test]
async fn owner_session_expired_sends_nothing() {
    let (_root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, valid_answer())).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    let slot = OwnerSignInSlot::default();
    let state = begin(&entry, &slot, &stub);
    for _ in 0..2 {
        let line = returned("code-session-expired", &state);
        let parsed = parse_owner_return(line.as_bytes()).expect("parsed");
        let error = complete_at(&entry, &slot, parsed, &stub.url, now_ms() + 600_001).await.unwrap_err();
        assert_eq!(error.code(), "sign_in_expired");
    }
    assert_eq!(stub.accepted(), 0, "nothing sent");
}

#[tokio::test]
async fn owner_session_is_used_once_whatever_the_exchange_answered() {
    for (status, answer, outcome) in [(200, valid_answer(), None), (400, r#"{"error":"invalid_grant"}"#.to_owned(), Some("sign_in_refused")),
        (200, "not json".to_owned(), Some("sign_in_answer_invalid"))] {
        let (_root, _store, entry) = fixture();
        let stub = Stub::spawn(Reply::Json(status, answer)).await;
        let window = TestWindow::open(600);
        let _route = window.route(&stub.url);
        let slot = OwnerSignInSlot::default();
        let state = begin(&entry, &slot, &stub);
        let code = format!("code-session-once-{status}-{}", outcome.unwrap_or("stored"));
        let line = returned(&code, &state);
        assert_eq!(complete(&entry, &slot, &line, &stub).await.map_err(|error| error.code()).err(), outcome);
        // The same address again, and the same state with another code.
        for again in [line, returned("code-session-once-other", &state)] {
            assert_eq!(complete(&entry, &slot, &again, &stub).await.unwrap_err().code(), SIGN_IN_STATE_USED);
        }
        assert_eq!(stub.accepted(), 1, "sent once");
    }
}

#[tokio::test]
async fn owner_session_second_begin_replaces_the_first() {
    let (root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, valid_answer())).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    let slot = OwnerSignInSlot::default();
    let first = begin(&entry, &slot, &stub);
    let second = begin(&entry, &slot, &stub);
    assert_ne!(first, second);
    assert_eq!(bindings(root.path()), 1, "the first binding is abandoned");
    let error = complete(&entry, &slot, &returned("code-session-replaced", &first), &stub).await.unwrap_err();
    assert_eq!(error.code(), "sign_in_state_mismatch");
    assert_eq!(stub.accepted(), 0);
    complete(&entry, &slot, &returned("code-session-replacing", &second), &stub).await.expect("the newer one");
}

#[tokio::test]
async fn owner_session_needs_an_open_window_to_begin() {
    let (root, _store, entry) = fixture();
    let endpoint = "http://127.0.0.1:10/oauth2/v3/token";
    let window = TestWindow::closed();
    let _route = window.route(endpoint);
    assert_eq!(begin_at(&entry, endpoint).unwrap_err().code(), "window_closed");
    assert_eq!(bindings(root.path()), 0);
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);
impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> { self.0.lock().expect("log").extend_from_slice(bytes); Ok(bytes.len()) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

/// The code and the verifier are in no log line, error or debug form, and the
/// verifier is in no file: the pending sign-in lives in the service's memory,
/// and the files that record its binding are private to the service account.
#[test]
fn owner_session_secrets_reach_no_log_error_or_file() {
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt().with_max_level(tracing::Level::TRACE).with_ansi(false)
        .with_writer(move || writer.clone()).finish();
    let code = "code-session-private-0001";
    tracing::subscriber::with_default(subscriber, || {
        tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime").block_on(async {
            let (root, _store, entry) = fixture();
            let stub = Stub::spawn(Reply::Json(400, r#"{"error":"invalid_grant"}"#.to_owned())).await;
            let window = TestWindow::open(600);
            let _route = window.route(&stub.url);
            let slot = OwnerSignInSlot::default();
            let state = begin(&entry, &slot, &stub);
            let pending = private_files(root.path());
            let line = returned(code, &state);
            let parsed = parse_owner_return(line.as_bytes()).expect("parsed");
            let mut shown = format!("{parsed:?} {slot:?}");
            let error = complete_at(&entry, &slot, parsed, &stub.url, now_ms()).await.unwrap_err();
            shown.push_str(&format!("{error} {error:?} {slot:?}"));
            let verifier = sent(&stub)["code_verifier"].as_str().expect("verifier").to_owned();
            for secret in [code, verifier.as_str()] {
                assert!(!shown.contains(secret), "a secret in an error or debug form");
            }
            for (path, bytes) in pending.iter().chain(private_files(root.path()).iter()) {
                for secret in [code, verifier.as_str()] {
                    assert!(!bytes.windows(secret.len()).any(|window| window == secret.as_bytes()), "a secret in {path:?}");
                }
            }
            let shown_log = String::from_utf8_lossy(&log.0.lock().expect("log")).into_owned();
            for secret in [code, verifier.as_str()] {
                assert!(!shown_log.contains(secret), "a secret in the log");
            }
        });
    });
}

/// Every file of the data folder with its bytes, after checking that each is
/// readable and writable by its owner alone and owned as the folder is.
fn private_files(root: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let owner = std::fs::metadata(root).expect("root").uid();
    assert_eq!(std::fs::metadata(root).expect("root").mode() & 0o077, 0, "a private data folder");
    let mut folders = vec![root.to_owned()];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("folder") {
            let path = entry.expect("entry").path();
            let metadata = std::fs::symlink_metadata(&path).expect("metadata");
            if metadata.is_dir() { folders.push(path); continue; }
            assert_eq!(metadata.uid(), owner, "{path:?}");
            if path.to_string_lossy().contains("hub.sqlite") {
                assert_eq!(metadata.mode() & 0o077, 0, "{path:?} is private");
            }
            files.push((path.clone(), std::fs::read(&path).expect("file")));
        }
    }
    assert!(files.iter().any(|(path, _)| path.ends_with("hub.sqlite")));
    files
}

/// A wrong state or an unusable address keeps the pending sign-in, so its
/// text asks for the address again, not for another sign-in.
#[tokio::test]
async fn owner_session_address_refusals_say_to_paste_the_address_again() {
    let (_root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, valid_answer())).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    let slot = OwnerSignInSlot::default();
    let state = begin(&entry, &slot, &stub);
    let refusals = [
        parse_owner_return(b"https://example.invalid/?code=code-session-paste&state=s").unwrap_err(),
        slot.check(&parse_owner_return(returned("code-session-paste", "another").as_bytes()).expect("parses")).unwrap_err(),
        slot.check(&parse_owner_return(format!("{OWNER_REDIRECT_URI}?state={state}").as_bytes()).expect("parses")).unwrap_err(),
    ];
    for (refusal, code) in refusals.into_iter().zip([SIGN_IN_MATERIAL_INVALID, "sign_in_state_mismatch", SIGN_IN_MATERIAL_INVALID]) {
        assert_eq!(refusal.code(), code);
        let text = refusal.to_string();
        assert!(text.contains("paste") && text.contains("setup complete") && !text.contains("Start the sign-in again"), "{text}");
    }
    assert_eq!(stub.requests.lock().expect("requests").len(), 0);
}

#[path = "owner_session_unsent_tests.rs"]
mod unsent;
