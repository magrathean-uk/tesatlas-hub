// SPDX-License-Identifier: AGPL-3.0-only

/// A data backup holds no sign-in, and one made before a login's first refresh
/// holds no fence for it either. The restored Hub cannot know whether that
/// login was used since, so it refuses to take it over and asks for a sign-in
/// at the Hub.
#[test]
fn restored_hub_refuses_source_takeover_and_accepts_its_own_sign_in() {
    let take = || takeover_tokens(&takeover_jwt(Some(epoch_now() + 28_800)), "refresh-0001");
    let root = crate::private_tempdir().expect("root");
    let vault = open(root.path());
    vault.store_source_takeover(&take()).expect("take-over before the backup");
    let backups = crate::private_tempdir().expect("backup root");
    let restored_root = crate::private_tempdir().expect("restore root");
    let restore = |source: &Path, name: &str| {
        let generation = backups.path().join(name);
        crate::data_recovery::create_data_backup(&HubStore::initialize(source).expect("store"), &generation).expect("data backup");
        let restored = restored_root.path().join(name);
        crate::data_recovery::restore_data_backup(&generation, &restored).expect("restore");
        restored
    };
    let restored = restore(root.path(), "first");
    let again = open(&restored);
    let error = again.store_source_takeover(&take()).expect_err("take-over after a restore");
    assert_eq!(error.code(), "fresh_sign_in_required");
    assert!(again.load(OWNER).expect("load").is_none(), "nothing stored");
    assert!(!restored.join("secrets").join("credential-keys").exists(), "no keyring created");

    let session = again.begin_sign_in(OWNER).expect("sign-in session");
    let grant = RedeemedGrant::from_validated_redemption(session, Zeroizing::new("access-0003".into()), Zeroizing::new("refresh-0003".into()), 28_800, None, None).expect("validated redemption");
    let generation = again.store_hub_grant(grant).expect("sign-in at the restored Hub").generation();
    assert_eq!(pair(&again).origin, Some(CredentialOrigin::HubLogin));
    again.begin_refresh(OWNER, generation).expect("the new sign-in refreshes");
    drop(again);

    let twice = restore(&restored, "second");
    let status = crate::auth::credential_sign_in::credential_status(&HubStore::initialize(&twice).expect("store"), &twice, 1_800_000_000_000).expect("status");
    assert_eq!(status.credential_store.opaque_legacy_fences, 1, "repeated restores keep one mark");
    assert!(status.credential_store.token_entry_requires_sign_in);
}
