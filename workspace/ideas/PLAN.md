# Teslatlas app-only intelligence plan

> **SUPERSEDED 2026-08-14.** Historical plan only. Do not create its branches,
> worktrees, or Fleet tasks. Current authority:
> [current programme plan](../docs/development/MASTER_PLAN.md).

## Decision

Build every retained product idea inside the Teslatlas app repository. The Hub
remains open source and unchanged. No new Hub endpoint, field, protocol, token,
attestation rule, analytics job, or private logic is allowed. The one tooling
prerequisite in M0 is a separate Agent Fleet scheduler task, not app work.

The work starts from the owner's exact local source snapshot:

| Item | Value |
|---|---|
| App repository | `/Users/owner/dev/source/teslatlas-service/app` |
| Branch | `feature/app-local-intelligence` |
| Foundational checkpoint | `5c654ddd` |
| Current clean app tip | `a4220513` (M0.6 accepted parse repair on 11 Aug 2026) |
| Parent | `e3df78da` |
| Checkpoint meaning | The 70-file dirty app state was committed locally without altering its contents. |
| Current feature range | Five local commits / 17 paths from `5c654ddd..7cc0dfc`; its roadmap-looking code is inherited work, not an accepted M1–M8 result. |
| Remote state | Local only; nothing pushed. |
| `repair/22-item-regressions` check | Clean at `d6c863d7`; already an ancestor of `main`, with zero unique commits and `main` 31 commits ahead. |
| Separate Hub worktree | Dirty on `main` at `dc12ee42`; its status count changed repeatedly (73, 74, then 75) during this planning pass, proving concurrent work is live. Quarantine and fingerprint it at activation; never clean or edit it. |

The checkpoint matters because Agent Fleet worktrees start from a commit. A
branch name alone would not have carried the former uncommitted source into
worker worktrees.

## Hard boundary

```mermaid
flowchart LR
    sources["Existing read-only sources"] --> mirror["Rust-owned local mirror"]
    mirror --> facts["App-local typed fact snapshots"]
    facts --> features["Rewind · Habits · Explorers · Replay · Albums · Shortcuts"]
    vault["App Keychain + protected private vault"] --> features
    features --> release["App archive and device proof"]

    hub["OSS Hub source / protocol"]
    privateService["Optional future private app service"]
    attest["App Attest + short-lived token"]

    hub -. "unchanged input source" .-> mirror
    attest -. "only if service exists" .-> privateService
    privateService -. "not part of this build" .-> features
```

Forbidden in every feature commit after `5c654ddd`:

- `../hub/**`;
- `Teslatlas/Networking/TeslatlasHub*`;
- `teslatlas-core/src/**/*hub*`;
- Hub schemas, manifests, signing, pairing, tokens, routes, fixtures, or docs;
- GitHub automation, API-key fallback, remote writes, pushes, or releases;
- Tesla commands, source write-back, wake requests, or a cloud telemetry relay;
- HM code, strings, layouts, or binary-derived implementation. HM evidence is
  product-shape research only.

The checkpoint itself inherited ongoing Hub-client work in several forbidden
app paths. Preserve it exactly; do not count it as feature work and do not edit
those paths in `5c654ddd..HEAD`. The separate dirty `/hub` repository gets a
controller-owned before/after fingerprint at goal activation. App workers do
not read, clean, stage, reset, or write it.

If an app feature needs data that the current local mirror cannot truthfully
provide, it displays `unavailable` or is deferred. It never expands the Hub.

## Reuse decision

Reuse current Teslatlas code when it is typed, tested, local-first, source
agnostic, and honest about missing data. Repair or replace it when it hides
missing data, couples a deterministic action to AI consent, or duplicates Rust
analytics in Swift.

| Existing source | Decision | Use |
|---|---|---|
| Rust online SQLite backup behind `ExportSnapshot` | Reuse and extend | Reuse the consistency mechanism; add snapshot-scoped typed fact reads before claiming one-snapshot replay, session, habits, or Album output. |
| `DataConfidence` and drive/charge confidence fields | Reuse | Canonical trust vocabulary and weakest-input reduction. |
| `DriveDetailView`, `ChargeDetailView`, charge curve models | Reuse and compose | Deep Session Explorer; no second detail implementation. |
| `ChargeDetailSupport` gap-aware, duration-weighted calculations | Reuse | Honest charge charts and Album chart geometry. |
| `EfficiencyBucket`, Efficiency Lab, heatmap | Reuse after one truth fix | Conditions Explorer. |
| `DriveReplayEngine` and generated/uncertain masks | Reuse and extend | Metric-coloured replay. |
| `TeslatlasAppShortcuts` and App Intent types | Reuse registration and value types | Five deterministic Shortcuts actions. |
| `IntentTripStore` AI/foreground gate | Do not reuse for the new actions | Add a separate read-only local history store. |
| `DataExportService`, `ExportRedactionPolicy`, protected temporary files | Reuse as primitives | Snapshot witness, redaction vocabulary, protected output lifecycle. |
| `TTSeriesCanvas` | Reuse its pure series ideas, not its rendered pixels | Extract chart geometry for screen and PDF renderers. |
| `LocationRateRule` | Do not repurpose | It is tariff logic, not a private saved-place model. |
| Existing annotation/local-owned-state patterns | Reuse the pattern only | Private feature state must have its own typed contract. |

Evidence:

- [Domain trust and drive/charge models](../app/Teslatlas/Core/Models/DomainModels.swift)
- [Frozen export snapshot](../app/Teslatlas/Core/LocalMirror/RustLocalMirrorDataSource+Diagnostics.swift)
- [Existing export provenance](../app/Teslatlas/Core/Exports/DataExportService.swift)
- [Gap-aware charge model](../app/Teslatlas/Features/Charging/ChargeDetailSupport.swift)
- [Conditions heatmap](../app/Teslatlas/Features/Settings/EfficiencyHeatmapCard.swift)
- [Replay engine](../app/Teslatlas/Features/Drives/DriveReplayEngine.swift)
- [Real App Shortcuts provider](../app/Teslatlas/Features/Intents/TeslatlasAppShortcuts.swift)

## Shared factual spine

Before feature UI, add one versioned app-local contract. These fields are the
target contract, not all fields exposed by today's `ExportSnapshot`:

```text
InsightSnapshotReceiptV1
  snapshotID
  capturedAt
  consistencyContract
  sourceIdentity / sourceType
  vehicleID
  requestedPeriod
  coverageStart / coverageEnd
  newestSourceFact
  formulaVersions
  inputCounts / excludedCounts
  facts[] { value, unit, confidence, reason, numerator, denominator }
```

Rules:

1. Rust captures and reads one SQLite snapshot, including source metadata,
   selected vehicle, requested sessions, positions, charge samples, and charge
   coordinates needed by that result.
2. Rust performs aggregation and trust reduction.
3. Swift receives typed DTOs, formats units, and renders.
4. Unknown never becomes zero.
5. Different currencies remain separate buckets.
6. A changed mirror produces a new receipt; an exported Album retains its old
   receipt.
7. No Swift SQL and no second Swift calculation of a Rust fact.

Current `ExportSnapshot` returns cars, drives, charges, and optional summaries;
it does not expose positions or charge samples, and its Swift charge model does
not expose the coordinates present in SQLite. M1 must add typed snapshot-scoped
reads for those facts. If a source fact cannot be read from the same frozen
snapshot, its dependent output is unavailable.

Other truth defects are repaired before visual work:

- position reads must preserve missing speed, power, battery, elevation, and
  odometer values instead of replacing them with zero;
- repeated-route efficiency must stop using an unlabelled `150 Wh/km`
  fallback and must carry coverage/confidence.

## Dependency map

```mermaid
flowchart TD
    base["M0 · checkpoint + Luna routing + baseline"] --> receipt["M1 · snapshot receipt"]
    base --> vault["M1 · private app vault"]
    base --> telemetry["M1 · nullable telemetry + elevation truth"]
    base --> conditionTruth["M1 · conditions trust repair"]

    receipt --> rewind["Trust-labelled Rewind"]
    receipt --> session["Deep Session Explorer"]
    conditionTruth --> conditions["Conditions Explorer"]
    telemetry --> session
    telemetry --> replay["Metric-coloured Replay"]

    vault --> places["Five saved places"]
    receipt --> habits["Charging Habits"]
    places --> habits

    rewind --> shortcuts["Read-only Shortcuts"]
    habits --> shortcuts
    session --> albums["Journey Albums"]
    conditions --> albums
    replay --> albums
    rewind --> albums
    vault --> albums

    albums --> hardening["Final Release hardening"]
    shortcuts --> hardening
```

## Milestones and task cards

Every card is a narrow vertical slice with literal owned paths, forbidden paths,
focused tests, and a local integration commit. Cards sharing files run
sequentially. Disjoint Rust, PDF, and release-audit cards may run in parallel.

### M0 — make the development system truthful

| Card | Outcome | Gate |
|---|---|---|
| M0.1 | Current dirty source preserved on `feature/app-local-intelligence` at `5c654ddd`. | Complete. |
| M0.2 | Separately authorised Agent Fleet scheduler task adds a request-scoped `teslatlas-luna-max` execution plan. | `task_class` selects the plan; Luna/max owns research/workers; Luna-required phases have no fallback; `candidate_count` creates exactly one or two workers; phase artifacts prove provider/model/reasoning. |
| M0.3 | Record clean app-tip baseline. | `./Scripts/run-lightweight-tests.sh` passed at `7cc0dfc`; Rust/device/archive evidence remains separate and pending. |
| M0.4 | Add a feature-owned progress ledger. | Every card records base, provider, worktree, commit, tests, review, gaps, and integration order. |
| M0.5 | Quarantine excluded state. | Pending first app dispatch: record the real sibling Hub identity/deny witness and compare feature range from `5c654ddd`. |
| M0.6 | Repair the inherited Swift compiler baseline. | One syntax-only `SettingsViewModel.swift` repair, proven first to fail on the unmodified base and then by the iOS 27 focused test. This blocks M1 recovery; it is not part of the M1 candidate diff. |
| M0.7 | Admit bounded app validation commands in Fleet. | Controller must permit only `Scripts/run-lightweight-tests.sh`, `Scripts/ci-test-swift.sh`, and the exact offline `uv run --offline pytest` form for Teslatlas tasks. Every target resolves inside the sealed worktree; all other scripts/absolute/parent paths remain rejected. Bootstrap first, then prove with a fresh request after controller promotion. |

M0.2's controller contract is:

```yaml
task_class: teslatlas_luna_max
execution_plan:
  supervisor: [sol/max]
  repository_research: [luna/max]
  implementation: [luna/max]
  candidate_count: 1 # use 2 only when the card requests alternatives
  independent_review: [gemini-pro/high, terra/max]
  final_integration: [sol/max, gemini-pro/high]
  allow_required_role_fallback: false
```

M0.2 passes only when a harmless request produces the requested number of
worktrees and an artifact names Luna, max reasoning, and the selected phase for
every required role. It is implemented and route-proven below. Do not edit
Agent Fleet from an app card.

No later card is submitted directly from a placeholder template. The controller
materializes exact typed `required_base_commit`, `require_clean_base: true`,
`denied_sibling_paths: [hub]`, accepted controller commit, and prerequisite
task/integration receipts immediately before dispatch. It binds and revalidates
the app checkout and Hub sibling identities at submit/start/resume. Any
placeholder, dirty/moved base, controller drift, missing approval, or deny-path
drift pauses before provider selection.

M0.2 route proof passed on 9 August 2026 from controller commit
`46f66f6c863a83b6cb8a2c3869ec2061fb0f14ec`: one harmless scratch task used
Sol/max supervision, Luna/max research, one Luna/max candidate, Gemini Pro/high
independent review, then sequential Sol/max and Gemini Pro/high approvals. Its
integration is `7aeecef32c3b43af1d2498cc14c3e6f334c3096b`. Terra was not used.
This proves the controller route only. The first app card still binds the real
clean app tip and the real sibling Hub denial immediately before dispatch; it
does not treat current app code as accepted without its own receipts.

### M1 — build reusable truth and privacy foundations

| Card | Outcome | Main acceptance |
|---|---|---|
| M1.1 | `InsightSnapshotReceiptV1` Rust/FFI/Swift envelope. | Reads source identity/type and stable vehicle identity atomically where available; defines coverage/newest-fact algorithms; unsupported fields are unavailable, never composed later in Swift. |
| M1.2 | Snapshot-scoped typed fact bundle. | Selected drive/charge IDs, positions, charge samples, route inputs, and charge coordinates are read from the same online backup or marked unavailable. |
| M1.3 | Period and session fact queries. | Mirror mutation after capture cannot change the result. Two captures of the same fixture have identical normalized fact/formula payloads after excluding or injecting `snapshotID` and `capturedAt`; each live capture keeps a unique witness. |
| M1.4 | Nullable telemetry and value-presence masks. | Source `NULL` speed/power/battery/odometer becomes typed nil/absent/blank; a measured zero remains zero. |
| M1.5 | Typed per-sample elevation contract, if current data proves it exists. | No generated elevation is labelled exact. |
| M1.6 | Repeated-route confidence/coverage repair. | No unlabelled fallback value reaches UI. |
| M1.7 | `PrivateFeatureVault` threat model, crypto envelope, and storage seam. | No secret/private field in logs, diagnostics, public export, or backup; lock/restart/migration/tamper tests pass. |

Private storage design:

- Keep the existing mirror at `completeUntilFirstUserAuthentication`; background
  import requires it.
- Add a narrow feature-owned Keychain access-class API; the current generic save
  method is fixed to `AfterFirstUnlockThisDeviceOnly` and is not reused
  unchanged for place or Album keys. Existing credential accessibility does not
  change.
- Store feature keys as `WhenUnlockedThisDeviceOnly`. Place-specific Shortcuts
  foreground/unlock rather than weakening the key class.
- Persist saved places, overlap overrides, Album drafts, immutable render
  revisions, notes, and imported photo copies in AES-GCM envelopes under
  Application Support with atomic writes, `FileProtectionType.complete`, and
  backup exclusion. Durable private PDFs are encrypted at rest too.
- Render through a short-lived protected plaintext file only while previewing or
  sharing; delete it on expiry/cancel/background policy.
- Bind every ciphertext with authenticated associated data containing schema
  version, source identity, vehicle identity, record/revision ID, and content
  type. Nonce uniqueness and key rotation are tested.
- After explicit unlock, Swift decrypts only the typed place rules/overrides
  needed for the request and passes them to Rust; Rust performs geometric
  classification and aggregation against the frozen snapshot. Result DTOs
  contain labels/classification only under the active privacy policy, never raw
  centres.
- Never log plaintext, keys, coordinates, notes, nonces, or ciphertext.
- Deletion removes the app-owned rule/document; imported history is untouched.

This reuses the surrounding security patterns,
[LocalGeneratedFileProtection](../app/Teslatlas/Core/Security/LocalGeneratedFileProtection.swift),
and CryptoKit. It adds a separate feature-owned Keychain seam; it does not
modify or call the existing credential `KeychainManager.save` unchanged. It
does not add cryptography to the Hub.

### M2 — Deep Session Explorer

Deliver one coherent drive/charge path using current detail code:

1. shared session header with source, vehicle, time, coverage, and trust;
2. drive route, replay, aligned telemetry, costs, elevation, and provenance;
3. charge curve, SoC, power, temperature, AC/DC, cost, and provenance;
4. visible gaps and unavailable fields;
5. links from every notable fact to its source session/receipt.

Acceptance:

- no duplicate drive or charge calculations;
- missing samples split chart/route runs;
- an open/incomplete session cannot masquerade as completed;
- one session snapshot remains internally consistent during refresh;
- VoiceOver reads metric, value, unit, trust, and unavailable reason;
- existing Drive and Charge detail tests stay green.
- every route/chart/sample in the session comes from M1.2's same-snapshot fact
  bundle; current live detail reads are not mixed into a receipt.

### M3 — Conditions Explorer and Metric-coloured Replay

Conditions Explorer reuses the existing distance-weighted speed × temperature
heatmap and repeated-route surface. It adds explicit cohort counts, coverage,
grade disclosure, and quality suppression. It produces no personal score and
no diagnostic claim.

Metric replay adds `route`, `speed`, `power`, and `elevation` modes:

- trusted original sample: metric colour;
- generated sample: current generated provenance style;
- uncertain/gap sample: neutral broken segment;
- absent metric: blank/neutral, never the zero colour;
- tap/scrub synchronises map, replay time, and telemetry cursor;
- legend and line pattern make meaning available without colour.

Acceptance:

- current generated/uncertain styles always override metric colour;
- thresholds and ramps are deterministic and unit independent;
- downsampling retains extrema, transitions, gaps, and endpoints;
- elevation mode ships only after M1.4 proves sample-level elevation;
- route work remains within the existing governor/sample cap.

### M4 — Charging Habits and five private saved places

Saved-place contract:

| Field | Rule |
|---|---|
| Count | Maximum five per `(sourceIdentity, vehicleID)`, enforced atomically. |
| Kinds | Home, Work, School, or Custom presets; any mix up to five. Names editable. |
| Geometry | Centre plus radius, 25–5,000 m, finite validated values. |
| Storage | Versioned device-only private payload; raw centre never exported or logged. |
| Matching | Inclusive Haversine radius against recorded charge position. |
| Missing point | Unclassified. |
| Overlap | Unresolved until the user chooses; never silently nearest. |
| Resolution | A per-charge encrypted override is bound to source, vehicle, charge ID, charge-start timestamp, sorted candidate-set hash, position hash, and selected place/unclassified action. A re-import, coordinate/rule edit, or delete that changes those bindings makes it stale; it never retargets silently. |
| Provenance | Every classification is `matched`, `manualOverride`, `unclassified`, or `overlap`. |
| Privacy | All place labels are private by default. A custom label can itself be an address, so redacted output excludes every label unless that field is explicitly confirmed. No reverse geocoding. |
| Delete | Removes the rule and derived assignment only. |

Charging Habits shows:

- AC/DC energy, time, and session count with known/unknown denominators;
- start/end SoC distribution;
- time-of-week heatmap;
- visits and energy per saved place;
- known spend by currency and cost coverage;
- clear unclassified/overlap counts.

Acceptance includes sixth-place rejection, source/vehicle isolation, exact
boundary radii, overlap resolution, deletion, rebuild/restart survival, unknown
location, currency separation, source switching, override invalidation, and zero
plaintext-coordinate leakage. Before radius matching ships, M1.2 must prove the
existing SQLite charge coordinates through a typed, confidence-labelled seam;
otherwise every coordinate-dependent classification remains unavailable.

Version the Habits fact specification before UI: selected vehicle/app timezone,
DST and inclusive-period rules, open-session handling, AC/DC unknown
denominators, energy/cost confidence reduction, currency buckets, missing
location/type/energy behavior, and deterministic tie-breaking.

### M5 — Trust-labelled Rewind

Rewind is a deterministic story generated from one receipt, not AI prose.

First version:

- month, year, or explicit period;
- distance, drive count, active days, longest drive;
- energy and efficiency with confidence;
- charging energy, AC/DC mix, known cost and coverage;
- favourite saved place only after privacy rules;
- one conditions fact only when its evidence gate passes;
- input/exclusion counts, coverage, formula versions, and snapshot identity;
- local redacted share card after confirmation.

Acceptance:

- same snapshot, locale-independent inputs, and formula version give the same
  facts;
- mixed currency never has a synthetic total;
- partial energy/cost/location coverage is visible;
- private labels and exact locations do not enter default share output;
- no remote model, network request, or Hub change.

The Rewind fact specification also versions timezone/DST, session inclusion,
active-day definition, longest-drive and favourite-place tie-breaks/minimum
cohorts, open sessions, confidence reduction, and the Conditions evidence gate.

### M6 — five real read-only Shortcuts actions

The app already has real App Intents. Keep that framework but create a new
deterministic `LocalHistoryIntentStore`; do not route these actions through the
AI consent/readiness store.

The current provider already registers five suggested entries. Replace those
five AI/placeholder-backed implementations with exactly five deterministic
local actions; never add a sixth. Keep useful non-suggested `AppIntent`s in the
Shortcuts action library only with an explicit inventory. `SummarizePeriodIntent`
is not a current provider registration and must not be presented as a local
equivalent unless it is converted to the same deterministic store.

Suggested App Shortcuts:

1. Last drive summary.
2. Last charge summary.
3. Find drives or charges in a date range.
4. Charging Habits for a saved place.
5. Rewind for a period.

Rules:

- selected source/vehicle only for the first release;
- every result states car/source and freshness or coverage when needed;
- no wake, sync, refresh, command, write, AI synthesis, or secret output;
- location/place output requires protected data and may move to foreground;
- unavailable mirror/readiness returns actionable guidance, not stale facts;
- keep only the five common suggestions; other useful intents may remain in the
  Shortcuts action library without becoming suggested App Shortcuts.
- test the provider's exact registration count, invocation phrases, protected
  data behavior, and that every one of the five uses the local store.

Execution modes are acceptance, not a suggestion: Last Drive, Last Charge,
period search, and Rewind are background/local with `openAppWhenRun = false`;
saved-place Habits is foreground/unlocked with `openAppWhenRun = true`.

Implementation cards are M6.0 local store; M6.1 last drive/charge; M6.2 period
search; M6.3 protected Habits; M6.4 Rewind; M6.5 exact-five provider/metadata.

### M7 — Journey Albums visual production

An Album draft is encrypted app-owned context: source-scoped selected
drive/charge IDs, title, notes, tags, layout choice, and privacy policy. IDs are
not assumed globally stable. Every render creates an immutable encrypted
`AlbumRenderRevision` containing the exact fact/chart/route model, receipt,
redaction policy, opaque artifact ID, encrypted durable private output bytes,
model/receipt/output hashes, parent, created witness, and revision number.
Hash-only history is insufficient. Re-rendering against newer
mirror data creates a new revision and never overwrites old output. Albums never
modify imported history.

```mermaid
flowchart LR
    select["Select sessions"] --> capture["Capture one mirror snapshot"]
    capture --> facts["Rust fact + chart models"]
    facts --> compose["Vector page compositor"]
    compose --> preview["Redaction preview"]
    preview --> approve{"User approves"}
    approve -- "No" --> policy["Change privacy policy"]
    policy --> compose
    approve -- "Yes" --> outputs["Protected PDF · share card · receipt"]
```

PDF production:

- native `UIGraphicsPDFRenderer`;
- searchable text and vector charts;
- deterministic private route silhouette; no export-time tile download;
- redacted route input is separately transformed or omitted: no start/end
  markers, exact geometry, tiles, labels, or coordinate-bearing metadata;
- raster content only for user-selected photos or a deliberately frozen local
  map artifact;
- pages: cover/route, timeline, distance/energy, charging/costs, conditions,
  notes/photos, data receipt;
- private and redacted outputs are separate files;
- user photos are decoded/re-encoded to strip EXIF/GPS, filenames, thumbnails,
  and embedded metadata; PDF metadata is explicitly allow-listed;
- protected temporary output expires; durable save happens only after user
  action. Once a file leaves the app through Files/share, app protection cannot
  control it, so a final explicit confirmation names the disclosed fields.
- the durable encrypted private artifact remains tied to its immutable revision;
  redacted share output is a separate expiring artifact and is not implicitly
  retained as private history.

Acceptance:

- all selected IDs belong to one source/vehicle/snapshot;
- later mirror mutation cannot change an already generated report;
- gaps remain gaps in charts and routes;
- text extraction, rendered-page scans, binary strings, PDF object/metadata,
  image metadata, and filename scans prove redaction;
- no address, raw coordinate, VIN, saved-place label, exact route, excluded
  note, photo metadata, or private filename leaks by default;
- PDF, charts, map silhouette, share card, and receipt have visual/golden tests;
- paired-device review covers pagination, Dynamic Type in composer/preview UI,
  logical PDF text-extraction order, VoiceOver preview labels, dark/light
  preview, print, Files save, and share sheet. Tagged-PDF support is a named
  pass/fail feasibility gate: either prove tags/reading order in the target
  viewer or ship no semantic-PDF claim and provide an equivalent accessible
  in-app structured preview/receipt. Searchable text alone is insufficient.

M7a owns immutable storage, M7b produces two renderer candidates, and M7c is a
mandatory controller/reviewer selection/repair card. An automatically accepted
first candidate is not final Album acceptance.

### M8 — app-only release hardening

Start with actual archives, not project-setting assumptions. The 8 August
`-showBuildSettings` check selected the default macOS destination and reported
whole-module compilation, dead stripping, installed-product stripping,
`STRIP_STYLE=all`, Swift symbol stripping, no testability, dSYM generation,
Sandbox, and Hardened Runtime. `SWIFT_OPTIMIZATION_LEVEL` was not explicit.
Re-prove settings separately for the iOS and Catalyst/macOS archive lanes.
`COPY_PHASE_STRIP=NO` and deployment postprocessing must be judged from archived
products, not changed blindly.

Required result:

| Control | Result |
|---|---|
| Optimisation | Explicit Release `-O`; whole-module compilation. |
| Stripping | Dead strip, strip installed product, style all, Swift symbols; only required dynamic symbols remain. |
| Debug/test | No debug code path, testability, preview/demo/test payload, debug plist, or test flag in shipped `.app`. |
| dSYM | Generated and retained privately beside archive; absent from shipped `.app`. |
| Runtime | Sandbox and Hardened Runtime retained where applicable. |
| Exceptions | No JIT, unsigned executable memory, DYLD environment, debugger, or disabled library validation entitlement. |
| Secrets | No credential, private key, bearer, development endpoint, or bypass in binary/resources. |
| Signing | Strict codesign and archive entitlement allow-list pass. |
| Obfuscation | Only a narrowly threat-modelled client check/string; never secrets or authorisation. |

App Attest and short-lived tokens are conditional, not fake app-only security.
They require a separate Teslatlas-operated private service to validate Apple's
attestation, one-time challenges, assertion counters, replay, and token scope.
Until that service exists, record a decision and ship no dormant App Attest or
token client. It is never added to the OSS Hub.

M8 is split: M8A owns explicit build settings and fixture-backed configuration
checks; M8B owns the reproducible archive manifest/auditor. Scheduler worktrees
run static/fixture proof only. Signed real archives belong to M9.

If the private service is later authorised, the following is a proposed policy
to confirm against its threat model, not an Apple-mandated number set:

- attest once per app installation/account binding;
- assert at registration/token mint and sensitive operations;
- validate on the service, never in client logic;
- use one-time challenges and replay/counter tracking;
- start with 5–15 minute audience/method/path-scoped tokens and tune from the
  threat model;
- rotate/revoke the longer-lived device credential;
- gracefully handle unsupported App Attest devices;
- keep all server secrets and authorisation outside the app and Hub.

### M9 — final integration and merge

M9 is controller-only; see `M9_CONTROLLER_RELEASE_PROOF.md`. Do not submit it to
Fleet. Create a clean local `release/app-local-intelligence` branch at the exact
accepted M8B integration commit because the full release gate rejects `ai/*`
worktrees.

Run all proof classes separately:

1. Rust unit and fixture tests.
2. Swift focused/unit tests.
3. source and architecture checks.
4. iOS 27 Simulator build/install/launch.
5. paired iPhone behavior, Shortcuts, PDF/share, protected-data, and replay.
6. Catalyst/macOS archive entitlement and Hardened Runtime checks.
7. Release archive bundle/symbol/secret inspection.
8. independent Gemini review and Sol/max integration review.
9. controller-owned comparison of the separate Hub status/content fingerprint
   captured at activation, plus zero forbidden paths in `5c654ddd..HEAD`.

Do not call Simulator proof device proof. Do not call build proof feature proof.

## Multi-agent execution model

Online research and the local Fleet design point to the same pattern: plan
first, isolate workers, make tasks small, encode acceptance, and use an
independent reviewer.

This document and `GOAL.md` are a program charter. Never pass either directly
to `agent-fleet submit`: today's runner proceeds automatically to implementation.
After M0, a supervisor turns one card at a time into a child request.

```mermaid
flowchart LR
    owner["Owner objective"] --> lunaExplore["Luna/max · read-only exploration"]
    lunaExplore --> card["Bounded task card"]
    card --> count{"candidate_count"}
    count -- "1 normal" --> lunaA["Luna/max · primary worktree"]
    count -- "2 only for alternatives" --> lunaB["Luna/max · alternative worktree"]
    lunaA --> tests["Deterministic local tests"]
    lunaB --> tests
    tests --> gemini["Gemini Pro · independent review"]
    gemini --> sol["Sol/max · integration-risk review"]
    sol --> integration["Agent Fleet local integration branch"]
    integration --> device["App/device/archive proof"]
```

Rules for this project:

- Luna/max performs all repository exploration and most implementation.
- Use two Luna alternatives only for ambiguous architecture/UI algorithms; use
  one worker for normal/mechanical work. This depends on M0's new
  `candidate_count`; current Fleet always creates two workers.
- Sol/max supervises and reviews integration risk, not routine editing.
- Gemini Pro reviews code it did not author.
- No two active writers own the same file.
- Maximum two writers at once; current provider and simulator capacity are both
  bounded.
- Each card should be roughly one narrow behavior and a few hundred lines, not
  a whole milestone.
- Every task starts with exact base SHA and ends with changed paths, commit,
  commands/results, reviewer verdict, residual risk, and rollback point.
- Workers use scheduler-owned worktrees and `--access-profile scoped`.
- Full local scripts and device/archive gates run after candidate integration if
  the Fleet validation allow-list cannot execute them directly.
- No direct default-branch edit and no GitHub CI dependency.

This follows OpenAI's published guidance to work depth-first, make the app and
tests legible to agents, keep repository docs as a map, use short structured
tasks, isolate agents in worktrees, and review agent output before integration.

Primary sources:

- [OpenAI: Harness engineering](https://openai.com/index/harness-engineering/)
- [OpenAI: How OpenAI uses Codex](https://openai.com/business/guides-and-resources/how-openai-uses-codex/)
- [OpenAI: Codex app and isolated worktrees](https://openai.com/index/introducing-the-codex-app/)
- [Git worktree documentation](https://git-scm.com/docs/git-worktree.html)
- [Apple Keychain services](https://developer.apple.com/documentation/security/keychain-services)
- [Apple file protection](https://developer.apple.com/documentation/foundation/fileprotectiontype/completeuntilfirstuserauthentication)
- [Apple AES-GCM](https://developer.apple.com/documentation/cryptokit/aes/gcm)
- [Apple App Intents](https://developer.apple.com/documentation/appintents/appintent)
- [Apple PDF renderer](https://developer.apple.com/documentation/uikit/uigraphicspdfrenderer)
- [Apple App Attest client](https://developer.apple.com/documentation/devicecheck/establishing-your-app-s-integrity)
- [Apple App Attest server validation](https://developer.apple.com/documentation/devicecheck/validating-apps-that-connect-to-your-server)

## Merge strategy while `main` continues moving

The checkpoint commit contains the previous local hardening work plus the future
feature commits. Keep every new card as a separate commit after `5c654ddd`.
`repair/22-item-regressions` was checked first: its clean `d6c863d7` tip is
already contained in `main`, so there is no unique 22-branch commit to replay.

When current app work lands on `main`:

1. compare `main` with checkpoint `5c654ddd` using commit/tree comparisons and
   use `git range-diff` when comparing equivalent commit series;
2. create a fresh integration branch from then-current `main`;
3. if `main` already contains the checkpoint content, cherry-pick only feature
   commits after `5c654ddd`;
4. otherwise reconcile the checkpoint once, before replaying feature commits;
5. integrate lower layers first: Rust schema/read → FFI → Swift store/model → UI
   → Intents/PDF → hardening;
6. rerun every affected gate after conflict resolution.

The checkpoint already contains unrelated changes in Hub-named app files. The
feature audit is therefore `5c654ddd..HEAD`, not `main..HEAD`. Reconcile the
inherited checkpoint separately when main catches up; never disguise inherited
work as part of an intelligence feature commit.

This avoids treating the 70-file checkpoint as one feature patch and keeps
later merging manageable.

## Evidence → finding → path

| Evidence | Finding | Path |
|---|---|---|
| Frozen export snapshot and provenance already exist. | Rewind/Albums do not need a new remote API. | Extend app-local Rust snapshot reads. |
| Drive/charge trust fields already exist. | Trust labels are a real reusable foundation. | One shared receipt and weakest-input policy. |
| Position read collapses missing metrics to zero. | Metric replay would currently lie. | Repair null semantics before colour modes. |
| Conditions heatmap is distance-weighted and quality-gated. | Conditions Explorer is mostly productisation. | Reuse after fixing unlabelled route fallback. |
| Real App Intents already exist, but the store is AI-gated. | Shortcuts plumbing is reusable; data execution is not. | New deterministic local-read store and five actions. |
| Export redaction and protected files exist; PDF does not. | Album privacy primitives exist, visual production does not. | New vector compositor and explicit redaction preview. |
| Current Agent Fleet uses worktrees/review but cannot guarantee Luna/max. | Sending the goal now would violate the provider requirement. | Add request-scoped routing and wait for Luna health. |

## Completion definition

Complete means all seven retained features work from the local mirror, privacy
state is protected in the app, release gates pass, the feature range changes no
Hub/Hub-client path, the controller's separate Hub fingerprint proves this goal
did not touch its pre-existing dirty state, and every claim has source-bound
test/device/archive evidence.

It does not mean App Attest exists without a validating private service, every
unknown fact is estimated, or a Simulator/build log substitutes for user-path
proof.
