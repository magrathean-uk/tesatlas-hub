// SPDX-License-Identifier: AGPL-3.0-only

use serde::Serialize;
use crate::CredentialVaultEntry;
use super::super::credential_envelope::CredentialSlot;
use super::messages::CredentialCommandError;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignOutResult {
    pub owner_api: Option<&'static str>,
    pub fleet_api: Option<&'static str>,
    pub rows_remain: bool,
    pub scrub_pending: bool,
    /// Present only when the Owner login came from the take-over and is no
    /// longer proved stored: `not_refreshed`, or `may_be_spent` when a refresh
    /// of it may have been sent. Read before the clear; nothing keeps it
    /// afterwards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_login: Option<&'static str>,
}

impl SignOutResult {
    pub fn succeeded(&self) -> bool {
        self.owner_api.is_none() && self.fleet_api.is_none() && !self.rows_remain
    }
}

/// Both clears use this process's single vault, each with its own barrier.
/// A failed first clear never suppresses the attempt to clear the second slot.
/// The private half of a Fleet key pair that an earlier Hub stored goes too;
/// the public key stays, because the owner's domain still names it.
pub fn sign_out(entry: &CredentialVaultEntry) -> SignOutResult {
    let vault = entry.vault();
    let source_login = vault.taken_over_login_state();
    let mut committed = false;
    let mut clear = |slot| {
        let before = vault.credential_pair_presence(slot).ok().flatten().is_some();
        let result = vault.clear_credential_pair(slot);
        let after = vault.credential_pair_presence(slot);
        if before && matches!(after, Ok(None)) { committed = true; }
        result.err().map(|error| error.code())
    };
    let owner_api = clear(CredentialSlot::OwnerApi);
    let fleet_api = clear(CredentialSlot::FleetApi);
    let rows_remain = [CredentialSlot::OwnerApi, CredentialSlot::FleetApi].into_iter()
        .any(|slot| !matches!(vault.credential_pair_presence(slot), Ok(None)));
    // A blocked predecessor slot can commit its discard without ever having a
    // current pair. Its successful clear still owes Phase B, even when neither
    // presence snapshot contained a current row.
    let aftercare_pending = (owner_api.is_none() || fleet_api.is_none())
        && vault.finish_clear_aftercare().is_err();
    let scrub_pending = aftercare_pending || (committed && !matches!(vault.post_clear_scrub(), Ok(true)));
    if let Err(error) = crate::fleet_api::partner::keys::drop_stored_private_half(vault.data_dir()) {
        tracing::warn!(operation = "fleet_private_key_removal", code = %error, "credential clean-up");
    }
    // A clear can commit and then fail its barrier, so ask the store, not the
    // clear: a pair that is gone cannot be reported by a later sign-out.
    let source_login = source_login
        .filter(|_| !matches!(vault.credential_pair_presence(CredentialSlot::OwnerApi), Ok(Some(_))));
    SignOutResult { owner_api, fleet_api, rows_remain, scrub_pending, source_login }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RotationResult {
    pub status: &'static str,
    pub rows: u64,
    pub key_age_days: u64,
    /// The rotation is complete, but rows sealed under the replaced key are
    /// still in the write-ahead log, because a long read held it. Reported
    /// only when it is so.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub scrub_pending: bool,
}

pub fn rotate_credential_key(entry: &CredentialVaultEntry) -> Result<RotationResult, CredentialCommandError> {
    let mut rows = 0;
    for slot in [CredentialSlot::OwnerApi, CredentialSlot::FleetApi] {
        rows += u64::from(entry.vault().credential_pair_presence(slot)?.is_some());
    }
    let scrubbed = entry.vault().rotate()?;
    Ok(RotationResult { status: "rotated", rows, key_age_days: 0, scrub_pending: !scrubbed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::credential_vault::{CredentialEntry, fixtures::open_fixture_vault}, db::{HubStore, ReplacePolicy}};
    use zeroize::Zeroizing;

    // Both slots hold the Hub's own pairs: a supplied entry is refused (M02-T02,
    // and for Fleet M09-T08), so the Fleet pair is the Hub's own Fleet grant.
    fn fixture() -> (tempfile::TempDir, HubStore, CredentialVaultEntry) {
        let root = crate::private_tempdir().expect("fixture directory");
        let store = HubStore::initialize(root.path()).expect("store");
        let vault = open_fixture_vault(store.clone(), root.path());
        let entry = CredentialVaultEntry::for_test(vault);
        let owner = CredentialEntry::own_login_fixture(Zeroizing::new("access-0001".into()), Zeroizing::new("refresh-0001".into())).expect("Owner entry");
        entry.vault().store_supplied_entry(owner, ReplacePolicy::ReplaceAny).expect("Owner barrier");
        crate::auth::credential_vault::fixtures::seed_own_fleet_grant(entry.vault(), "access-0002", "refresh-0002").expect("Fleet barrier");
        (root, store, entry)
    }

    #[test]
    fn sign_out_clears_both_slots_and_retains_keyring_and_attempts() {
        let (root, store, entry) = fixture();
        let generation = entry.vault().stored_generation(CredentialSlot::OwnerApi).expect("generation").expect("pair");
        entry.vault().begin_refresh(CredentialSlot::OwnerApi, generation).expect("counted attempt");
        let connection = store.open().expect("observer");
        let counts = || connection.query_row("SELECT (SELECT count(*) FROM credential_refresh_attempts), (SELECT count(*) FROM credential_refresh_fences), (SELECT count(*) FROM credential_legacy_fences)", [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?))).expect("retained counts");
        let before = counts();
        let keys = std::fs::read(root.path().join("secrets").join("credential-keys")).expect("keyring");
        let result = sign_out(&entry);
        assert!(result.succeeded(), "{result:?}");
        assert!(!result.scrub_pending, "bounded scrub completed");
        for slot in [CredentialSlot::OwnerApi, CredentialSlot::FleetApi] {
            assert!(entry.vault().load(slot).expect("read").is_none(), "slot cleared");
        }
        assert_eq!(counts(), before);
        assert!(std::fs::read(root.path().join("secrets").join("credential-keys")).expect("retained keyring") == keys, "keyring retained byte for byte");
    }

    #[test]
    fn rotation_says_when_the_write_ahead_log_still_holds_the_replaced_ciphertext() {
        let (root, _store, entry) = fixture();
        entry.vault().test_do_not_wait_for_readers();
        let reader = rusqlite::Connection::open(root.path().join("hub.sqlite")).expect("reader");
        reader.execute_batch("BEGIN").expect("long read");
        reader.query_row("SELECT count(*) FROM credential_pairs", [], |row| row.get::<_, i64>(0)).expect("snapshot");
        let held = rotate_credential_key(&entry).expect("rotated beside the reader");
        assert_eq!(serde_json::to_value(held).expect("result"), serde_json::json!({"status":"rotated","rows":2,"keyAgeDays":0,"scrubPending":true}));
        reader.execute_batch("COMMIT").expect("the read ends");
        assert!(!rotate_credential_key(&entry).expect("rotated alone").scrub_pending, "nothing held the log");
    }

    #[test]
    fn rotation_reports_rows_and_preserves_both_pairs() {
        let (_root, _store, entry) = fixture();
        let result = rotate_credential_key(&entry).expect("rotation barrier");
        assert_eq!(serde_json::to_value(result).expect("result"), serde_json::json!({"status":"rotated","rows":2,"keyAgeDays":0}));
        let plain = entry.vault().load(CredentialSlot::OwnerApi).expect("read").expect("pair");
        assert_eq!(plain.access.as_str(), "access-0001");
        // M09-T08: the Hub's own Fleet grant is resealed and loads.
        assert_eq!(entry.vault().load(CredentialSlot::FleetApi).expect("read").expect("pair").access.as_str(), "access-0002");
    }
}
