// SPDX-License-Identifier: AGPL-3.0-only

//! A Hub that took the login over, installed a window trust document and never
//! ran always-on goes back to history-only: closed window files are admitted
//! once no login is stored, an open window is not. Synthetic login.

use zeroize::Zeroizing;

use super::import_seam_coverage::{data_dir, store_with_vehicles};
use super::support::*;
use crate::{
    CredentialVaultEntry,
    auth::{credential_sign_in::sign_out, credential_vault::fixtures::open_fixture_vault},
    collection::window::{CloseReason, Phase, WindowController},
    config::HubConfig,
    credentials::OwnerTokens,
    platform::start_preflight::preflight_history_only,
};

struct TakenOver {
    rig: Rig,
    hub: WindowController,
    entry: CredentialVaultEntry,
    history: HubConfig,
}

impl TakenOver {
    fn new() -> Self {
        let rig = Rig::new();
        let hub = rig.trusted_hub();
        let (store, _, _) = store_with_vehicles(&rig);
        let data = data_dir(&rig);
        let entry = CredentialVaultEntry::for_test(open_fixture_vault(store, &data));
        let tokens = OwnerTokens::from_file_bytes(
            Zeroizing::new(b"window-access-0001".to_vec()),
            Zeroizing::new(b"window-refresh-0001".to_vec()),
        )
        .expect("synthetic source login");
        entry.store_source_takeover(&tokens).map_err(|error| error.code()).expect("take-over");
        let history = toml::from_str(&format!(
            "data_dir = {data:?}\nbind = '127.0.0.1:18443'\n[collector.legacy_auth]\nenabled = false\n\
             [import_source]\nmode = 'history-only'\n"
        ))
        .expect("history-only config");
        Self { rig, hub, entry, history }
    }

    fn refusal(&self) -> String {
        preflight_history_only(&self.history).expect_err("refused").to_string()
    }

    fn sign_out(&self) {
        assert!(sign_out(&self.entry).succeeded());
    }
}

#[test]
fn takeover_abort_admits_the_files_of_a_closed_window_after_sign_out() {
    let taken = TakenOver::new();
    assert!(taken.rig.window_dir().join("trust.json").exists(), "trust is installed");
    assert_eq!(taken.hub.open(&taken.rig.grant(0, 600)).expect("window").phase, Phase::Open);
    taken.rig.clock.advance(60);
    taken.hub.close(CloseReason::OperatorClose);
    taken.hub.finish_close().expect("close").expect("a handback");
    let kept = ["trust.json", "state.json", "ledger.jsonl"].map(|name| taken.rig.read(name));
    assert!(kept.iter().all(|bytes| !bytes.is_empty()), "all three window files exist");

    let refused = taken.refusal();
    assert!(refused.contains("control sign-out"), "a login is stored: {refused}");
    taken.sign_out();
    assert_eq!(preflight_history_only(&taken.history).expect("history-only start is admitted"), 0);
    assert_eq!(["trust.json", "state.json", "ledger.jsonl"].map(|name| taken.rig.read(name)), kept, "untouched");
}

#[test]
fn takeover_abort_refuses_an_open_window_and_names_the_way_out() {
    let taken = TakenOver::new();
    assert_eq!(taken.hub.open(&taken.rig.grant(0, 600)).expect("window").phase, Phase::Open);
    for signed_out in [false, true] {
        if signed_out {
            taken.sign_out();
        }
        let refused = taken.refusal();
        assert!(refused.contains("collection window is open"), "{refused}");
        assert!(refused.contains("window close"), "{refused}");
        assert!(refused.contains("control sign-out"), "{refused}");
    }
}
