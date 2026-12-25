// SPDX-License-Identifier: AGPL-3.0-only

//! An accepted answer and a short local storage fault, against a loopback
//! stub token endpoint; nothing here reaches Tesla.

use super::*;
use crate::auth::credential_keys::{KeyFaults, clear_key_faults, with_key_faults};

/// Holds SQLite's write lock from the first `from` boundary of the vault until
/// the next `until` boundary after it, so exactly one attempt is refused.
/// Counts the binding attempts.
fn lock_once(root: &std::path::Path, from: &'static str, until: &'static str) -> (Arc<AtomicUsize>, impl Drop + use<>) {
    let path = root.join("hub.sqlite");
    let attempts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&attempts);
    let (mut held, mut taken) = (None::<rusqlite::Connection>, false);
    let faults = CredentialVaultEntry::test_faults(false, None, None, Box::new(move |point| {
        if point == "sign_in_binding" { counted.fetch_add(1, Ordering::SeqCst); }
        if held.is_some() && point == until { held = None; }
        else if !taken && point == from {
            taken = true;
            let other = rusqlite::Connection::open(&path).expect("second connection");
            other.execute_batch("BEGIN IMMEDIATE").expect("write lock");
            held = Some(other);
        }
    }));
    (attempts, faults)
}

#[tokio::test]
async fn owner_exchange_keeps_the_answer_through_one_refused_local_write() {
    let (root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Pkce).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    entry.vault().test_do_not_wait_for_readers();
    let (attempts, _faults) = lock_once(root.path(), "sign_in_binding", "sign_in_binding");
    exchange(&entry, "code-keep-owner-0001", VERIFIER, OWNER_REDIRECT_URI, &stub).await.expect("stored on the second attempt");
    assert_eq!((stub.accepted(), attempts.load(Ordering::SeqCst)), (1, 2), "one request, two attempts");
    let pair = entry.vault().load(CredentialSlot::OwnerApi).expect("read").expect("own pair");
    assert_eq!((pair.access.as_str(), pair.refresh.as_str()), (ACCESS, REFRESH));
    assert_eq!(binding_count(root.path()), 0);
}

/// The Fleet sign-in's held session is used up by the refused attempt, so the
/// next attempt records a binding of its own.
#[tokio::test]
async fn fleet_exchange_keeps_the_answer_through_one_refused_local_write() {
    let (root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, fleet_valid_answer())).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    let binding = fleet_begin(&entry, &stub).expect("begin");
    entry.vault().test_do_not_wait_for_readers();
    let (attempts, _faults) = lock_once(root.path(), "sign_in_pair_commit", "sign_in_binding");
    fleet_redeem(&entry, binding, &fleet_redeem_input("code-keep-fleet-0001"), &stub).await.expect("stored on the second attempt");
    assert_eq!((stub.accepted(), attempts.load(Ordering::SeqCst)), (1, 1), "one request, one fresh binding");
    let pair = entry.vault().load(CredentialSlot::FleetApi).expect("read").expect("Fleet pair");
    assert_eq!(pair.refresh.as_str(), REFRESH);
}

/// A fault that stays is reported after three attempts; a pair that may have
/// been committed is never written again.
#[tokio::test]
async fn owner_exchange_stops_retrying_a_lasting_or_unconfirmed_write() {
    let stub = Stub::spawn(Reply::Pkce).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    for (cut, code, expected) in [("sign_in_binding_committed", "durability_unavailable", 3), ("sign_in_pair_committed", "sign_in_stored_unconfirmed", 1)] {
        let (_root, _store, entry) = fixture();
        let attempts = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&attempts);
        let _faults = CredentialVaultEntry::test_faults(false, None, Some(cut), Box::new(move |point| {
            if point == "sign_in_binding" { counted.fetch_add(1, Ordering::SeqCst); }
        }));
        let error = exchange(&entry, &format!("code-keep-lasting-{cut}"), VERIFIER, OWNER_REDIRECT_URI, &stub).await.unwrap_err();
        assert_eq!((error.code(), attempts.load(Ordering::SeqCst)), (code, expected), "{cut}");
    }
    assert_eq!(stub.accepted(), 2, "one request each");
}

/// One exchange on a fresh fixture, which creates the key file only once Tesla
/// has answered, with `faults` on that file until a second attempt begins.
fn exchange_with_key_faults(faults: KeyFaults, code: &str) -> (Result<OwnerSignIn, CredentialCommandError>, usize, usize, Option<String>) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime");
    let (_root, _store, entry) = fixture();
    let attempts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&attempts);
    let _faults = CredentialVaultEntry::test_faults(false, None, None, Box::new(move |point| {
        if point == "sign_in_binding" && counted.fetch_add(1, Ordering::SeqCst) == 1 { clear_key_faults(); }
    }));
    let (outcome, sent) = with_key_faults(faults, || runtime.block_on(async {
        let stub = Stub::spawn(Reply::Pkce).await;
        let window = TestWindow::open(600);
        let _route = window.route(&stub.url);
        let outcome = exchange(&entry, code, VERIFIER, OWNER_REDIRECT_URI, &stub).await;
        (outcome, stub.accepted())
    }));
    let stored = entry.vault().load(CredentialSlot::OwnerApi).ok().flatten().map(|pair| pair.refresh.as_str().to_owned());
    (outcome, sent, attempts.load(Ordering::SeqCst), stored)
}

#[test]
fn owner_exchange_keeps_the_answer_through_one_refused_key_write() {
    let faults = KeyFaults { write_errno: Some(rustix::io::Errno::NOSPC.raw_os_error()), ..Default::default() };
    let (outcome, sent, attempts, stored) = exchange_with_key_faults(faults, "code-keep-key-write-0001");
    outcome.expect("stored on the second attempt");
    assert_eq!((sent, attempts, stored.as_deref()), (1, 2, Some(REFRESH)));
}

/// A failed sync of the key file leaves the vault read-only, where no later
/// attempt can succeed.
#[test]
fn owner_exchange_does_not_retry_a_failed_key_sync() {
    let faults = KeyFaults { file_barrier_fail: true, ..Default::default() };
    let (outcome, sent, attempts, stored) = exchange_with_key_faults(faults, "code-keep-key-sync-0001");
    assert_eq!(outcome.unwrap_err().code(), "durability_unavailable");
    assert_eq!((sent, attempts, stored), (1, 1, None));
}

/// Tesla was asked, so a window that ends during the pause leaves the storage
/// fault as the reason.
#[tokio::test]
async fn owner_exchange_window_ending_in_the_pause_reports_the_storage_fault() {
    let (root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Pkce).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    entry.vault().test_do_not_wait_for_readers();
    let (attempts, _faults) = lock_once(root.path(), "sign_in_binding", "sign_in_binding");
    let (outcome, ()) = tokio::join!(
        exchange(&entry, "code-keep-pause-0001", VERIFIER, OWNER_REDIRECT_URI, &stub),
        async {
            while attempts.load(Ordering::SeqCst) == 0 { tokio::time::sleep(std::time::Duration::from_millis(10)).await; }
            // Past the signed end and the grace a token exchange may use.
            window.advance(3_600);
        }
    );
    assert_eq!(outcome.unwrap_err().code(), "credential_store_unavailable");
    assert_eq!((stub.accepted(), attempts.load(Ordering::SeqCst)), (1, 1));
}

/// The same when the window ends inside the second attempt, before its key.
#[tokio::test]
async fn owner_exchange_window_ending_in_a_later_attempt_reports_the_storage_fault() {
    let (root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Pkce).await;
    let window = std::rc::Rc::new(TestWindow::open(600));
    let _route = window.route(&stub.url);
    entry.vault().test_do_not_wait_for_readers();
    let (path, ending) = (root.path().join("hub.sqlite"), std::rc::Rc::clone(&window));
    let attempts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&attempts);
    let mut held = Vec::new();
    let _faults = CredentialVaultEntry::test_faults(false, None, None, Box::new(move |point| match point {
        "sign_in_binding" if counted.fetch_add(1, Ordering::SeqCst) == 0 => {
            let other = rusqlite::Connection::open(&path).expect("second connection");
            other.execute_batch("BEGIN IMMEDIATE").expect("write lock");
            held.push(other);
        }
        "sign_in_binding" => held.clear(),
        // Past the signed end and the grace a token exchange may use.
        "sign_in_key_publication" => ending.advance(3_600),
        _ => {}
    }));
    let error = exchange(&entry, "code-keep-later-0001", VERIFIER, OWNER_REDIRECT_URI, &stub).await.unwrap_err();
    assert_eq!((error.code(), stub.accepted(), attempts.load(Ordering::SeqCst)), ("credential_store_unavailable", 1, 2));
    assert!(entry.vault().credential_pair_presence(CredentialSlot::OwnerApi).expect("presence").is_none());
}

/// An expired Fleet sign-in is refused; it is never stored under a new binding.
#[tokio::test]
async fn fleet_exchange_does_not_retry_an_expired_sign_in() {
    let (root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Json(200, fleet_valid_answer())).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    let binding = fleet_begin(&entry, &stub).expect("begin");
    rusqlite::Connection::open(root.path().join("hub.sqlite")).expect("synthetic SQL")
        .execute("UPDATE credential_sign_ins SET started_at_ms = 0, expires_at_ms = 1", []).expect("expire");
    let attempts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&attempts);
    let _faults = CredentialVaultEntry::test_faults(false, None, None, Box::new(move |point| {
        if point == "sign_in_binding" { counted.fetch_add(1, Ordering::SeqCst); }
    }));
    let error = fleet_redeem(&entry, binding, &fleet_redeem_input("code-keep-expired-0001"), &stub).await.unwrap_err();
    assert_eq!((error.code(), stub.accepted(), attempts.load(Ordering::SeqCst)), ("sign_in_expired", 1, 0));
    assert!(entry.vault().credential_pair_presence(CredentialSlot::FleetApi).expect("presence").is_none());
}

/// A write the database refuses for what it holds is no passing fault.
#[tokio::test]
async fn owner_exchange_does_not_retry_a_refusal_that_is_no_storage_fault() {
    let (root, _store, entry) = fixture();
    let stub = Stub::spawn(Reply::Pkce).await;
    let window = TestWindow::open(600);
    let _route = window.route(&stub.url);
    rusqlite::Connection::open(root.path().join("hub.sqlite")).expect("synthetic SQL")
        .execute_batch("CREATE TRIGGER refuse_binding BEFORE INSERT ON credential_sign_ins BEGIN SELECT RAISE(ABORT, 'synthetic'); END")
        .expect("trigger");
    let attempts = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&attempts);
    let _faults = CredentialVaultEntry::test_faults(false, None, None, Box::new(move |point| {
        if point == "sign_in_binding" { counted.fetch_add(1, Ordering::SeqCst); }
    }));
    let error = exchange(&entry, "code-keep-constraint-0001", VERIFIER, OWNER_REDIRECT_URI, &stub).await.unwrap_err();
    assert_eq!((error.code(), stub.accepted(), attempts.load(Ordering::SeqCst)), ("credential_store_unavailable", 1, 1));
}
