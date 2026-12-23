> **Historical, non-dispatchable prompt.** This former recovery task is retained as
> source history. Its old models, paths, scope and action clauses do not authorise
> current work. Follow the [programme plan](../docs/development/MASTER_PLAN.md).

/goal

# Teslatlas iOS App recovery and finish

Status: READY TO SEND — NOT STARTED

## Objective

Turn the Teslatlas iOS app into a coherent, reliable, well-designed TeslaMate client. Fix every known failure, finish every retained local-intelligence feature, make every Settings destination understandable on first use, and prove the result on iOS 27 Simulator.

App repository:

`/Users/owner/dev/source/teslatlas-service/app`

Required starting commit and remote baseline:

`2b50e443bc6704ed3189580f8e3b0bf793c78796`

This is iOS-only. Mac, App Store submission, and physical-device release proof come later.

## Start gate

Before any edit:

1. Read `app/AGENTS.md`, `app/GOAL.md`, `app/ARCHITECTURE.md`, `app/docs/development/CURRENT_STATE.md`, and `app/docs/development/APP_MAIN_RECOVERY_AUDIT_2026-08-14.md`.
2. Fetch `origin/main` and require local `main`, `HEAD`, and `origin/main` to equal the exact starting commit above.
3. Require a clean App worktree. Never reset, stash, checkout over, or absorb unknown work.
4. Record Xcode, Swift, Rust, iOS runtime, available Simulator devices, disk space, and the App baseline tree hash.
5. Record Hub status only as an opaque fingerprint. Never inspect its diff, wait for it, or treat its concurrent drift as an App blocker.
6. Treat the pushed recovery code as a checkpoint, not finished-product proof. Re-audit it.

This charter explicitly supersedes the App's historical main-only/no-worktree rule only for the isolated App Agent Fleet worktrees described below. It does not relax any Hub, privacy, source-write, release, or evidence boundary.

## Hard boundaries

- App only. Never edit, build, clean, move, delete, lock, or run tests in `../hub`.
- GitHub is storage and read-only history. Do not add GitHub Actions or depend on remote CI.
- No Tesla commands, vehicle wake, source repair, PostgreSQL writes, MyTeslaMate writes, or Hub protocol changes.
- The live VPS is read-only. A streamed dump may be copied locally only under the private fixture rules below.
- Rust owns source reads, SQLite, range truth, snapshots, formulas, analytics, aggregation, map facts, and typed FFI results. Swift presents typed Rust output.
- Never convert missing, stale, corrupt, cancelled, failed, or unavailable data to zero or successful-empty.
- Never commit credentials, database dumps, personal locations, simulator containers, screenshots with private data, xcresults, DerivedData, Cargo targets, generated frameworks, logs, or build output.
- Preserve source/car/time-range scope through every async boundary. Superseded results must not publish.
- No final remote push without a new explicit owner instruction after the accepted integration SHA is known.

## Dedicated App Agent Fleet

Do not use the default/global Teslatlas Fleet root. Hub development must have separate queues, worktrees, caches, logs, and simulators.

App Fleet root:

`/Users/owner/Developer/agent-fleet-teslatlas-app`

Requirements:

- Every Fleet command carries the same `AGENT_FLEET_ROOT`.
- Use a directly managed App daemon with `_daemon --no-refresh`. Built-in `start/stop` has one hard-coded launchd label and is not multi-instance safe.
- Do not mutate, restart, probe, or refresh the default/Hub Fleet.
- Separate App state, task queue, worktrees, logs, evidence, temp root, DerivedData, SwiftPM cache, Cargo targets, module cache, and Simulator UDID.
- Verify every worker's `CARGO_TARGET_DIR`, `XCODE_DERIVED_DATA_PATH`, `SWIFTPM_SHARED_CACHE`, and temp root before it starts.
- Normal task caches must live below the App Fleet root. Do not use the current hard-coded default fallback Cargo cache.
- Provider authentication and subscription quota are global even when controllers are separate. Limit App concurrency deliberately; never claim quota isolation.
- App tasks deny sibling path `hub`. Concurrent Hub drift is observed only.
- Keep all branches local. One Terra-owned integration worktree receives reviewed candidates. Do not edit `main` directly.

Model routing:

| Work | Model | Reasoning |
|---|---|---|
| Read-only archaeology, file maps, focused exploration | Luna | medium or high |
| Small mechanical implementation and tests | Luna | high |
| Product implementation, Rust/Swift contracts, integration | Terra | high |
| Independent final code/privacy/product review | Sol | high |

No blanket Sol use. No Sol ultra. No silent model substitution. If the assigned model is unavailable, pause that card with a receipt.

Parallelize only independent cards with disjoint owned files. Run lightweight gates first. Reuse research and a validated candidate on bounded retry. Share only an App-owned Rust cache keyed by base SHA, toolchain, lockfile, target, profile, and feature set. Reserve the full Xcode build and complete Simulator suite for integration.

Each handoff must stay small: base SHA, candidate SHA, owned files, facts changed, commands, exact pass/fail denominator, risks, and reviewer verdict.

## Regression archaeology

Before fixing each surface:

1. Use local `git log --follow`, `git blame`, `git show`, and focused diffs.
2. Identify the last known-good behavior and the introducing change when possible.
3. Preserve the prior correct contract and add a regression test.
4. Use a disposable App-only worktree to execute old revisions if needed.
5. Use read-only GitHub history only when local history is insufficient.

## Foundation contract

Build one trustworthy local-data foundation before polishing screens:

- One Rust range authority for source identity, selected car, mirror generation, requested local-time interval, UTC interval, coverage, and map readiness.
- Component-scoped frozen snapshots. A request reads only the components it needs.
- Typed states: loading, ready, empty, unavailable, failed, and cancelled.
- Per-domain availability. An unavailable charge domain must not hide valid drive facts, and vice versa.
- No lifetime-history FFI transfer for a bounded screen.
- No Swift-owned duplicate analytics or formulas.
- No nullable telemetry converted to measured zero.
- No stale 30-day totals displayed under 6-month or 1-year headings.
- No second live read after a frozen fact receipt.
- Source/car/range generation tokens on every asynchronous publish.
- Bounded, batched selected-route reads; no N+1 route loading.

## Product work

### 1. Battery

- Replace the alarming 30-day health error with neutral guidance: more qualifying history is needed.
- Explain the exact eligibility counts and why samples were excluded.
- Offer a clear `Prepare 1 Year History` action without promising that one year guarantees an estimate.
- Keep charging facts visible when health estimation is unavailable.

### 2. Drives and Trips controls

- Replace oversized sort cards with the same compact disclosure-row component used by adjacent filters.
- Match width, height, padding, icon alignment, hit target, Dynamic Type, and VoiceOver behavior.
- Use one consistent pattern in Drives and Trips.

### 3. Trips energy truth and long ranges

- Fix 30-day charged-energy/consumption presentation.
- Do not call charge-added energy `Gross Consumption` or infer a fake `Energy Overhead`.
- Either show honestly named charged energy per distance or implement a Rust-owned, evidence-backed energy-balance fact.
- Make 6-month and 1-year preparation complete, retryable, cancellable, resumable where safe, and visibly scoped.
- Never show a stale ready map or totals while a longer range is preparing or failed.

### 4. Period Summary

- Rename user-facing copy from jargon-heavy `Trust-labelled Rewind` to a clear `Period Summary`. Trust labels remain visible evidence, not the product name.
- Explain what the summary contains and what partial/unavailable means.
- Support week, month, year, and custom date/time.
- Include useful drive, charge, energy, cost-by-currency, conditions, and saved-place facts only when evidence permits.
- No AI, network, spinner-forever, literal interpolation text, stale result, or unavailable numeric value.

### 5. Conditions Explorer

- Explain that it compares similar drives to show how speed and weather coincide with efficiency; never claim causation.
- Make period selection affect every displayed cohort.
- Distinguish no repeated routes, missing evidence, unavailable efficiency, and actual failure.
- Fix false `Unknown → Unknown` cohorts, compact localization, phone chart layout, and accessibility.
- Provide useful route and speed/weather views with confidence, sample, and distance thresholds.

### 6. Deep Session Explorer

- Do not ship another filtered drive list.
- Make it a real session investigation surface: choose a drive or charge, then show timeline, telemetry gaps, confidence/provenance, route/replay or charge curve, energy/cost evidence, and clear next actions.
- Reuse existing Drive and Charge detail components when they are correct.
- If a unique deep workflow cannot be justified after product review, remove the duplicate Settings destination and improve the existing detail surfaces instead. Do not keep a fake feature for checklist coverage.

### 7. Journey Albums and PDF export

- Let the user choose exact From and To date/time; To is exclusive and the timezone is displayed.
- Load matching journeys and charge sessions once from a frozen scoped snapshot.
- Let the user select journeys/charges without recapturing or silently changing the receipt.
- Produce a polished, readable, vector PDF with cover, summary, charts, chosen session pages, evidence receipt, and clear unavailable facts.
- Draw an overview route map when recorded geometry exists.
- Default export is redacted: no exact coordinates, start/end markers, address-like custom labels, EXIF, filenames, IDs, or private metadata.
- Private-map export requires explicit confirmation and includes only selected recorded routes.
- If map evidence is missing, PDF creation still works and states why the map was omitted.
- Support preview, explicit share, cancellation, retry, protected temporary files, deletion, and immutable revisions.
- Inspect the actual PDF generated by the running App in light and dark appearance. Synthetic renderer fixtures alone are insufficient.

### 8. Parked Drain

- Distinguish no source history, no eligible parked intervals, unavailable audit, failure, and a valid zero.
- Give a bounded refresh/retry path and show what data is required.
- Never turn a failed/nil audit into `No source drives yet`.

### 9. Database Doctor

- Remove decorative confidence labels.
- Explain each issue in plain language using source-aware evidence.
- Offer read-only guidance only. Never run repair SQL or mutate the source.
- PostgreSQL guidance appears only for direct PostgreSQL mode and must include a prominent backup/data-loss/no-liability caution.
- Hub and MyTeslaMate modes never expose PostgreSQL-only instructions or secrets.

### 10. Weather

- Weather context is always enabled when supported. Remove the toggle.
- Show an informational status row, cache freshness, offline behavior, and privacy boundary.
- Do not block core local history when weather is absent.

### 11. Charging Habits and saved places

- Support at most five encrypted, source-and-car-scoped Home, Work, School, or custom places.
- Provide accessible map/radius editing, visible radius, current/recent-charge positioning, delete confirmation, and protected-data recovery.
- Rust classifies charge sessions with deterministic boundary, overlap, unclassified, and stale-override behavior.
- Overrides bind charge identity, start time, candidate-set hash, position hash, and rule revision.
- Show honest place, AC/DC, time-of-week, energy, duration, and cost coverage. Never expose private labels in default share/Shortcuts output.

### 12. Metric-coloured replay

- Preserve measured zero versus missing telemetry.
- Split gaps; use a neutral unavailable style rather than the same color as a low value.
- Keep synthetic playback interpolation separate from source-route provenance.
- Preserve valid SOC after missing samples.
- Replace global point ranking with bounded-error route simplification that cannot draw false long chords.
- Add numeric legend endpoints and units. Power must explain regen, zero, and draw.
- The legend must not steal map gestures and must work at AX5.

### 13. Read-only Shortcuts

- Provide deterministic App Intents backed by the same frozen Rust facts.
- No AI, network, write action, vehicle wake, source repair, or arbitrary unvalidated period string.
- Exercise every suggested intent out of process on Simulator and verify actual dialogs, scope revalidation, privacy, and failure states.

### 14. Settings completeness and design

- Audit every visible row and action: car/profile, refresh/update/rebuild, tariffs, notes, weather, AI status, subscription/restore, backups/exports, connection details, support bundle, legal/About, and reset.
- Every action ends as completed-with-counts, completed-no-change, skipped-with-reason, cancelled, or failed-with-recovery.
- Car/source changes cannot leak settings or late async saves across scope.
- Hub mode never exposes direct-PostgreSQL controls.
- Fix bottom safe-area clearance so the floating tab bar never covers the last action.

## One-page explanation on first feature open

Every advanced feature opened from Settings must show one polished explanatory page the first time that feature is opened:

- Period Summary
- Conditions Explorer
- Deep Session Explorer, if retained
- Journey Albums
- Parked Drain
- Database Doctor
- Charging Habits / saved places
- Export, backup, restore, AI, or other complex/risky destinations where scope is not self-evident

Simple controls such as Theme or Units do not need an extra page.

Each explanation page must:

- use the exact same Settings row SF Symbol, tint, and existing `SettingsIcon` visual language;
- state `What it does`, `What data it needs`, `Privacy and trust`, and `What you can do next`;
- use short human language, not architecture terms;
- contain one primary `Continue` action and an obvious close/back action;
- be one scrollable page only: no carousel, page dots, multi-step onboarding, or forced tutorial;
- persist a separate versioned seen flag per feature only after continue/dismiss;
- reappear after App reset or when the explanation version changes;
- never block a deep link, retry, safety recovery, or ongoing task;
- pass VoiceOver order, 44-point targets, AX5, light/dark, Reduce Motion, and compact-phone layout.

## Private local PostgreSQL fixture

Use the VPS skill and live read-only discovery. Never trust stale container names from documentation.

Current observation for planning only: PostgreSQL 18.4, database about 2.1 GB. Recheck before use.

If disk and source health are safe:

1. Stream one consistent custom-format `pg_dump` over SSH directly into a private local directory outside every repository.
2. Use `--no-owner --no-privileges` and the live database container's internal environment without printing it.
3. Never print rows, VINs, coordinates, labels, URLs, passwords, or dump contents.
4. Hash the dump locally and record only timestamp, Postgres image/version, size, SHA-256, and restore result in a private manifest.
5. Restore with local PostgreSQL 18.4 in a loopback-only Docker container on a verified unused port. Do not use the older local `pg_restore` 16 client.
6. Point only the Simulator/test App at the local clone. Never reconnect Simulator tests to the VPS.
7. Download once and reuse this immutable clone across accepted tests because the internet is slow.
8. If transfer fails, remove only the incomplete private file and continue with deterministic synthetic fixtures. Do not hammer the VPS.

The local clone is private test data, not an App artifact. Trash the exact dump/container after accepted evidence unless the owner explicitly asks to retain it.

## Milestones

1. M0 — clean baseline, App-only Fleet isolation, issue ledger, regression map, fixture plan.
2. M1 — Rust range/snapshot/state foundation and large-history performance proof.
3. M2 — Battery, Drives, Trips, 6-month/1-year recovery.
4. M3 — Period Summary, Conditions, Parked Drain, Doctor.
5. M4 — Charging Habits, saved places, replay truth, Shortcuts.
6. M5 — Deep Session product decision and implementation/removal.
7. M6 — Journey Albums, date/time selection, maps, PDF, privacy lifecycle.
8. M7 — Settings first-open explanation pages and full design/accessibility polish.
9. M8 — complete Simulator matrix, optional local PostgreSQL clone run, Terra integration, Sol-high independent review, cleanup, final report.

Do not dispatch a milestone until its dependencies have an accepted integration SHA and explicit receipt.

## Validation

Use `/Applications/Xcode-beta.app`, iOS 27, `Teslatlas (Dev)`, serial Xcode testing, and dedicated App-only simulators/build roots.

Run on the final integration SHA:

1. `git diff --check`
2. `cargo fmt --manifest-path teslatlas-core/Cargo.toml -- --check`
3. `Scripts/run-lightweight-tests.sh`
4. `cargo test --locked --manifest-path teslatlas-core/Cargo.toml`
5. full Swift unit target
6. all meaningful App-only Simulator UI tests, with the source denominator enumerated and only Hub/external/physical-device tests excluded by exact ID
7. App Intents out-of-process tests
8. production Rust framework rebuild and freshness check
9. App local release gate and Release build
10. independent Sol-high review of product truth, privacy, security, architecture, UX, tests, and diff scope

Fixture matrix:

- exact 30-day source;
- 6-month and 365-day source;
- empty drives, empty charges, and asymmetric domain availability;
- missing/corrupt telemetry and measured zero;
- missing efficiency and unknown endpoints;
- open/missing-energy charge sessions;
- source/car/range change during every long read;
- failure, cancellation, retry, relaunch, and protected-data lock/unlock;
- 213+ drives and dense routes;
- two cars and two source identities;
- direct PostgreSQL synthetic fixture, MyTeslaMate fixture, Hub signed-fixture UI only, and optional restored private local VPS clone.

Visual/accessibility matrix:

- iPhone 17 Pro primary Simulator plus one compact supported iPhone Simulator;
- light and dark;
- default text and AX5;
- VoiceOver labels/order;
- Reduce Motion;
- offline/relaunch/tab-switch flows;
- real App PDF preview and page raster inspection;
- no white/blank transition frames, clipped cards, covered bottom actions, or misaligned icons.

The final report must separate Simulator proof, synthetic-fixture proof, private-clone proof, untested physical-device work, and release readiness. No narrow test may be called full completion.

## Done only when

- Every known issue above is fixed with a regression test.
- Every retained feature has a clear purpose, reachable UI, correct data, recovery path, and first-open explanation.
- 30-day history cannot masquerade as 6-month/1-year truth.
- No affected screen spins forever, silently blanks, leaks stale scope, or turns failure into zero/empty success.
- Journey Album date/time selection, selected sessions, map policy, PDF creation, preview, redaction, sharing, and cleanup work in the running App.
- Every Settings action has a truthful terminal result.
- Rust owns analytics and frozen fact contracts.
- The App-only Fleet never touched or blocked Hub work/caches/simulator.
- Luna, Terra, and Sol-high receipts exist for their assigned roles.
- Final App source is clean; task-owned worktrees, dumps, Docker fixtures, simulators, DerivedData, Cargo targets, SwiftPM caches, logs, and build rubbish are removed after evidence is summarized.
- No final push occurs without separate owner authorization.
