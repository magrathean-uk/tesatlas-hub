## RESULT M09-T15
status: done
summary: I chose the smaller path: the service finds the cars itself, so there is no new operator path. When the collector would start inside an Open window, the start path finds the cars once per window if the Hub holds a taken-over login and no car. It uses the same gated discovery as `setup` and records every listed car. The operator path would have needed a channel request, an authority method, a CLI verb and an app caller; channel.rs, authority.rs, cli.rs and dispatch.rs are unchanged.
- Criteria: (1) met: cars found in the first Open window with no code exchange; (2) met: `own_pair` unchanged, the egress gate refuses outside a window, the only request is the products list; (3) met: a Hub on another provider or with a configured car is left untouched, without the vault being opened; (4) met: the finish page now says the cars appear once the first collection window opens.
- Review items: 1 done (built on the M09-T04 discovery gate). 2 done: I cherry-picked the app commit 2e6d1ab2 with -x as 91b68472, so the finish-page edit (6fd49208) merges cleanly with task/M09-T05. 3 done: the M09-T08 files are untouched. 4 done: committed after each step that compiled. 5 done: hostload with --wait 14400, RUSTUP_TOOLCHAIN=1.98.1, cargo --version printed. 6 done: neighbouring files changed are listed in changes. 7 not hit: the credential_sign_in filter passed 36/36. 8 done: no Keychain call; tests use the loopback stub only.
changes: src/auth/credential_sign_in/discovery.rs, src/auth/credential_sign_in/discovery_tests.rs; neighbouring files changed for this feature: src/auth/credential_sign_in.rs (one re-export) and src/application/main/macos_service.rs (the collector start path); app: macos/TesatlasHubApp/TesatlasHubApp/OnboardingWindowController.swift, macos/TesatlasHubApp/TesatlasHubAppTests/SourceTakeoverFlowTests.swift. Carried in unchanged by the cherry-pick, not written here: those two files plus HubController.swift and SourceDiscovery.swift. Commits: 91b68472, 6fd49208, 18491da3.
verification: at 18491da3, run through hostload:
- `cargo test --locked --lib credential_sign_in`: pass, 36/36 (3 new takeover_cars_* tests).
- `cargo test --locked --test cli_admission`: pass, 12/12.
- `cargo check --locked --all-targets`: pass.
- Repository lint `cargo clippy --locked --all-targets -- -D warnings`: pass.
- Negative case: widening the gate to accept the Hub's own login makes takeover_cars_skip_every_other_login_and_provider fail at discovery_tests.rs:472 with "own sign-in: CredentialCommandError { code: "discovery_settings_invalid" ... }". The change was reverted and the tree is clean.
- AppKit: both SourceTakeoverFlowTests finish-page tests pass.
- Layout, provenance and name-policy (--strict) gates: pass.
- Details: .plan/work/M09-T15/evidence.md
risks: The new code in the collector start has no test of its own (the decision and the discovery are tested in the library), and no live window ran. Discovery takes every listed car, because the source collected the whole account; failures are logged and retried at the next window, with nothing shown in the app until then. If the history import already bound a car, the Hub counts as configured and this path leaves it alone. If task/M09-T05 is rewritten before the merge, the cherry-picked copy 91b68472 may conflict.
questions_for_g: none
