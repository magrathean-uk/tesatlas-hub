// SPDX-License-Identifier: AGPL-3.0-only

// An owner takes the login over from the other recorder and changes their
// mind before always-on recording started: sign-out, then history-only.
// Synthetic logins; nothing is sent.

use std::path::Path;

use zeroize::Zeroizing;

use super::{SignOutResult, sign_out};
use crate::{
    CredentialVaultEntry,
    auth::{credential_envelope::CredentialSlot, credential_keys::KEYRING_NAME, credential_vault::fixtures::open_fixture_vault},
    config::HubConfig,
    credentials::OwnerTokens,
    db::HubStore,
    platform::start_preflight::preflight_history_only,
};

struct Hub {
    root: tempfile::TempDir,
    store: HubStore,
    entry: CredentialVaultEntry,
    history: HubConfig,
}

impl Hub {
    fn taken_over() -> Self {
        let root = crate::private_tempdir().expect("fixture directory");
        let store = HubStore::initialize(root.path()).expect("store");
        let entry = CredentialVaultEntry::for_test(open_fixture_vault(store.clone(), root.path()));
        let tokens = OwnerTokens::from_file_bytes(
            Zeroizing::new(b"access-0001".to_vec()),
            Zeroizing::new(b"refresh-0001".to_vec()),
        )
        .expect("synthetic source login");
        let stored = entry.store_source_takeover(&tokens).map_err(|error| error.code()).expect("take-over");
        assert!(stored.stored_generation().is_some());
        let history = history_config(root.path());
        Self { root, store, entry, history }
    }

    fn refusal(&self) -> String {
        preflight_history_only(&self.history).expect_err("refused").to_string()
    }

    fn admitted(&self) {
        assert_eq!(preflight_history_only(&self.history).expect("history-only start is admitted"), 0);
    }

    fn sign_out(&self) -> serde_json::Value {
        let result: SignOutResult = sign_out(&self.entry);
        assert!(result.succeeded(), "{result:?}");
        serde_json::to_value(result).expect("result")
    }

    fn begin_refresh(&self) {
        let generation = self.entry.vault().stored_generation(CredentialSlot::OwnerApi).expect("generation").expect("pair");
        self.entry.vault().begin_refresh(CredentialSlot::OwnerApi, generation).expect("counted attempt");
    }

    fn keyring(&self) -> std::path::PathBuf {
        self.root.path().join("secrets").join(KEYRING_NAME)
    }

    fn sql(&self, sql: &str) {
        self.store.open().expect("store").execute_batch(sql).expect("fixture change");
    }
}

fn history_config(data: &Path) -> HubConfig {
    toml::from_str(&format!(
        "data_dir = {data:?}\nbind = '127.0.0.1:18443'\n[collector.legacy_auth]\nenabled = false\n\
         [import_source]\nmode = 'history-only'\n"
    ))
    .expect("history-only config")
}

/// Every refusal of a stored login names the command and its configuration.
fn names_the_way_out(refusal: &str) {
    assert!(refusal.contains("provider credential"), "{refusal}");
    assert!(refusal.contains("control sign-out"), "{refusal}");
    assert!(refusal.contains("[import_source] mode is not \"history-only\""), "{refusal}");
}

#[test]
fn take_over_then_sign_out_then_history_only_starts() {
    let hub = Hub::taken_over();
    names_the_way_out(&hub.refusal());
    let keys = std::fs::read(hub.keyring()).expect("keyring");
    assert_eq!(hub.sign_out()["sourceLogin"], "not_refreshed");
    hub.admitted();
    assert_eq!(std::fs::read(hub.keyring()).expect("keyring"), keys, "the check leaves the keyring");
}

#[test]
fn a_recorded_refresh_is_refused_until_sign_out_which_warns_about_the_source_copy() {
    let hub = Hub::taken_over();
    hub.begin_refresh();
    names_the_way_out(&hub.refusal());
    // The attempt alone refuses, also without its pair.
    hub.sql("DELETE FROM credential_pairs");
    let refusal = hub.refusal();
    assert!(refusal.contains("no known outcome"), "{refusal}");
    names_the_way_out(&refusal);

    let hub = Hub::taken_over();
    hub.begin_refresh();
    assert_eq!(hub.sign_out()["sourceLogin"], "may_be_spent");
    // The fence of the sent token stays, and protects no stored token.
    let fences: i64 = hub.store.open().expect("store")
        .query_row("SELECT count(*) FROM credential_refresh_fences", [], |row| row.get(0))
        .expect("fences");
    assert_eq!(fences, 1);
    hub.admitted();
}

#[test]
fn a_fleet_login_is_refused() {
    let hub = Hub::taken_over();
    hub.sign_out();
    crate::auth::credential_vault::fixtures::seed_own_fleet_grant(hub.entry.vault(), "access-0002", "refresh-0002")
        .expect("Fleet grant");
    names_the_way_out(&hub.refusal());
}

#[test]
fn a_damaged_keyring_is_refused_until_it_is_moved_away() {
    let hub = Hub::taken_over();
    hub.sign_out();
    std::fs::write(hub.keyring(), b"not a keyring").expect("damage");
    let refusal = hub.refusal();
    assert!(refusal.contains("cannot read its provider credential keyring"), "{refusal}");
    assert!(refusal.contains("move that file"), "{refusal}");
    std::fs::rename(hub.keyring(), hub.root.path().join("kept-aside")).expect("moved away");
    hub.admitted();
}

#[test]
fn an_unfinished_sign_in_is_refused_until_it_expires() {
    let hub = Hub::taken_over();
    hub.sign_out();
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_millis();
    hub.sql(&format!(
        "INSERT INTO credential_sign_ins(sign_in_id, slot, binding, started_at_ms, expires_at_ms)
         VALUES('00000000-0000-4000-8000-000000000001', 'owner_api', zeroblob(32), {now_ms}, {now_ms} + 600000)"
    ));
    let refusal = hub.refusal();
    assert!(refusal.contains("sign-in was started"), "{refusal}");
    hub.sql("UPDATE credential_sign_ins SET started_at_ms = 0, expires_at_ms = 1");
    hub.admitted();
}

/// A restore of an older backup drops its tokens and keeps the fences that still
/// wait to be mapped. Those protect nothing: the start is admitted.
#[test]
fn old_fences_without_a_token_do_not_count_as_a_login() {
    let root = crate::private_tempdir().expect("fixture directory");
    CredentialVaultEntry::seed_migration_for_test(root.path(), 0, false, false).expect("old format login");
    let store = HubStore::initialize(root.path()).expect("store");
    let history = history_config(root.path());
    let keyring = root.path().join("secrets").join(KEYRING_NAME);
    if keyring.exists() {
        std::fs::rename(&keyring, root.path().join("kept-aside")).expect("moved away");
    }
    names_the_way_out(&preflight_history_only(&history).expect_err("a login is stored").to_string());
    store
        .open()
        .expect("store")
        .execute_batch(
            "DELETE FROM legacy_owner_tokens;
             UPDATE credential_format_state SET owner_api_state = 'discarded', owner_api_blocked = NULL
              WHERE owner_api_state = 'pending';",
        )
        .expect("as a restore leaves it");
    let fences: bool = store.open().expect("store")
        .query_row("SELECT fences_pending FROM credential_format_state", [], |row| row.get(0))
        .expect("state");
    assert!(fences, "the fences still wait");
    assert_eq!(preflight_history_only(&history).expect("history-only start is admitted"), 0);

    // A refresh of that format without a known outcome is refused, also here.
    store
        .open()
        .expect("store")
        .execute_batch(
            "INSERT INTO outbound_request_receipts(id, correlation_id, started_at_ms, transport, operation,
                safety_class, precondition, outcome)
             VALUES(900, '00000000-0000-4000-8000-000000000900', 1800000000000, 'legacy_auth', 'token_refresh',
                'non_wake_endpoint', 'not_required', 'started');
             INSERT INTO legacy_refresh_receipt_bindings(receipt_id, attempt_id, input_credential_generation)
             VALUES(900, '00000000-0000-4000-8000-000000000901', '00000000-0000-4000-8000-000000000902');",
        )
        .expect("a backup taken during a refresh");
    let refusal = preflight_history_only(&history).expect_err("an unresolved refresh").to_string();
    assert!(refusal.contains("no known outcome"), "{refusal}");
    names_the_way_out(&refusal);
}

/// Moving the key file away must not skip the check of the catalogue: a login
/// of an older format that is still blocked leaves no pair to find.
#[test]
fn a_blocked_old_format_slot_is_refused_without_its_keyring_until_sign_out() {
    let root = crate::private_tempdir().expect("fixture directory");
    CredentialVaultEntry::seed_migration_for_test(root.path(), 0, false, false).expect("old format login");
    let store = HubStore::initialize(root.path()).expect("store");
    let history = history_config(root.path());
    // The first open finds no old key and blocks the slot.
    drop(open_fixture_vault(store.clone(), root.path()));
    let keyring = root.path().join("secrets").join(KEYRING_NAME);
    if keyring.exists() {
        std::fs::rename(&keyring, root.path().join("kept-aside")).expect("moved away");
    }
    let pairs: i64 = store.open().expect("store")
        .query_row("SELECT count(*) FROM credential_pairs", [], |row| row.get(0))
        .expect("pairs");
    assert_eq!(pairs, 0, "nothing but the format state tells of the login");
    let refusal = preflight_history_only(&history).expect_err("a blocked login is stored").to_string();
    names_the_way_out(&refusal);

    let entry = CredentialVaultEntry::for_test(open_fixture_vault(store.clone(), root.path()));
    let result = sign_out(&entry);
    assert!(result.succeeded(), "{result:?}");
    drop(entry);
    if keyring.exists() {
        std::fs::rename(&keyring, root.path().join("kept-aside-again")).expect("moved away");
    }
    assert_eq!(preflight_history_only(&history).expect("history-only start is admitted"), 0);
}
