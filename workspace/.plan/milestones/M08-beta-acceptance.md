---
id: M08
name: beta-acceptance
weight: 9
status: planned
---
# M08 beta-acceptance
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

> 17 November 2026 (DEC-191, DEC-190): there is no beta phase. This milestone is the acceptance of version 1.0, the fully working Hub. Wherever it says "beta", read "1.0"; the clauses that need TeslaMate collecting beside the Hub are superseded, because the two cannot share the car's live stream. File and task names are left as they are.
The release gate for the Hub beta beside TeslaMate on the owner's Mac and the macOS 13 guest. Nothing here publishes, tags or pushes; those stay with G. Delivers the App plan's H3 (T04); 100 percent also needs the App plan's phone acceptance (external item).

## Goal
At one beta commit every repository gate passes; the beta runs in G-approved windows with TeslaMate collecting and its token never touched; a reviewer that implemented none of the work passes journeys 1, 2, 4, 5 and 6 (Hub and HA parts) from current receipts; App v7 is accepted on G's iPhone against this Hub; astra's release gate reads ready.

## Definition of Done
- [x] Review: the S2b target table is signed by G (evidence: .plan/work/PLAN-v2/evidence.md:15)
- [ ] Review: the beta runbook (`hub` `docs/operations/beta-side-by-side.md`) covers install, own Tesla login, collection windows and rollback, read-only import, backups and stopping the Hub, in neutral wording with only allow-listed name exceptions
- [ ] The beta build is produced locally at the beta commit, ad-hoc signed, for the owner's Mac and the macOS 13 guest only (repo hub): `scripts/build-macos-app.sh`
- [ ] Review: journey 4 passes in `<lab-vm>` inside its own G-approved window with the Mac Hub's collector stopped: setup, import, Legacy on own login, closed window, locked screen, intentional stop, keep-awake, notifications (redacted attestation `.plan/work/M08-T03/receipt.md`; raw evidence in `~/dev/machine/records/teslatlas/hub-evidence/M08-T03/`)
- [ ] Review: H3 beta window: each window G-approved and closed at its expiry, TeslaMate kept collecting (its positions advanced), the Hub's credential audit shows only its own grant, read-only import kept history current between windows (redacted attestation `.plan/work/M08-T04/receipt.md`; raw evidence in `~/dev/machine/records/teslatlas/hub-evidence/M08-T04/`)
- [ ] Review: memory, idle, intake, read API and import figures are within the S2b targets or changed by a dated G decision
- [ ] Every Hub gate passes at the beta commit, including layout, provenance and strict naming (repo hub): `scripts/gate.sh full`
- [ ] The Home Assistant gate passes at its beta commit (repo teslatlas-home-assistant): `tools/gate.sh`
- [ ] The workspace gates pass at the beta commit (repo workspace): `scripts/gate.sh syntax && scripts/gate.sh governance`
- [ ] Review: every receipt names a commit at or after the last change in its area, or was re-run on the beta commit (`.plan/work/M08-T05/result.md`)
- [ ] Review: an independent reviewer passes journeys 1, 2, 4, 5 and 6 (Hub and HA parts) from the current receipts and a re-run sample (`.plan/work/M08-T06/result.md`)
- [ ] Review: external, App plan M05: App v7 accepted on G's iPhone against this Hub beta, every DoD item of `app/.plan/milestones/M05-phone-acceptance.md` ticked; App implementation stays in the App plan
- [ ] Review: astra release gate verdict is ready (`.plan/work/M08-T07/result.md`)

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M08-T01 | Write the beta runbook | terra | S | size:S | done |
| M08-T02 | Build the beta app locally at the beta commit | luna | S | size:S, mechanical | todo |
| M08-T03 | Run journey 4 in the macOS 13 guest | terra | M | size:M, gate | todo |
| M08-T04 | Run the beta windows on the owner's Mac beside TeslaMate (H3) | terra | M | size:M, gate | todo |
| M08-T05 | Run the final-commit gates and re-validate receipts | terra | M | size:M, gate | todo |
| M08-T06 | Independent acceptance of journeys 1, 2, 4, 5 and 6 | sol | M | size:M, gate | todo |
| M08-T07 | Release gate | astra | M | size:M, gate | todo |
| M08-T08 | Clear the clippy backlog in one pass | terra | M | size:M, risk:low | done |
| M08-T09 | Translate the Mac app lines added in English only | terra | M | size:M, risk:low | done |
| M08-T10 | Hub app pre-beta batch: import after windows, pair a phone, label width | sol | M | size:M | done |
| M08-T11 | Rebuild the macOS 13 and macOS 27 guests after the farm was emptied | terra | S | size:S | done |
| M08-T12 | Rename the Hub to Tesatlas with migrations (DEC-160) | sol | L | size:L, cross-cutting, risk:high | done |
| M08-T13 | Rename tool and keep-list, dry-run on copies (DEC-160) | codex | M | size:M | done |
| M08-T14 | Rename the workspace, this Mac's folders and the GitHub repos (DEC-160) | terra | M | size:M | todo |
| M08-T15 | Hub main passes Clippy with -D warnings | terra | S | size:S, mechanical | done |
| M08-T16 | Rename hand-over completes for a Hub that has a car (readiness between windows) | sol | S | size:S, risk:high | done (main 878cd3ca, pushed 17 Nov 13:17 GMT; case F open as M08-T21) |
| M08-T17 | The gate's dependency audit passes (six advisories) | terra | S | size:S | done: on main at e8556ed3, pushed 18 Nov 04:16 GMT (DEC-235: Codex approve; Rust suite 4,086 passed, 0 failed; the audit passes). Earlier: round 3 returned at b7e8fe48 (18 Nov, DEC-232 route a): Clippy line fixed; golden delta packs refreshed after a proof that only header bytes 98 and 99 (and the stored parent digest text) differ; audit passes with no vulnerability line. Candidate-c e8556ed3 (main 00c05d06 + this branch) is in the night's Rust suite; Codex's one yes or no is REV3-CX-M08-T17. Landing: the name policy needs `--accept-growth` for the three pack pins. Earlier: back in progress (DEC-229): reviewed and approved as a diff, but the night suite on a branch holding it failed Clippy (`src/storage/db/tests/b3_c9_cc.rs:215`) and the delta fixture test (a regenerated pack has a new digest with the new bundled SQLite). Next round: say what changes in pack bytes and what that means for installed Hubs and phones before regenerating any fixture; then Clippy, the whole suite, the audit |
| M08-T18 | The running service refuses every vehicle action (Legacy, on main) | sol | S | size:S, risk:high | done (main c8897b00, pushed 17 Nov 15:05 GMT; Codex approved) |
| M08-T19 | A hand-back publication that finds nothing changed is cheap, and none of it makes the Mac sluggish | sol | M | size:M, risk:high | done: on main at f92404c9, pushed 18 Nov 02:24 GMT (DEC-231; whole Rust suite 4,047 passed, 0 failed; no app file changed). Earlier: accepted at 181c7d0a (production ac951d81 reviewed, DEC-224; tests-only follow-up read by the lead, DEC-228); in the night candidate |
| M08-T20 | Design: storage and publication cost with an imported history (packs folder, rotation rewrite, state table) | sol | M | size:M | done: design note `.plan/work/M08-T20/design.md` (Codex, 18 Nov), ruled on by the lead (DEC-237); the owner hears the outcome in the morning report |
| M08-T21 | After Try Again the app shows its window, and Try Again does not wait out launchd | sol | S | size:S, risk:high | done (main e829661d, pushed 17 Nov 17:27 GMT; guest run Part 5) |
| M08-T22 | The service opens its listener without a whole-store or whole-pack check | sol | S | size:S, risk:high | done: landed at 1a543384; guest case H at main 7a6e17b5 passed on the 2.28 GB store (Part 6 of `.plan/work/M08-T12/guest-proof.md`: both cold hand-overs served 1.6 s after the app started, margin about 42 s to the 45 s check; the packs are not part of the proof) |
| M08-T23 | Main builds and its tests compile on Linux | lead | S | size:S, risk:low | done (main deb0b194; Linux proof by the owner's cloud check, 17 Nov 16:40 GMT) |
| M08-T24 | The Mac app's tests make no sound | terra | S | size:S, risk:low | landed and pushed at 7a6e17b5 (17 Nov, 20:22 GMT; 495 app tests, none failed, the four gates; no direct sound call outside the helper). Open: direct `NSAlert` sites the writer listed, not shown to be reached by tests; the Fleet branches take it through M09-T19c |
| M08-T25 | The app's Start runs no whole-store check | sol | S | size:S, risk:high | done: on main at f92404c9, pushed 18 Nov 02:24 GMT (DEC-231; whole Rust suite 4,047 passed, 0 failed; no app file changed). Earlier: accepted at 8ccecbd2 after its one yes or no (DEC-228: the defect is repaired; two rare classes of start-stopping states stay with the start itself); in the night candidate; owed: the guest run of Start on the 2.28 GB store |
| M08-T26 | The service runs as a background process (LaunchAgent), measured | sol | S | size:S, risk:high | done without a change (DEC-227): the app's LaunchAgent already sets `ProcessType = Background`; the installed service was seen at scheduler priority 4, throttled band, while busy |
| M08-T27 | Two boundary tests for changes made at the review's intake (window expiry cap after a reboot; a gap charge whose battery returns to the same value) | terra | S | size:S | done: on main at 27961ded, pushed 18 Nov 05:26 GMT (tests only, risk:low; each test shown to fail on its moved boundary) |
| M08-T28 | The journal test of the app writes no folder on the external drive (it blocks an unattended run on a consent that nobody answers) | terra | S | size:S | done: on main at bc911e27, pushed 18 Nov 07:03 GMT (risk:low; the journal tests pass on the private test volume with none skipped; every app test class passes, 905 of 905). It was a tidy change, not the cause of the night's blocks (DEC-238) |
| M08-T29 | Storage step 1: a reference census, and reclaiming only what is proven expired or orphaned (design M08-T20) | sol | M | size:M, risk:high | todo (DEC-237) |
| M08-T30 | Storage step 2: the import's per-row state without its redundant index and text; the catalogue compacted (design M08-T20) | sol | M | size:M, risk:high | todo (DEC-237) |
| M08-T31 | Two byte-integrity debts: the updates-only "unchanged" by logical content, and a digest check on legacy pack bytes that are sent (design M08-T20) | sol | M | size:M, risk:high | todo (DEC-237) |
| M08-T32 | The start says where its time goes; optional work moves behind the listener (design M08-T20) | terra | S | size:S | todo (DEC-237; inputs: the splits of guest run P6j) |
| M08-T33 | Two app tests fail on main in a whole run (the scratch guard and one onboarding test) | terra | S | size:S | done: on main at 7096a483, pushed 18 Nov 06:41 GMT. The scratch guard objected to one test source (`HubRenameMigrationTests.swift`, a fixture under the temporary folder), now under the test scratch root; the onboarding test had failed only because its test host was killed when the stuck runs were torn down. Every app test class passes on that head: 905 of 905 |
| M08-T34 | One backup settings test depends on timing and fails when the Mac is busy | terra | S | size:S | done: on main at 2032c019, pushed 18 Nov 08:09 GMT (fixed test 10 of 10 under full CPU load, old test failed 1 of 10) |
| M08-T35 | Address lookup off by default everywhere; the onboarding offers to turn it on (DEC-246) | sol | M | size:M | todo |
| M08-T36 | The Mac app shows no vehicle actions (DEC-246) | terra | S | size:S | todo |
| M08-T37 | The command line sends Legacy vehicle actions with a confirm inside an open window (DEC-246; lifts DEC-194 for the CLI) | sol | M | size:M, tier-A | merged (`0129efa7`), then withdrawn by the December contract: no vehicle action is sent ([decisions](../DECISIONS.md#no-longer-in-force)). Do not rebuild |
| M08-T38 | Review finding #19: stream frames survive a crash without a full sync per frame (DEC-246) | sol | M | size:M | todo |
| M08-T39 | Review finding #39: the restart gap never tombstones real Hub rows (DEC-246) | sol | M | size:M | todo |
| M08-T40 | Review finding #44: a fine-to-coarse odometer fall loses no distance on mixed drives (DEC-246) | sol | M | size:M | todo |
| M08-T41 | The import's final report shows the checked range and per-route counts (DEC-246) | terra | S | size:S | todo |

## Acceptance criteria
### M08-T01 Write the beta runbook
- May start now as a draft from the M02-T01 design and the backup decisions (DEC-071); the final pass follows M02-T05 and M06.
- Steps for install, own Tesla login, opening and closing a collection window and its rollback (links `docs/operations/collection-windows.md`), read-only import, backups and restore, stopping or removing the Hub; states that the other logger is never stopped or re-logged; neutral path and wording, any compatibility sentence only as already allow-listed; strict name policy passes.
- repo: hub
- verify: `test -s docs/operations/beta-side-by-side.md && python3 scripts/verify-name-policy.py --strict && python3 scripts/verify-provenance.py`
- files: `docs/operations/beta-side-by-side.md`, `provenance-manifest.json`

### M08-T02 Build the beta app locally at the beta commit
- Built in the `hub/` checkout with `scripts/build-macos-app.sh` under the heavy-build lock; ad-hoc signature only (MASTER_PLAN Authorisations row "2 ok", E1 R-E build); no certificate, notarisation or copy leaving this Mac and its guest; receipt records the commit and artefact hash.
- repo: workspace
- verify: `test -s .plan/work/M08-T02/receipt.md`
- files: `.plan/work/M08-T02/**`

### M08-T03 Run journey 4 in the macOS 13 guest
- G gate: the window is G-approved; the Mac Hub's collector is stopped for its length; through the guarded `vm-tart` wrapper (read the VM farm README first); arm64 app and LaunchAgent copied in over SSH; any owner step (guest login) is requested from G, never typed by the agent.
- Raw evidence stays in `~/dev/machine/records/teslatlas/hub-evidence/M08-T03/` (internal drive, mode 0700); the receipt is a redacted attestation with the sha256 and path of each raw file (ARCHITECTURE.md Conventions, private evidence).
- repo: workspace
- verify: `test -s .plan/work/M08-T03/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M08-T03 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`
- files: `.plan/work/M08-T03/**`, `~/dev/machine/records/teslatlas/hub-evidence/M08-T03/**`

### M08-T04 Run the beta windows on the owner's Mac beside TeslaMate (H3)
- G gate per window: the Hub runs from the M08-T02 build; collection only inside G-approved windows, read-only import between them; receipt records each grant and automatic stop, the Hub's credential audit, TeslaMate's latest position id advancing, S2b measurements and any incident with its rollback.
- Raw evidence stays in `~/dev/machine/records/teslatlas/hub-evidence/M08-T04/` (internal drive, mode 0700); the receipt is a redacted attestation with the sha256 and path of each raw file (ARCHITECTURE.md Conventions, private evidence).
- repo: workspace
- verify: `test -s .plan/work/M08-T04/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M08-T04 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`
- files: `.plan/work/M08-T04/**`, `~/dev/machine/records/teslatlas/hub-evidence/M08-T04/**`

### M08-T05 Run the final-commit gates and re-validate receipts
- At the beta commit: `scripts/gate.sh full` in `hub` (night window), `tools/gate.sh` in Home Assistant and `scripts/gate.sh syntax` and `scripts/gate.sh governance` in the workspace pass; lists every receipt in M01 to M08 with its commit and marks it current or re-run; a receipt whose area changed after it is re-run before T06.
- repo: workspace
- verify: `scripts/gate.sh syntax && scripts/gate.sh governance && test -s .plan/work/M08-T05/result.md`
- files: `.plan/work/M08-T05/**`

### M08-T06 Independent acceptance of journeys 1, 2, 4, 5 and 6
- Reviewer has implemented none of the work under review; reads every current receipt, re-runs a sample of the focused tests at the beta commit, and returns pass or numbered gaps per journey.
- repo: workspace
- verify: `test -s .plan/work/M08-T06/result.md`
- files: `.plan/work/M08-T06/**`

### M08-T07 Release gate
- `astra-validate` in release mode after every other DoD item in M00 to M08 is ticked, including the App M05 external item; verdict ready or numbered blockers.
- repo: workspace
- verify: `test -s .plan/work/M08-T07/result.md && python3 ~/.claude/skills/plan/scripts/percent.py --repo . --check`
- files: `.plan/work/M08-T07/**`


### M08-T10 Hub app pre-beta batch: import after windows, pair a phone, label width
- DEC-149: a signed-in Hub that has collected in windows can run Import History from the Mac app (the service path M03-T23 accepts); the app stops and restarts the service around it as the CLI path does, and says what happens to the window data.
- DEC-152: the Mac app has a "Pair a phone" action: it sets up the LAN TLS identity when missing (same shape as DEC-152: P-256, the Mac's .local name, 397 days, data dir `tls/`, bind 0.0.0.0:8443), then shows the one-time pairing link with a Copy button and an expiry; never logs it. The Hub's "Scan with Teslatlas" wording and QR become "Paste this link in Tesatlas" (the App has no scanner); the beta runbook `docs/operations/beta-side-by-side.md` gains the steps.
- Service Details: the "Collection window" label is not truncated at the default window width.
- AppKit tests do not steal focus; no login or default keychain use.
- repo: hub
- verify: `cargo check --locked --tests && scripts/test-macos-appkit-focused.sh HubControllerTests && scripts/test-macos-appkit-focused.sh HubDiagnosticsPresentationTests`
- files: `macos/TeslatlasHubApp/**`, `src/runtime/operator/**` (pairing link and TLS setup verbs only), `src/application/**` (the same), `docs/operations/beta-side-by-side.md`, and their tests


### M08-T11 Rebuild the macOS 13 and macOS 27 guests after the farm was emptied
- `<lab-vm>` (Ventura base, for M08-T03) and `<lab-guest>` (clone of the shared `macos27-base`, for the M06-T17 Keychain proofs under DEC-156) exist in the 4TB farm, reach SSH by the Mac key and are stopped; the VM README rows are right.
- repo: workspace
- verify: `test -s .plan/work/M08-T11/notes.md`
- files: `.plan/work/M08-T11/**`, the two guest rows of `/Volumes/4TB/dev/lab/VM/README.md`


### M08-T12 Rename the Hub to Tesatlas with migrations (DEC-160)
- Scope `.plan/work/RENAME-SCOPE/scope.md` (Hub and wire parts): the scripted swap with the M08-T13 keep-list, file moves, crate/binary/npm/HA names, app name and bundle ID, LaunchAgent label, data folder and Keychain migrations, env-var fallbacks, wire tokens with the old ones accepted for one release, crypto domain strings, legal name-only change with the lock regenerated. Lands after the in-flight Hub branches; installed on G's Mac with a fresh import; the Keychain migration is proven in the guest first (DEC-156).
- repo: hub
- verify: `scripts/gate.sh full` and the M08-T13 tool's `--check` reports no unlisted old-name hit
- files: the whole Hub tree except the keep-list

### M08-T13 Rename tool and keep-list, dry-run on copies (DEC-160)
- A script that swaps every case form of the old name in tracked live files and moves paths, driven by a keep-list (history, archives, receipts, App Store IDs, third-party names), with `--dry-run` counts and `--check` that fails on any unlisted hit; run on throwaway copies of the three repos only.
- repo: workspace
- verify: the dry-run report for all three repos in `.plan/work/M08-T13/`
- files: `scripts/rename/**`, `.plan/work/M08-T13/**`

### M08-T14 Rename the workspace, this Mac's folders and the GitHub repos (DEC-160)
- At a quiet point with no jobs running: the workspace swap, the workspace folder (temporary link at the old path), 4TB lab, worktree and job folders, `env.private.zsh` variables with old aliases for one week, records, memory, skills, Codex and Claude config, presets; `git worktree repair`; GitHub renames with redirects and remotes updated.
- repo: workspace
- verify: the M08-T13 `--check` on the workspace, `git remote -v` in all three repos, every worktree resolves
- files: workspace tree, the named machine paths

### M08-T08 Clear the clippy backlog in one pass
- `cargo clippy --locked --all-targets -- -D warnings` is clean on hub `main` (about 70 errors on 11 November 2026). Mechanical fixes only: no behaviour change, no `#[allow]` on a whole module or crate, an item-level `#[allow]` only with a one-line reason. `src/import/source_db/**` is left to M03-T08 unless clippy fails there, in which case the smallest fix.
- repo: hub
- verify: `cargo clippy --locked --all-targets -- -D warnings`
- files: `src/**`, `tests/**`, `compute/**`, `protocol/**`

### M08-T09 Translate the Mac app lines added in English only
- Every key that M02-T08, M04-T03 and M06-T04 added to the Mac app on 11 November 2026 (collection status, backups, backup status, device list, source-key removal) has a proper translation in every `*.lproj` under `macos/TeslatlasHubApp/TeslatlasHubApp/Resources/`, not the English text; English variants (en-AU, en-GB, en-IN) use their own spelling. Placeholders, key names and the key count per locale stay identical; `HubLocalizationTests` passes with its count pin updated only if keys were added.
- Neutral wording: plain feature descriptions, no risk, safety or legal framing; product and command names stay untranslated.
- repo: hub
- verify: `scripts/test-macos-appkit.sh` limited to `HubLocalizationTests` if the script takes a filter, else the full script once
- Round 1 (12 November 2026) found the backup, device-list and collection-status lines are English literals in Swift, not keys: they become keys (same naming scheme as the neighbouring keys), translated in all 52 locales, and the count pin in `HubLocalizationTests` is raised by exactly the number of new keys. The stray direction mark in `he` for `hub.SourceServerImporter.697.2537` is removed.
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/Resources/**`, `macos/TeslatlasHubApp/TeslatlasHubApp/**/*.swift` (user-visible literals of the 11 November screens only), `macos/TeslatlasHubApp/TeslatlasHubAppTests/**`

### M08-T15 Hub main passes Clippy with -D warnings
- `cargo clippy --locked --all-targets -- -D warnings` fails on main (needless borrows in `src/storage/db/live_sync.rs`, a redundant `seeded` rebinding and others, Rust 1.98 lints), outside every open task's files. Mechanical fixes only, no behaviour change; runs after the open Hub branches land and before the rename batch.
- repo: hub
- verify: `cargo clippy --locked --all-targets -- -D warnings && cargo check --locked --tests`
- files: the files Clippy names


### M08-T16 Rename hand-over completes for a Hub that has a car (readiness between windows)
- Found by the second lab-guest proof on 17 November 2026 (`.plan/work/M08-T12/guest-proof.md`, Part 2; cause in `.plan/work/P6b-M08-T12/notes.md`): after the rename (1ac8196a on main), a Hub with a login and a car moves intact, but the renamed app stops on "replacement Hub service did not become stably ready" at every start and never shows its main window; the earlier LaunchAgent file stays behind. The hand-over waits for ten consecutive HTTP 200 answers within five seconds (`src/platform/name_migration/cli.rs:69-71`, `wait_for_current_installed_readiness` in `src/platform/macos_launch_agent.rs`), but a Hub with a car answers 503 `collector_absent` between windows, and inside a window its own restart leaves the collector absent for about 11 seconds. The first proof passed only because a Hub with no car answers 200.
- The hand-over confirms the replacement service the way pairing and the import already do: the same process serving the same configuration counts as started when it reports the between-windows state; a real fault (credential store, catalogue, quarantine, history it cannot serve) still does not count. Inside an open window the wait covers the restart of the collector.
- A Hub left in the failed state by the 1ac8196a build (moved, running, earlier LaunchAgent file still present, alert at each start) completes the hand-over at the next start of the fixed build, with no data moved twice.
- Regression tests: a Hub with a configured car and no open window; the same inside an open window with the restart delay; a replacement that reports a real fault is still refused with the truthful alert.
- repo: hub
- verify: `cargo test --locked --lib name_migration && scripts/test-macos-appkit-focused.sh HubRenameMigrationTests`
- files: `src/platform/name_migration/**`, `src/platform/macos_launch_agent.rs`, `macos/TesatlasHubApp/TesatlasHubApp/HubRenameMigration.swift`, and their tests

### M08-T17 The gate's dependency audit passes (six advisories)
- `scripts/gate.sh full` fails its audit step on six advisories that predate the rename (RUSTSEC-2026-0385 ctutils, -0459 libsqlite3-sys, -0391 zstd, -0403 and -0398 zstd-safe, -0410 zstd-sys; BACKLOG HUB-ADVISORIES).
- Each advisory is cleared by the smallest version change that clears it. A change inside the current major versions is made. A change that needs a new major version or a source change is not made: it is reported with what it would touch.
- `cargo audit` as the gate runs it reports no vulnerability, or only those reported as needing a larger change; `cargo check --locked --all-targets` and the full `cargo test --locked` pass; no advisory is silenced by an ignore entry.
- repo: hub
- verify: `cargo audit --no-fetch --stale && cargo test --locked`
- files: `Cargo.toml`, `Cargo.lock`, the vendored advisory copy only if the gate needs it refreshed

### M08-T18 The running service refuses every vehicle action (Legacy, on main)
- Found by the Fleet repair on 17 November 2026 (`.plan/work/M09-T19a/result.md`, item B1): on main a Legacy Hub's running service executes a vehicle action that the operator sends with `control <action> --confirm` inside an open window (the resident executor in the collector). The programme's rule is that no vehicle command is sent until the owner lifts it. Nothing calls that verb today, but the product must refuse it.
- Every vehicle action (wake, climate, charge, lock and the rest of the mapped actions) is refused before any send, at the command line and at the place where the running service would execute it, with a fixed refusal. Reads and the collector's own polling are untouched.
- A test drives a running Legacy service inside an open window and shows the refusal for every action, with the stub recording that nothing was sent.
- The change is the Legacy part of the Fleet repair (commit 4d4e825f on `task/M09-T19a-fleet-repair-service`: `src/application/main/control.rs` and the Legacy executor in `src/collection/collector/fleet_setup.rs`), applied to main so that it lands before the Fleet line does and merges with it without a second version.
- repo: hub
- verify: `cargo test --locked --lib vehicle_action && cargo test --locked --test cli_admission`
- files: `src/application/main/control.rs`, the Legacy resident executor in `src/collection/collector/**`, their tests

### M08-T19 A hand-back publication that finds nothing changed is cheap, and none of it makes the Mac sluggish
- Found on the owner's Mac on 17 November 2026 (DEC-198 addendum, DEC-199; G: "why hub takes 300% cpu for this long?", "i killed it as it chocked mac", "Yes, I quit it"). After every service start and every window close the installed service re-verifies and re-publishes its whole imported history on the thread `hub-handback-publication`: 12 to 14 minutes at 50 to 95% of one core, a 250 MiB peak when it writes, and on most runs the outcome `Published(Unchanged)`. The owner quit the service because of it. Explanation from the code: `.plan/work/EXPLAIN-PUBLICATION-COST/notes.md`; figures: `.plan/work/M04-T04/windows.md` (17 November).
- A hand-back that will end as unchanged is recognised before the kept stage is verified or copied: on the largest lab history it uses under two seconds of CPU and writes no pack, and the head is served again under the new coverage. If that needs a value the existing store does not hold, the first hand-back after the upgrade may be a full one; both are tested.
- A hand-back that does publish verifies the kept stage once and each pack once. A damaged stage, a damaged pack and a stage whose content does not match its recorded digest are each still refused, by tests that fail without the check.
- The hand-back runs at background priority (macOS utility or background QoS; the lowest class available on Linux). What waits for it during an open window is stated and not made worse.
- The app's Start runs no whole-store and no whole-pack check, if it does today.
- Measured in the lab on synthetic histories at three sizes, before and after: CPU seconds, peak footprint and packs written, for an unchanged hand-back and for one new drive (`.plan/work/M08-T19/measure.md`).
- No schema change here. The duplicate index of the import's state table, the size of the packs folder and the full rewrite at every rotation go to M08-T20.
- repo: hub
- verify: `cargo test --locked --lib handback` and `cargo test --locked --lib physical_` (focused, in the day lane), plus the lab measurement
- files: hub/src/import/source_db/importer/physical_kept.rs; hub/src/sync/physical_publication.rs; hub/src/import/source_db/stage.rs; hub/src/import/source_db/stage/sealed_copy.rs; hub/src/import/source_db/physical_delta_compare.rs; hub/src/sync/hub_pack/**; hub/src/storage/db/collection_coverage.rs; hub/src/sync/physical_v3_admission.rs; their tests; hub/macos/TesatlasHubApp/TesatlasHubApp/HubController.swift (the Start preflight only). Not `hub/src/runtime/operator/authority.rs` (another writer has it).

### M08-T20 Design: storage and publication cost with an imported history (packs folder, rotation rewrite, state table)
- Found on the owner's Mac on 17 November 2026: the Hub's data folder is 21 GB, of which the packs folder is 19 GB (2,660 packs) and `hub.sqlite` 2.1 GB (1.2 GB the import's per-row state table, 0.75 GB its duplicate automatic index). Every rotation writes a complete new head and keeps the prior one for 24 hours.
- A design note, no code: what a rotation must rewrite when one drive is added (content-addressed chunks or a delta-only head), how long prior heads are kept, whether the import's per-row state stays in the store after an import and in which form, and what each choice costs the phone app. One page for the lead, with a recommendation and the product-level statement for the owner.
- Also in scope (DEC-210): what still runs before the service's listener opens and what each step's cost is bound to (`.plan/work/M08-T22/notes.md`), and whether any of it should move behind the opening.
- repo: hub
- verify: `Review: the lead rules on the note; the owner hears the product-level outcome`
- files: .plan/work/M08-T20/design.md

### M08-T21 After Try Again the app shows its window, and Try Again does not wait out launchd
- Found by the lab-guest run of 878cd3ca (`.plan/work/M08-T12/guest-proof.md`, Part 4; `.plan/work/P6e-M08-T16/notes.md`): cases F and F2 fail. After a refused hand-over and a successful Try Again the hand-over completes and the app has finished launching, but its window stays off screen until the app is opened a second time. Try Again also took 54 to 55 of its 60 seconds, because `kickstart -k` was held about 51 seconds by launchd.
- After a refused hand-over and a successful Try Again, the window a normal launch shows is on screen and at the front without a second open, for a Hub with a login and for a plain Hub: guest cases F and F2 pass at the final commit, with screenshots.
- Try Again does not wait out launchd's hold: it completes in a few seconds in the guest (time recorded), or the result says why that is not possible.
- Cases A, D and G still pass at the final commit (the same guest run).
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh HubRenameMigrationTests` and `cargo test --locked --lib name_migration` (in the day lane), plus the guest run
- files: hub/macos/TesatlasHubApp/TesatlasHubApp/{AppDelegate.swift,HubRenameMigration.swift,main.swift,HubApplicationActivation.swift}; hub/macos/TesatlasHubApp/TesatlasHubAppTests/HubRenameMigrationTests.swift; hub/src/platform/name_migration/{cli.rs,tests.rs}; hub/src/platform/macos_launch_agent.rs and its tests

### M08-T22 The service opens its listener without a whole-store or whole-pack check
- Found by the lab-guest case H of 17 November 2026 (`.plan/work/M08-T12/guest-proof.md`, Part 4, rows H and H-r; `.plan/work/P6f-M08-T16/notes.md`; DEC-203): on a 2.28 GB store the build of 878cd3ca serves only after 44 to 54 seconds, because every production start of a configured Hub runs `preflight_hub_for_serve` -> `hub_awaits_owner_sign_in` -> `HubStore::catalogue_check` (a full `PRAGMA quick_check` and a SHA-256 of every referenced pack) before the listener opens. One of two cold hand-overs was refused by the 45-second serving check. The build of 172de47 serves at once on the same store. The owner's store also has 19 GB of packs.
- A production start of a configured Hub opens its operator channel and its listener without `quick_check` and without reading any pack: the admission reads a bounded number of rows, whatever the size of the store and the number of packs. A test fails if the admission runs the whole-store check or opens a pack.
- The admission decisions of the take-over stay exactly as reviewed (which Hubs are admitted as `awaiting_sign_in`, which are refused and with which text): every existing test of them passes unchanged, and the result lists the facts the admission now reads.
- The whole-store check still runs where it ran in the build of 172de47: `doctor`, the command-line `preflight`, repair, backup and restore.
- While the service runs its hand-back publication, `serving-check` confirms it (the result says which readiness the service reports then, with path:line; if that state is not accepted, it is fixed and tested).
- Guest case H again, by the lead: the hand-over on the 2.28 GB store reaches the main window with a wide margin.
- repo: hub
- verify: `cargo test --locked --lib macos_launch_agent` and `cargo test --locked --lib preflight` (focused, in the day lane)
- files: hub/src/platform/macos_launch_agent.rs (only `preflight_hub_for_serve`, `hub_awaits_owner_sign_in` and what they call) and its tests; hub/src/storage/db/maintenance.rs if a bounded read is added; hub/src/platform/name_migration/cli.rs only if the serving check must accept another state (coordinate: M08-T21 edits that file)

### M08-T23 Main builds and its tests compile on Linux
- Found on 17 November 2026 by the owner's Codex cloud environment check (DEC-207): on Linux the service does not compile with the default rustix backend (`src/auth/credential_sign_in/custody.rs`, a stat field whose integer type differs by platform), and the library's tests do not compile at all since the upgrade fix landed (the hand-over's `LoadedJob` lived in the macOS-only launch agent module).
- `cargo check --locked --all-targets` and `cargo test --locked --lib egress` pass on Linux at main with no flag, feature or patch of the environment's own (shown by the cloud check), and the Mac's check, the hand-over's and the custody tests, Clippy and the gates still pass.
- repo: hub
- verify: `cargo test --locked --lib name_migration` (Mac, day lane) and the cloud environment check on Linux
- files: hub/src/auth/credential_sign_in/custody.rs; hub/src/platform/name_migration/{hand_over.rs,cli.rs}; hub/src/platform/macos_launch_agent.rs (the moved type only)

### M08-T24 The Mac app's tests make no sound
- Found by the owner on 17 November 2026 (DEC-215): "when you run tests in the hub, i cna hear macos sounds. like you click on stuf what u cant click on. this has been in for a long time." Cause: the app calls `NSSound.beep()` directly at 25 places when it refuses an action, and its tests exercise those refusals on the owner's Mac; lab guests were also started with their audio passed through to the Mac.
- Every refusal sound of the app goes through one function that plays the system sound in the real app and nothing under tests, where it counts the call instead.
- No app source calls `NSSound.beep(` or `NSBeep(` outside that function; a test fails if one does.
- Tests that send real key or mouse events cannot reach AppKit's own "no responder" sound.
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh` for the classes whose files changed (in the day lane)
- files: hub/macos/TesatlasHubApp/TesatlasHubApp/*.swift (only lines that play the sound, and one new helper); hub/macos/TesatlasHubApp/TesatlasHubAppTests/*.swift

### M08-T25 The app's Start runs no whole-store check
- Found by the writer of M08-T19 (DEC-219): the Mac app's Start runs the command-line `preflight` with a 30-second limit, and `preflight` runs `catalogue_check` (a full `quick_check` and a hash of every pack), twice since the take-over line. On the owner's store (2.1 GB, 19 GB of packs) that cannot finish in the limit.
- The `preflight` that the app's Start uses reads the readiness facts only; its answer and its refusals for the states the app shows are unchanged. The whole-store check stays in `doctor`, backup, restore and repair, and the app's diagnostics report still runs `doctor`.
- A test that fails if Start's preflight opens a pack or runs the whole-store check; a guest run of Start on the 2.28 GB store within the limit.
- From DEC-223: Start's `preflight` reads no whole file either (no fingerprint of the database). It answers whether the service would start and collect: every state the app names keeps its answer and words (the clock before 1970 included); whatever stops the service's own start before its listener and can be seen with bounded reads is refused; damage that only a walk over the packs or a read of the history tables finds is not found by Start (it is found by readiness, `doctor`, the diagnostics report and backup). The tests drive the verb's own function and count pack opens and whole-file reads.
- From DEC-228: the promise is narrower than DEC-223's point on start-stopping states: `preflight` refuses an unlistable staging folder or import spool and a clock before 1970; malformed leftovers inside those folders and wrong modes on the data folder, the packs folder or the catalogue file are refused by the service's own start, not by `preflight` (BACKLOG HUB-START-VALIDATION-SHARED).
- repo: hub
- verify: `cargo test --locked --lib preflight` (focused, day lane), plus the guest run
- files: hub/src/application/main/dispatch.rs (the preflight verb); hub/src/platform/macos_launch_agent.rs (`hub_awaits_owner_sign_in` as used by preflight) and tests

### M08-T26 The service runs as a background process (LaunchAgent), measured
- From M08-T19 (DEC-219): the crate forbids unsafe code, so the hand-back thread cannot lower its own priority on macOS. The priority is set where no unsafe code is needed: the generated LaunchAgent declares the service a background process (`ProcessType`, and a `Nice` value if measurement supports one).
- The LaunchAgent the app and the service write carries the setting; an existing installation gets it at the next app start through the existing replace path; a lab-guest run shows that collection timing (polling cadence, the live connection, window expiry) is unchanged within tolerance and that a rotation no longer competes with foreground work.
- repo: hub
- verify: `cargo test --locked --lib macos_launch_agent` and `scripts/test-macos-appkit-focused.sh HubLaunchAgentTests` (day lane), plus the guest measurement
- files: hub/src/platform/macos_launch_agent.rs (plist); hub/macos/TesatlasHubApp/TesatlasHubApp/HubLaunchAgent.swift; their tests

### M08-T27 Two boundary tests for changes made at the review's intake
- From the review of the intake changes (DEC-226, notes N2 and N3): the cap of every hand-back end at the signed expiry has no test for a reboot or another close seen after the expiry (`src/collection/window/controller.rs`); the strict rise that corroborates a gap charge has no test for a battery that returns to exactly its earlier value (`src/runtime/lifecycle/drive_and_charge.rs`).
- One test for each boundary, failing if the boundary moves. No product change.
- repo: hub
- verify: `cargo test --locked --lib collection::window` and `runtime::lifecycle::charge_tests` (day lane)
- files: the two areas' test files only

### M08-T28 The journal test of the app writes no folder on the external drive
- `DevelopmentEventLogTests` keeps what it proves (the journal folder and files stay private at 0700 and 0600, rotation, no secret text, the journalled underlying error) with its scratch on the script's private test volume (`TESATLAS_HUB_TEST_VOLUME`) or the user's temporary folder, in its canonical form. It no longer reads the lab variable.
- No app test creates, lists or removes a path on the external drive: a search of the app's test sources for the lab variable returns nothing.
- The class passes in a run started with the screen locked or in the guest, and a focused run with every class passes (DEC-230).
- repo: hub
- verify: `nice -n 12 scripts/test-macos-appkit-focused.sh DevelopmentEventLogTests` (lane)
- files: `macos/TesatlasHubApp/TesatlasHubAppTests/DevelopmentEventLogTests.swift`

### M08-T29 Storage step 1: a reference census, and reclaiming only what is proven expired or orphaned
- From the design note `.plan/work/M08-T20/design.md` (recommendation 1, option e). A read-only census verb or report first: per class (current heads, retained prior heads, import bases, deltas, prepared maps, orphans) the file count and bytes, and how many bytes no reference, download, recovery path or backup pin needs. It prints counts and sizes only, never a place or a name.
- Then reclamation of exactly those bytes, outside the start, resumable after an interruption. Current heads, a blocked publication's predecessor, live downloads, import bases and backup pins survive; the 24-hour checkpoint behaviour and every pack's bytes are unchanged; no phone change.
- The owner's saving is reported as measured. "Half" is claimed only if the census proves at least 10.5 GB reclaimable.
- repo: hub
- verify: `cargo test --locked --lib catalogue_maintenance` and the new census and reclamation tests by name (lane); the census run on a copy of a store in the lab
- files: `src/storage/db/catalogue_maintenance.rs`, `src/storage/db/geofences_and_terrain.rs`, their tests, one operator verb

### M08-T30 Storage step 2: the import's per-row state without its redundant index and text
- From the design note (recommendation 2, option d). `import_projection_state_rows` keeps every row digest and its source and head binding, loses the redundant UNIQUE constraint and entity text (readers move to ordinals), by a resumable migration that rebuilds the table and compacts the catalogue; old catalogue, replacement and journal are budgeted until the verified cut-over.
- Successor imports, deletion detection and seam decisions give the same answers as before on the same inputs; restore works; the measured catalogue size falls (about 0.75 GB on the owner's figures).
- repo: hub
- verify: `cargo test --locked --lib import_state` and `storage::db` (lane); migration interrupted at each step in a test
- files: `src/storage/db/schema_floor.sql`, `src/storage/db/import_state.rs`, `src/storage/db/migrations.rs`, their tests

### M08-T31 Two byte-integrity debts
- From the design note (recommendation 6) and the backlog entries HUB-UPDATES-LOGICAL-NOOP and HUB-LEGACY-PACK-DIGEST. The updates-only publication answers "unchanged" from logical content with the full source binding, so a change of the SQLite or compression library writes no replacement pack; a legacy catalogued pack is verified against its digest before its bytes are sent, ranges included.
- repo: hub
- verify: `cargo test --locked --lib updates_delivery` and the pack-serving tests by name (lane)
- files: `src/sync/updates_delivery.rs`, `src/api/server.rs`, their tests

### M08-T32 The start says where its time goes; optional work moves behind the listener
- From the design note (recommendation 7 and its table of what precedes the listener). The service logs one line per start phase with its duration (lifetime lock, admission, migrations, recovery sweeps, WAL checkpoint, credential status, bind). A start on an existing data folder records zero directory-creation flushes.
- From the guest run P6j (Part 9 of `.plan/work/M08-T12/guest-proof.md`): before it serves, the service opens about a hundred short-lived catalogue connections, and each one truncates and closes SQLite's shared-memory file (76 to 94% of the main thread's samples; 97 ftruncate calls in one cold Start; no fsync). On a slow or busy disk that took 5 to 18 seconds. The start reuses its connections: the number of catalogue opens before the listener is small and asserted in a test. The readiness answer, which came up to 14.5 seconds after the listener in one run, does not read pack metadata it does not need for its answer.
- The collector's credential status and the publication and import workers start after the listener is bound, with the collector held until its status is known; every admission and recovery refusal keeps its place before the bind. No new whole-store read at start.
- repo: hub
- verify: `cargo test --locked --lib production_start_admission` and `macos_launch_agent` (lane); the phase line read in a guest start
- files: `src/application/main/dispatch.rs`, `src/api/server.rs`, their tests

### M08-T33 Two app tests fail on main in a whole run
- The whole app suite on main's app code (three runs on 18 November, result bundles in `night-20261117/out`, `out-a` and `out-a2`) passes all but two tests, the same two each time: `HubTestScratchTests.testNoTestSourceBuildsAFixtureFromTheRealHomeOrTheRoutedTemporaryDirectory` and `OnboardingWindowControllerTests.testEntryLocalImportUsesLifecycleOwner`.
- For each: the cause, read from the result bundle and the source; then the fix where the fault is (the test source that breaks the scratch rule is corrected, not the guard loosened; the onboarding test or the code it tests is corrected according to which is wrong, with the reason stated). M08-T28's change to `DevelopmentEventLogTests` may already cure the first: check on its branch before changing anything.
- Both tests pass, and a run of every app test class passes, with the owner at the Mac.
- repo: hub
- verify: `nice -n 12 scripts/test-macos-appkit-focused.sh HubTestScratchTests OnboardingWindowControllerTests` (lane), then every class
- files: the two tests' sources and what they point at

### M08-T34 One backup settings test depends on timing and fails when the Mac is busy
- `BackupSettingsTests.testARunLongerThanTheCommandWaitIsShownAsStillRunningNotAFailure` failed in three of nine runs on 18 November, always with another app test job or a pipe-memory load beside it: it saw "unconfirmed" where it expects the finished run.
- The wait that decides the outcome is named. If only the test depends on real time it becomes deterministic without longer sleeps or wider timeouts; if the app can really show "unconfirmed" for a finished run on a busy Mac, that is reported as a product fault before anything changes.
- The test passes ten times in a row under load, and every app test class passes.
- repo: hub
- verify: `nice -n 12 scripts/test-macos-appkit-focused.sh BackupSettingsTests` (lane, owner at the Mac), then every class
- files: `macos/TesatlasHubApp/TesatlasHubAppTests/BackupSettingsTests.swift` and its helpers

### M08-T35 Address lookup off by default everywhere; the onboarding offers to turn it on
- Source builds and the packaged app both start with address lookup off and no provider: nothing leaves the machine until the owner turns it on. The Mac app's onboarding has one step that offers it, names the provider and says that positions are sent to it; the owner's answer is written to the configuration. Settings can change it later.
- The zoom sent matches the privacy notice, or the lead's draft of the notice change says the real figure. `docs/guides/configuration.md` states the default. The notice itself (`docs/legal/privacy.md`) is not edited: the change is drafted in the notes for the owner.
- repo: hub
- verify: the geocoder and configuration tests by name, the onboarding app classes (lane, owner at the Mac), the four gates
- files: `src/runtime/config.rs`, `src/geo/geocoder/request.rs`, the onboarding controller and its tests, `docs/guides/configuration.md`

### M08-T36 The Mac app shows no vehicle actions
- No vehicle action (Wake, Flash Lights, Honk Horn or any other) is reachable in the Mac app's windows, menus or shortcuts. The code that calls the service stays for later use, unused by the views. No other control changes.
- repo: hub
- verify: the vehicle view and controller app classes (lane, owner at the Mac); a test asserts no action is offered
- files: `macos/TesatlasHubApp/TesatlasHubApp/HubVehicleViews.swift` and the places that list the actions, their tests

### M08-T37 The command line sends Legacy vehicle actions with a confirm inside an open window
- `tesatlas-hub control <action> --confirm` sends the action through the Legacy owner route when a collection window is open, and refuses with a contracted line otherwise (no window, Fleet route, unknown action, no confirm). Every send is written to the outbound audit as an explicit vehicle command. The Mac app does not call it (M08-T36). Fleet stays polling only and refuses as today.
- Tests use fake endpoints only: no request reaches Tesla from any test. The first live command to the owner's car waits for his word at the time.
- repo: hub
- verify: the action and admission tests by name, `cargo test --locked --test cli_admission`, Clippy, the four gates; Codex review (Tier A)
- files: `src/collection/collector/fleet_setup.rs` (the refusal), `src/application/main/control.rs`, `src/api/owner_api.rs`, their tests, `docs/guides/` for the verb

### M08-T38 Review finding #19: stream frames survive a crash without a full sync per frame
- The gap #19 found is closed (read `.plan/work/ASTRA-INTAKE/b1/part-15.md`), without an `F_FULLFSYNC` on every stream-frame commit and without reversing C5-R3-03 / R3C-02; `src/storage/db/tests/r3_fix_round.rs` passes. The notes state the bound on what a crash can still lose, in seconds of stream.
- repo: hub
- verify: the stream storage tests by name, the reader's proof test, the four gates
- files: from the reader's notes

### M08-T39 Review finding #39: the restart gap never tombstones real Hub rows
- The restart gap #39 adds starts at the last row the Hub really holds, not at the 5 s watermark, so the next import's seam never tombstones a Hub position collected between the last tick and the stop (read `.plan/work/ASTRA-INTAKE/b1/part-03.md` item 3). A test shows a row in that interval survives the next import.
- repo: hub
- verify: the window and seam tests by name, the reader's proof test, the four gates
- files: `src/collection/window.rs`, the window controller, `src/import/source_db/seam.rs` tests

### M08-T40 Review finding #44: a fine-to-coarse odometer fall loses no distance on mixed drives
- An untrusted odometer reading is still refused where #44 showed it, and a fall that comes only from a change of resolution between poll and stream readings is not treated as untrusted: a mixed poll and stream drive keeps its distance. Tests for both.
- repo: hub
- verify: the odometer and drive tests by name, the reader's proof test, the four gates
- files: from `.plan/work/ASTRA-INTAKE/b1/part-07.md`

### M08-T41 The import's final report shows the checked range and per-route counts
- The final import report (command line and the Mac app's last import step) shows the source time range checked and, per phone route, the counts packed, kept and withheld. Never places, names or addresses.
- repo: hub
- verify: the import report tests by name, the import app classes (lane, owner at the Mac)
- files: the import run's report, the app's import summary view, their tests

