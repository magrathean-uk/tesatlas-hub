# Current app branch audit

> **HISTORICAL AUDIT.** Resolved 2026-08-14 by a clean fast-forward of the
> accepted App lineage to local `main` at `a00c751e`. Do not resume the feature
> branch workflow. See [current programme plan](../docs/development/MASTER_PLAN.md).

## Decision

Preserve the current clean branch. Do not reimplement it blindly. Do not call
its roadmap-looking code accepted product work either.

`repair/22-item-regressions` is clean at
`d6c863d7f907f83caf6401ffe573da14ee6987d7` and is an ancestor of current app
tip `7cc0dfc1412c32a521bb9bab175d968f1ee8b61e`. The current feature range from
the dirty-source checkpoint is five commits across 17 paths. Its main feature
commit is `6c6d913bb1eca738c0c8766a7bc88a1f70e5af0a`.

`./Scripts/run-lightweight-tests.sh` passed at the current tip. That proves the
named local/static suite only; it does not prove app truth, privacy, PDF output,
Shortcuts behavior, simulator, device, archive, or release readiness.

The first iOS 27 `xcodebuild test` proof fails at this exact base before a test
executes: `SettingsViewModel.swift` opens an extension after the class without
closing that class. M0.6 owns the one-line syntax repair separately. This is a
base defect, not an M1 candidate defect.

## Reuse audit

| Area | Existing evidence | Decision |
|---|---|---|
| Frozen facts | Existing Rust `ExportSnapshot` does use one online SQLite backup, but the app has no `InsightSnapshotReceiptV1` / typed intelligence fact bundle. | Reuse its backup lifecycle only. M1a adds the restricted receipt and typed snapshot inputs. |
| Nullable telemetry | Rust position read now yields nullable values, but Swift transport and `Position` still declare `power: Int?` while Rust emits a nullable floating value. | Not accepted. M1b repairs type-preserving transport and explicit value-presence/gap behavior. |
| Private vault | `PrivateVaultManager` has a device-only Keychain key and AES-GCM. It has no AAD, feature envelope/version, key rotation, protected Application Support policy, backup exclusion, or error/tamper contract. | Do not reuse as the M1c contract unchanged. Replace or narrow behind a tested feature vault seam. |
| Saved places / Habits | `ChargingHabitsStore` encrypts one Documents blob and cap-checks five places, but persists raw models together, swallows persistence failures, and binds overrides only to source/vehicle/charge ID. | Not accepted. M4 must use source/vehicle-scoped encrypted records, atomic cap, exact charge identity, candidate/position binding, and Rust frozen-snapshot aggregation. |
| Rewind / Shortcuts | Five suggested App Shortcuts are registered, but `PeriodRewindIntent` returns a static sentence and `PlaceHabitsIntent` reads hard-coded `"local"` / vehicle `1`. | Keep the count/registration shell only. M6 replaces data access with deterministic receipt-backed local Intents. |
| Journey Albums | Renderer creates local vector PDF bytes, but draws a synthetic curve, always writes `draft.title`, uses wall-clock revision time, and has no frozen render model/revision vault or binary redaction proof. | Exploratory seam only. M7 must build the real immutable, redacted PDF pipeline. |

## Consequence

```mermaid
flowchart LR
    WIP["Current feature code"] --> Audit["Keep / inspect"]
    Audit --> Backup["Reuse proven export backup"]
    Audit --> Replace["Replace unproven fact, vault, privacy, Intent, PDF paths"]
    Backup --> M1["M1 typed snapshot truth"]
    Replace --> M1
```

Start M0.6 from current tip `7cc0dfc`, then M1a recovery from that accepted
integration tip with literal narrow ownership. Neither card may silently bless
or delete inherited work. Later cards either integrate a proved seam or replace
the relevant inherited path under their own acceptance tests.

## Merge impact

A new isolated M1a worktree from `7cc0dfc` is mergeable back into this feature
branch: the base is clean and it contains the full `repair/22` lineage. Do not
start new work from `5c654ddd` or stale `main`; that would replay the five
current commits and invite needless conflicts.

The later feature-to-`main` merge still carries the existing 17-path range.
Highest conflict risk is the already-touched Rust position reader, LocalMirror
Swift transport/models, Intents, Settings, and onboarding. Keep later cards
literal and serial through those paths. Hub is not in the range and must stay
out of every merge.
