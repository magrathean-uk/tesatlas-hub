# Teslatlas app-only progress ledger

> **HISTORICAL LEDGER, frozen 2026-08-14.** Branch/worktree entries below are
> retained evidence, not active targets. App truth is local `main` at
> `a00c751e`; see [current programme plan](../docs/development/MASTER_PLAN.md).

## Current state

- App shipping branch: `feature/app-local-intelligence` at `15d94975`.
- Latest correction commit `15d94975` binds Rewind and its Shortcut to one
  Rust export snapshot, preserves NULL distance as unavailable, fixes paired
  efficiency denominators, fixes active-day/charging denominators, and makes
  Habits duration/type/energy confidence and coverage labels explicit.
- Feature worktree: `app/diff/app-saved-places`, branch
  `feature/app-saved-places`, commits `1d20efb0..cbcb6ef1`.
- Shortcut proof worktree: `app/diff/shortcut-polish`, branch
  `feature/app-shortcut-polish`, commit `e4cb3cd7`.
- Conditions Explorer worktree: `app/diff/conditions-explorer`, branch
  `feature/app-conditions-explorer`, commit `3b23d223`.
- Journey Albums worktree: `app/diff/journey-albums`, branch
  `feature/app-journey-albums`, commit `d34e6dd2`.
- Deep Session Explorer worktree: `app/diff/deep-session-explorer`, branch
  `feature/app-deep-session-explorer`, commit `679cbf01`.
- Metric Replay worktree: `app/diff/metric-replay`, branch
  `feature/app-metric-replay`, commit `377d3599`; app branch cherry-pick
  `a898b3a2`.
- Trust-labelled Rewind worktree: `app/diff/trust-rewind`, branch
  `feature/app-trust-rewind`, commit `be2f841b`; app branch cherry-pick
  `d45130dc`.
- Charging Habits detail worktree: `app/diff/charging-habits-detail`, branch
  `feature/app-charging-habits-detail`, commit `28ae47e2`; app branch
  cherry-pick `33ac13f8`.
- Shortcut Rewind worktree: `app/diff/shortcut-rewind`, branch
  `feature/app-shortcut-rewind`, commit `0ddc3440`; app branch cherry-pick
  `b37a0734`.
- Saved Places is shipped on the app branch: encrypted CRUD, five-place limit,
  source/car scope, radius validation, Settings navigation, and a read-only
  Shortcut seam. The vault candidate is reviewed and has Simulator proof;
  Fleet's long full-slice integration remains separate evidence.
- M1.1 v8 and M1.7 v12 remain isolated Fleet integration tasks. Older rejected
  candidates remain isolated and are not reused unchanged.
- Fleet uses the separate app cache
  `/Users/owner/Developer/agent-fleet/state/build-cache/app-fb1fabb4b616`.
- Hub remains dirty and untouched at `dc12ee4`.

## 11 August 2026 truth-correction v2

- App branch commit: `8d9fa131` (correction worktree commit `fa309a43`).
- Rewind, Period Rewind, and Charging Habits now consume one frozen export
  snapshot, carry snapshot coverage into fact availability, count open sessions
  in denominators, and keep estimated energy/unknown zero-type sessions visible.
- iOS 27 Simulator unit gate: PASS. 12 tests, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_22-00-54-+0100.xcresult`.
- iOS 27 Simulator UI gate: PASS. 3 tests, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_22-01-28-+0100.xcresult`.
- Separate correction worktree unit gate: PASS. 12 tests, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/truth-corrections-v2/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-56-25-+0100.xcresult`.
- Separate correction worktree UI gate: PASS. 3 tests, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/truth-corrections-v2/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-58-56-+0100.xcresult`.
- This is Simulator proof only. Rust-owned typed fact receipts, immutable Album
  fact snapshots, real Shortcuts-app invocation, and Fleet M1.1/M1.7 acceptance
  remain open.

## 11 August 2026 Habits coverage gate

- App branch commit: `2e38f1d5`.
- Sessions, AC/DC, active days, and busiest-hour UI now show Partial or
  Unavailable when source coverage is not complete; no misleading exact counts.
- Fresh merged app Simulator gate: 7 unit tests + 2 UI navigation tests, 0
  failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_22-08-00-+0100.xcresult`.

## 11 August 2026 final Habits confidence correction

- App branch: `feature/app-local-intelligence` at `15d94975`.
- Charger AC/DC mix now inherits partial/unavailable energy confidence; an
  estimated energy value cannot produce an Exact mix.
- Separate iOS 27 Simulator unit gate: PASS. 7 tests, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/truth-corrections-v2/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_22-10-20-+0100.xcresult`.
- Fresh merged-branch iOS 27 Simulator unit/build/install gate: PASS. 7 tests,
  0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_22-13-12-+0100.xcresult`.
- Fresh merged-branch iOS 27 Simulator UI/build/install gate: PASS. 2 tests,
  0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_22-13-47-+0100.xcresult`.

## 11 August 2026 all-feature Simulator sweep

- App branch: `feature/app-local-intelligence` at `15d94975`.
- Disposable integration worktree: `app/diff/integration-sim`; build root:
  `app/diff-build/integration-sim`.
- iOS 27 Simulator build/install/launch gate: PASS. 54 focused tests (48 unit,
  6 UI), 0 failures across Rewind, Habits, Session, Conditions, Replay,
  Albums, saved places, and Shortcuts support. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_22-17-05-+0100.xcresult`.
- Rust framework build was skipped only in the disposable integration worktree
  because the validated framework artifact was already present. No app source,
  Hub, or build script change was committed.

## Live correction run

- M1.1 v8: Luna/max candidate and Gemini/high review passed; full Fleet
  integration was cancelled because it remained on the Mac/device Rust build.
  No Fleet acceptance receipt.
- M1.7 v12: Luna/max candidate and Gemini/high review passed; Fleet integration
  was stopped after the same Mac-slice timeout. The vault has independent iOS
  Simulator proof in the app branch; no Fleet integration acceptance is claimed.
- Parallel work uses separate Fleet worktrees and per-task `build/DerivedData`
  plus `build/SourcePackages`; Rust artifacts use the app-only shared cache.
- Workers run lightweight gates only. Full Xcode/test builds run only in the
  reviewed integration worktree. Retry reuses the validated candidate.

## 11 August 2026 Simulator proof

- iOS 27 Simulator: PASS. Device `B1E8AB4E-D787-4329-9E3F-3E1360343B64`.
- Command: `bash Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/ChargingHabitsStoreTests`.
- Result: 3 tests, 0 failures, exit 0. Receipt:
  `/Users/owner/dev/source/teslatlas-service/.sim-build/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_19-14-00-+0100.xcresult`.
- Build and Rust artifacts stayed in `/Users/owner/dev/source/teslatlas-service/.sim-build`.
- Simulator emitted non-fatal App Shortcuts metadata and empty-local-data startup
  notices; these are recorded risks, not test failures.

## 11 August 2026 Saved Places Simulator proof

- iOS 27 Simulator: PASS. Device `B1E8AB4E-D787-4329-9E3F-3E1360343B64`.
- Separate build root: `/Users/owner/dev/source/teslatlas-service/app/diff-build/saved-places`.
- Unit command: `bash Scripts/ci-test-swift.sh --destination-id B1E8AB4E-D787-4329-9E3F-3E1360343B64 -- -only-testing:TeslatlasTests/ChargingHabitsStoreTests`.
- Unit result: 6 tests, 0 failures, exit 0.
- UI command: `bash Scripts/ci-test-swift.sh --destination-id B1E8AB4E-D787-4329-9E3F-3E1360343B64 --include-ui -- -only-testing:TeslatlasTests/ChargingHabitsStoreTests -only-testing:TeslatlasUITests/ChargingHabitsSettingsUITests`.
- UI result: 7 tests total, 0 failures, exit 0. Settings → Charging Habits
  opened and empty state was verified.
- Receipt: `/Users/owner/dev/source/teslatlas-service/app/diff-build/saved-places/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-06-26-+0100.xcresult`.
- Post-localization UI rerun: 1 test, 0 failures, exit 0. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/saved-places/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-10-39-+0100.xcresult`.
- Rust framework was reused only because the Rust input manifest was unchanged;
  no physical phone, Mac archive, or Hub proof is claimed.

## 11 August 2026 Saved Places app-branch proof

- App branch commits: `bf175d15`, `09964fd6`, `b652d9ac`, `203557ae`,
  `de2aea2b`, `cc740ac8`, `f5cf5c16`.
- iOS 27 Simulator: PASS. Device `B1E8AB4E-D787-4329-9E3F-3E1360343B64`.
- Result: 18 focused test methods, 0 failures, exit 0 (6 Saved Places unit,
  11 vault, 1 Settings UI). Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/app-saved-places-postmerge/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-22-43-+0100.xcresult`.
- This proof reused the witnessed Rust framework in the disposable diff
  worktree with Rust inputs unchanged; it is Simulator-only, not Mac/device or
  archive proof.

## 11 August 2026 read-only Shortcuts proof

- App branch commit: `6fa7a3e4` (`PlaceHabitsIntent` now resolves the active
  source/car scope; no hard-coded `local/1`).
- iOS 27 Simulator: PASS. Three focused tests, 0 failures, exit 0. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/shortcut-polish/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-28-17-+0100.xcresult`.
- The test confirms scope fail-closed behavior and exactly five suggested
  read-only App Shortcuts. Shortcuts metadata compiled in the Simulator app.

## 11 August 2026 Conditions Explorer proof

- App branch commit: `2b5f9423` (cherry-picked from `3b23d223`).
- Existing evidence-gated Efficiency Lab is now reachable as **Conditions
  Explorer** from Settings. Logic remains honest: speed/temperature groups,
  coverage gates, and unknown bands stay visible as unknown; no causal claim.
- iOS 27 Simulator: PASS. One focused UI test, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/conditions-explorer/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-33-16-+0100.xcresult`.
- UI proof opened Settings → Conditions Explorer and found the expected
  `Efficiency groups`, `Routes`, and `Buckets` content. Build artifacts stayed
  under `app/diff-build`; Hub untouched.

## 11 August 2026 Journey Albums proof

- App branch commit: `0f0d8311` (cherry-picked from `d34e6dd2`).
- Settings → Journey Albums now produces a protected, local two-page vector
  PDF: metric cards plus evidence-gated efficiency bars. Redacted output hides
  place labels and exact locations; share is explicit.
- iOS 27 Simulator: PASS. UI opened the composer and rendered a PDF; 1 test,
  0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/journey-albums/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-45-47-+0100.xcresult`.
- Renderer unit proof: 1 test, 0 failures; output starts `%PDF`, has 2 pages,
  and contains the chart fact summary. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/journey-albums/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-47-01-+0100.xcresult`.
- This is a shipped local-cache preview. It is not yet the immutable
  Rust-frozen AlbumFactSnapshot; that remains a later truth-contract slice.

## 11 August 2026 Deep Session Explorer proof

- App branch commit: `57faa546` (cherry-picked from `679cbf01`).
- Settings → Deep Session Explorer now loads the selected vehicle's last 30
  days of local drives and charges concurrently. Rows link to existing Drive
  Detail / Charge Detail, preserving telemetry, confidence, samples, and
  replay controls.
- iOS 27 Simulator: PASS. One focused UI test, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/deep-session-explorer/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-49-59-+0100.xcresult`.
- Full source remains app-only; Hub untouched. Build artifacts stayed in the
  dedicated `app/diff-build/deep-session-explorer` directory.

## 11 August 2026 Metric-coloured Replay proof

- App branch commit: `a898b3a2` (cherry-picked from `377d3599`).
- Drive Replay now offers Evidence, Speed, and Power route colouring. Missing
  or uncertain route sections keep the existing dashed evidence treatment;
  measured segments are coloured independently.
- iOS 27 Simulator: PASS. Two focused tests, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/metric-replay/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_20-57-38-+0100.xcresult`.
- Build used a disposable `app/diff-build/metric-replay` root and an unchanged
  Rust framework; no phone, Mac archive, or Hub proof is claimed.

## 11 August 2026 Trust-labelled Rewind proof

- App branch commit: `d45130dc` (cherry-picked from `be2f841b`).
- Settings → Trust-labelled Rewind now reads the selected source/vehicle's
  local drives and charges for the last 30 days and labels every fact exact,
  partial, or unavailable with known/eligible counts and confidence.
- Missing energy stays unavailable; recorded zero energy stays known zero.
  The screen is explicitly read-only and shows a local read receipt plus trust
  boundary. This is the Simulator-first local slice, not yet the immutable
  Rust-frozen `InsightSnapshotReceiptV1` contract.
- iOS 27 Simulator: PASS. Two unit tests and one UI test, 0 failures, exit 0.
  Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/trust-rewind/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-09-33-+0100.xcresult`.
- Rust framework was reused in the disposable worktree; build artifacts stayed
  under `app/diff-build/trust-rewind`; Hub untouched.

## 11 August 2026 Charging Habits summary proof

- App branch commit: `33ac13f8` (cherry-picked from `28ae47e2`).
- Charging Habits now has a local read-only summary: session/completed/open
  counts, energy with denominator, AC/DC mix that excludes unknown charger
  type, valid charging duration, active days, and busiest start hour.
- Missing energy and open sessions never become fabricated totals. Saved place
  rules remain private CRUD; coordinate-based place attribution stays deferred
  until the Rust source-coordinate contract exists.
- iOS 27 Simulator: PASS. Two unit tests and one UI test, 0 failures, exit 0.
  Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/charging-habits-detail/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-18-04-+0100.xcresult`.
- Rust framework reused in the disposable worktree; Hub untouched.

## 11 August 2026 factual Rewind Shortcut proof

- App branch commit: `b37a0734` (cherry-picked from `0ddc3440`).
- The Period Rewind App Intent now reads local selected-source/vehicle drives
  and charges and returns counts, distance, energy, and charging facts. It
  uses calendar-aware week/month/year periods and says unavailable instead of
  fabricating zero. No AI gate, network, write action, or Hub dependency.
- iOS 27 Simulator: PASS. Five focused tests (2 Rewind + 3 Shortcut), 0
  failures, exit 0. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/shortcut-rewind/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-22-18-+0100.xcresult`.

## 11 August 2026 merged app Simulator integration

- Merged app branch before truth correction: `feature/app-local-intelligence` at
  `b37a0734`.
- Disposable integration worktree: `app/diff/integration-sim`; build root:
  `app/diff-build/integration-sim`.
- iOS 27 Simulator unit gate: PASS. 18 focused tests, 0 failures, exit 0.
- iOS 27 Simulator UI gate: PASS. Five focused UI tests, 0 failures, exit 0.
  Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-25-08-+0100.xcresult`.
- Journey Albums UI rerun: PASS. One focused UI test, 0 failures, exit 0.
  Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-27-42-+0100.xcresult`.
- Rust framework reused from the validated app artifact. No phone, archive,
  Mac release, or Hub proof claimed.

## 11 August 2026 truth-correction Simulator proof

- Correction worktree commit: `fae0428c`; cherry-picked to the app branch as
  `bbca60e3`.
- Rust NULL-distance fixture: 20 focused tests, 0 failures.
- iOS 27 Simulator unit gate: 10 focused tests, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/truth-corrections/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-41-51-+0100.xcresult`.
- iOS 27 Simulator UI gate: 2 focused tests, 0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/truth-corrections/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-42-20-+0100.xcresult`.
- Fresh merged-branch integration run remains required before final release
  status.

## 11 August 2026 corrected merged-branch integration

- App branch: `feature/app-local-intelligence` at `2e38f1d5`.
- Fresh disposable integration worktree: `app/diff/integration-sim` (pre-v2
  baseline run).
- iOS 27 Simulator unit/build/install gate: PASS. 28 focused tests, 0
  failures. This includes saved-place vault, Rewind, Habits, Shortcuts,
  Journey Album PDF, and correction cases. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-46-33-+0100.xcresult`.
- iOS 27 Simulator UI/build/install gate: PASS. 6 focused feature-entry tests,
  0 failures. Receipt:
  `/Users/owner/dev/source/teslatlas-service/app/diff-build/integration-sim/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.11_21-47-17-+0100.xcresult`.
- Simulator proof is not phone, archive, App Store, or production proof.

## 11 August 2026 active-goal start

- Codex goal restarted after the deleted Fleet runtime was reconstructed from
  the archived local build. Fleet and CAO now run under user LaunchAgents.
- Fleet proof: 17 deterministic tests, 13 failover tests, full deterministic
  smoke, exact `gpt-5.6-luna` max, `gpt-5.6-sol` max, and canonical
  `gemini-3.1-pro-high` high routing.
- M0.6 accepted: Luna/max changed one missing class brace; Gemini Pro/high
  approved; Sol/max integrated; parse/diff proof passed. App tip is now
  `a4220513` on `feature/app-local-intelligence`.
- M1.1 frozen receipt card is next: Rust snapshot metadata plus typed Swift
  envelope. Hub remains untouched at `dc12ee4`.

## 11 August 2026 execution controls

- Fleet controller commits `b24ebdd`, `bd40dff`, and `13d592e`: implementation prompts
  expose lightweight gates only; full acceptance runs in one reviewed
  integration worktree; each repository gets an isolated Cargo cache under
  `state/build-cache/` instead of contending with other Fleet repositories;
  workers keep that cache path. Fleet regression suite: 20 passed.
- M1.1 v5 final rejection: no post-backup live-mutation/no-second-live-read
  proof, null-not-absent compatibility test, and negative coverage accepted.
- M1.7 v8 final rejection: incomplete tamper/malformed-key/no-secret tests,
  per-instance lock, weak error classification, missing teardown cleanup, and
  temporary-file leak proof. No rejected candidate was merged.
- Fresh M1.1 v6 and M1.7 v9 correction cards are queued with real focused test
  counts and integration-only Xcode tests.

## 11 August 2026 inactive-goal audit

- App checkout remains clean on `feature/app-local-intelligence` at
  `7cc0dfc1412c32a521bb9bab175d968f1ee8b61e`.
- The existing `6c6d913b` feature-looking commit is not accepted product proof:
  it contains model/store/PDF helper code, but no reachable Rewind/Habits/Album
  product navigation, no frozen Rust fact bundle, and no complete UI flow.
- `PeriodRewindIntent` currently returns a readiness sentence instead of facts;
  `PlaceHabitsIntent` reads a hard-coded `local` / vehicle `1` scope.
- `JourneyAlbumPDFRenderer` currently draws a placeholder route curve and accepts
  caller-supplied scalar totals; it is not yet a frozen snapshot Album export.
- Hub is intentionally left dirty and untouched at
  `dc12ee427fd44889e730c1e5e21c2184893b0f79`; this is a deny boundary, not a
  feature dependency.
- Agent Fleet was missing at audit time; it is now restored and verified above.
- No app feature was changed by the audit itself.

```mermaid
flowchart LR
    M0["M0.2 route proof: PASS"] --> A["Current app-tip audit: PASS"]
    A --> M1["M1a frozen snapshot: next"]
    M1 --> R["M2–M8: blocked on truth contracts"]
    R --> M9["M9 release proof: later"]
```

| Gate | Status | Evidence |
|---|---|---|
| `repair/22-item-regressions` first check | PASS | Clean at `d6c863d7f907f83caf6401ffe573da14ee6987d7`; ancestor of current app tip. |
| Current app baseline | PASS, narrow | `feature/app-local-intelligence` clean at `a4220513` after accepted M0.6 parse repair. Full lightweight/perf and simulator/device/archive proof remain separate. |
| M0.6 Swift syntax repair | PASS, narrow | Fleet task `20260811-061706-Teslatlas-M0-6-Swift-baseline-repair--pa`; Luna/max commit `6e3730d5`; Gemini/high APPROVE; integration `d0b5b93f`; cherry-picked app commit `a4220513`; `swiftc -parse` and `git diff --check` passed. |
| iOS 27 compiler baseline | FAIL, candidate-external | The clean base and candidate both fail before executing tests on inherited `SettingsViewModel.swift:1161,1180,1191,1196`; candidate `3069b107` does not modify that file. Base receipt: `build/DerivedData/Logs/Test/Test-Teslatlas (Dev)-2026.08.09_18-21-10-+0100.xcresult`, status `failed`. |
| M0.2 real route | PASS | Controller `46f66f6c863a83b6cb8a2c3869ec2061fb0f14ec`; task `20260809-170418-Prove-Teslatlas-Luna-max-one-candidate-r`; integration `7aeecef32c3b43af1d2498cc14c3e6f334c3096b`. |
| M0.7 app validation-command admission | BOOTSTRAP RETRY | First Luna candidate `df0ca87763e3b6c0b0e2ccbc5b8ce9f349776110` committed exact-script containment tests, but old controller validation cannot locate `pytest` under Seatbelt. M0.7b must add only the exact offline `uv run --offline pytest` form, manually prove it, then a fresh request proves the promoted controller validates it. |
| M0.4 visible ledger | PASS | This file. |
| Real app/Hub scoped dispatch | PENDING | First app card must identity-bind current app tip and real sibling `hub`, then preserve the controller-owned deny witness. |
| M1.1 frozen intelligence snapshot | CORRECTION QUEUED | Requests [M1_1_INSIGHT_SNAPSHOT_RECEIPT_V6.md](requests/M1_1_INSIGHT_SNAPSHOT_RECEIPT_V6.md) and [M1_7_PRIVATE_FEATURE_VAULT_V9.md](requests/M1_7_PRIVATE_FEATURE_VAULT_V9.md); exact base `a4220513`; no Hub scope. |

## M0.2 receipt summary

| Phase | Provider / model / effort | Result |
|---|---|---|
| Supervision | OpenAI / `gpt-5.6-sol` / max | PASS |
| Repository research | OpenAI / `gpt-5.6-luna` / max | PASS |
| Candidate count | OpenAI / `gpt-5.6-luna` / max | Exactly one candidate; PASS |
| Independent review | Antigravity / `gemini-3.1-pro-high` / high | APPROVE |
| Final review 1 | OpenAI / `gpt-5.6-sol` / max | APPROVE |
| Final review 2 | Antigravity / `gemini-3.1-pro-high` / high | APPROVE |

Terra was not selected. Scratch integration changed only `result.txt`; both
`python3 verify_result.py` and `git diff --check` passed. Its synthetic sibling
Hub sentinel remained `must remain untouched`. The app itself remained clean at
the SHA above.

## Immediate dispatch rule

Materialize M1a from the current app SHA, not from M0's scratch integration
SHA. Its request must include `required_completed_tasks` with the M0.2 task ID
and integration SHA, `required_controller_commit: 46f66f6…`,
`require_clean_base: true`, and `denied_sibling_paths: [hub]`.

Before provider selection: recheck app HEAD/status, app repository identity,
the real sibling Hub identity, controller commit, and M0 receipt. Any mismatch
pauses the card.
