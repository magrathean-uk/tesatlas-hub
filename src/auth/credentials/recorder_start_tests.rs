// SPDX-License-Identifier: AGPL-3.0-only

//! A login may arrive after startup. Check recorder admission and handback.

use super::*;

/// Third always-on review: the Hub records only once its store holds a login
/// (import, take over, serve still works); a windows-mode start hands back.
#[tokio::test]
async fn always_on_a_hub_becomes_the_recorder_once_it_holds_a_login() {
    use crate::collection::window::{
        EgressGate, ManualClock, ManualProbe, MemoryAnchor, NoHighWater, Phase, WindowConfig,
        WindowController, WindowDeps,
    };
    let scratch = crate::private_tempdir().expect("scratch");
    let rig = new_rig().await;
    let recorder = || crate::db::always_on_recorder_since(&rig.store.open().unwrap()).unwrap();
    let preflight =
        || crate::db::HubStore::preflight_import_source_key(rig.directory.path(), "default", false);
    let deps = |clock: &Arc<ManualClock>| WindowDeps {
        clock: clock.clone(),
        anchor: Arc::new(MemoryAnchor::new()),
        probe: Arc::new(ManualProbe::new(0.0)),
        gate: EgressGate::new(clock.clone()),
        handback: Arc::new(NoHighWater),
    };
    let config = || WindowConfig {
        dir: rig.directory.path().join("window"),
        claim_path: scratch
            .path()
            .join("home/.local/state/tesatlas-hub/host-claim.lock"),
        host_id: "host-always-on-recorder".to_owned(),
    };
    let clock: Arc<ManualClock> = Arc::new(ManualClock::new(T0));
    let hub = WindowController::start_always_on_with_login_claims(
        config(),
        deps(&clock),
        Some(scratch.path().join("home/.local/state/tesatlas-hub/logins")),
    );
    clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert_eq!(
        recorder(),
        None,
        "no login: not the recorder, the store stays importable"
    );
    preflight().expect("an import is admitted before the take-over");
    let taken = OwnerTokens::from_secret_parts(jg(), "refresh-0".into()).expect("synthetic pair");
    rig.vault().store_source_takeover(&taken).expect("takeover");
    clock.advance(120);
    assert_eq!(hub.tick(), Ok(Phase::Open));
    assert!(
        recorder().is_some_and(|since| since <= (T0 + 240) * 1000),
        "the Hub with a login records"
    );
    let refused = preflight().expect_err("the recorder refuses an import");
    assert!(
        matches!(refused, crate::db::StoreError::AlwaysOnRecorder { .. }),
        "{refused}"
    );
    assert!(refused.to_string().contains("hand back first"), "{refused}");

    drop(hub);
    let (_windows, _) =
        WindowController::start(config(), deps(&Arc::new(ManualClock::new(T0 + 600))));
    assert_eq!(recorder(), None, "handed back");
    preflight().expect("an import is admitted after the hand-back");
}

/// Setup can install a login between two one-minute seal checks. Drive the
/// real supervisor across that boundary without advancing the fake clock.
#[tokio::test]
async fn always_on_first_start_rechecks_authority_before_the_first_seal() {
    use crate::collection::window::{
        CollectorSlot, CredentialCustody, EgressGate, ManualClock, ManualProbe, MemoryAnchor,
        NoHighWater, Phase, Supervisor, WindowConfig, WindowController, WindowDeps,
    };

    #[derive(Default)]
    struct Slot(bool);
    impl CollectorSlot for Slot {
        fn start(&mut self, _: i64) -> Result<(), String> {
            self.0 = true;
            Ok(())
        }
        fn is_running(&mut self) -> bool {
            self.0
        }
        fn stop(&mut self) {
            self.0 = false;
        }
        fn release_lease(&mut self) -> Result<(), String> {
            Ok(())
        }
    }

    let home = crate::private_tempdir().unwrap();
    let clock = Arc::new(ManualClock::new(T0));
    let create = |rig: &Rig, host: &str| {
        let hub = Arc::new(WindowController::start_always_on_with_login_claims(
            WindowConfig {
                dir: rig.directory.path().join("window"),
                claim_path: home
                    .path()
                    .join(host)
                    .join(".local/state/tesatlas-hub/host-claim.lock"),
                host_id: "test-recorder".to_owned(),
            },
            WindowDeps {
                clock: clock.clone(),
                anchor: Arc::new(MemoryAnchor::new()),
                probe: Arc::new(ManualProbe::new(0.0)),
                gate: EgressGate::new(clock.clone()),
                handback: Arc::new(NoHighWater),
            },
            Some(home.path().join("shared-claims")),
        ));
        assert_eq!(hub.tick(), Ok(Phase::Open));
        let supervisor =
            Supervisor::new(hub.clone(), Slot::default()).with_custody(CredentialCustody::new());
        (hub, supervisor)
    };
    let first = new_rig().await;
    let second = new_rig().await;
    let (owner, mut recording) = create(&first, "one");
    let (copy, mut waiting) = create(&second, "two");
    let role = |rig: &Rig| crate::db::always_on_recorder_since(&rig.store.open().unwrap()).unwrap();
    assert!(role(&first).is_none());
    let pair = OwnerTokens::from_secret_parts(jg(), "refresh-0".into()).unwrap();
    first.vault().store_source_takeover(&pair).unwrap();
    second.vault().store_source_takeover(&pair).unwrap();

    let connection = first.store.open().unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER fail_mark BEFORE INSERT ON hub_metadata
        WHEN NEW.key='always_on_recorder_since' BEGIN SELECT RAISE(ABORT, 'mark busy'); END;",
        )
        .unwrap();
    assert!(
        !recording.step().collector_running,
        "collector started without a durable recorder mark"
    );
    assert_eq!(role(&first), None);
    connection.execute_batch("DROP TRIGGER fail_mark").unwrap();
    recording.reset_start_backoff();
    assert!(recording.step().collector_running);
    assert_eq!(role(&first), Some(T0 * 1000));
    assert!(matches!(
        crate::db::HubStore::preflight_import_source_key(first.directory.path(), "default", false),
        Err(crate::db::StoreError::AlwaysOnRecorder { .. })
    ));

    let blocked = waiting.step();
    assert_eq!(blocked.phase, Phase::Closed);
    assert!(!blocked.collector_running);
    assert!(!copy.gate().is_open());
    assert_eq!(role(&second), None);
    drop(recording);
    drop(owner);
    clock.advance(120);
    assert_eq!(waiting.step().phase, Phase::Closed);
    assert_eq!(role(&second), None);
    assert!(first.backend.token_posts().is_empty() && second.backend.token_posts().is_empty());
}

/// The waiting Hub says each reason once for a login and not at every check:
/// again when the login is replaced, and again when the reason changes.
#[tokio::test]
async fn always_on_a_blocked_login_logs_each_reason_once() {
    use crate::collection::window::{
        EgressGate, LoginClaim, ManualClock, ManualProbe, MemoryAnchor, NoHighWater, Phase,
        WindowConfig, WindowController, WindowDeps, owner_login_key,
    };
    let home = crate::private_tempdir().unwrap();
    let claims = home.path().join("logins");
    let owner = home.path().join("owner");
    std::fs::create_dir(&owner).unwrap();
    std::fs::write(owner.join("hub.sqlite"), b"").unwrap();
    let rig = new_rig().await;
    let store_a_login_of_the_owner = |refresh: &str| {
        let pair = OwnerTokens::from_secret_parts(jg(), refresh.into()).unwrap();
        rig.vault().store_source_takeover(&pair).unwrap();
        let login = owner_login_key(&rig.store.open().unwrap()).unwrap().expect("a stored login");
        drop(LoginClaim::acquire(&claims, &login, &owner).unwrap());
    };
    store_a_login_of_the_owner("refresh-0");

    crate::test_log_capture::arm();
    let clock = Arc::new(ManualClock::new(T0));
    let waiting = WindowController::start_always_on_with_login_claims(
        WindowConfig {
            dir: rig.directory.path().join("window"),
            claim_path: home.path().join("host-claim.lock"),
            host_id: "test-waiting".to_owned(),
        },
        WindowDeps {
            clock: clock.clone(),
            anchor: Arc::new(MemoryAnchor::new()),
            probe: Arc::new(ManualProbe::new(0.0)),
            gate: EgressGate::new(clock.clone()),
            handback: Arc::new(NoHighWater),
        },
        Some(claims.clone()),
    );
    let checks = || {
        for _ in 0..3 {
            clock.advance(120);
            assert_eq!(waiting.tick(), Ok(Phase::Closed));
        }
    };
    checks();
    rig.vault().clear_credential_pair(CredentialSlot::OwnerApi).unwrap();
    store_a_login_of_the_owner("refresh-other");
    checks();
    std::fs::remove_dir_all(&owner).unwrap();
    std::os::unix::fs::symlink(&owner, &owner).unwrap();
    checks();
    let log = crate::test_log_capture::disarm();
    assert_eq!(log.matches("login_taken_by_another_hub").count(), 2, "once for each login: {log}");
    assert_eq!(log.matches("login_claim_owner_unreadable").count(), 1, "{log}");
    assert!(!log.contains(&owner.display().to_string()), "a path in the log: {log}");
}
