# M09-T24 repair - the one repair after Codex's review

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T24). Continue on your branch `task/M09-T24-fleet-refusal-lines` (fc05e624). Codex's review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T24/findings.md` (changes required, three findings). This is the one repair; after it Codex gives one yes or no.

## Lead's rulings
1. Finding 1, configuration and rename-preparation failures: every `setup-fleet` verb maps a configuration that cannot be read to `config_unreadable: <text>` and one that is invalid to `config_invalid: <text>`, exactly as `figures` does (`src/runtime/fleet_figures.rs:92`, `:146`); the rename hand-over's I/O failure becomes one contracted line with a code of its own (name it in your notes). The development journal's early exit and flush message are development-switch only: out of scope, no change. Clap usage errors (exit 2) stay as they are: the contract permits them; no change.
2. Finding 2, warnings: the Fleet verbs load the configuration with the diagnostic-collecting loader that `figures` uses and do not print its warnings, so standard error is empty on success and exactly the one refusal line on refusal.
3. Finding 3, coverage:
   - Add whole-line cases for every refusal code a test can reach without Tesla traffic, an open collection window or a stored login: at least `control_channel_failed`, the `keyring_*` codes reachable with an unreadable or missing credential key file in the test's own data folder, `sign_in_binding_invalid`, the scope refusals, `config_unreadable`, `config_invalid` and the rename code. Each goes into the fixture.
   - For codes only reachable with Tesla, a window or a stored login: one unit test of the shared reporter that takes every Fleet refusal code the source defines (enumerate them from the type, not a hand list, if the type allows it) and asserts the bare `<code>: <text>` line. Name in your notes any code still covered by neither.
   - The Rust test writes the fixture only after every captured line has passed its assertions, so a failing run never leaves the tracked fixture changed.
4. The doubled code from `setup_refusal`: unchanged in this task (lead's follow-up after Fleet lands).

## Limits and verify
Same as the first brief (`/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T24-start.md`): no other command's output, no exit code, no success output changes. One lane entry: `cargo check --locked --all-targets`, `cargo test --locked --test cli_admission`, the new unit test by name, Clippy `-D warnings`, the four gates, then the app classes `FleetSignInFlowTests FleetOnboardingRecoveryTests` (owner at the Mac; exit 75 means NOT RUN: owner away). Commit with pathspecs; update `notes.md`.
