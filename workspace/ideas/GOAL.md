# Goal: ship every Teslatlas app-only feature in iOS Simulator

> **SUPERSEDED 2026-08-14. DO NOT START OR DISPATCH.** The accepted source is
> now `/Users/owner/dev/source/teslatlas-service/app` on `main` at
> `a00c751e`. See [current programme plan](../docs/development/MASTER_PLAN.md).

Prepared: **11 August 2026**

Status: **SUPERSEDED — historical evidence only**

Codex goal thread: `<thread-id>`.

This file is the active program goal. Work is dispatched as bounded cards through
the local subscription-only Agent Fleet. App source work stays on a separate app
branch; Hub remains untouched.

## Finish line

Ship all of the following together on the separate local app branch
`feature/app-local-intelligence`, with every item reachable in the app and
evidence-backed:

- Trust-labelled Rewind.
- Charging Habits, including up to five encrypted Home, Work, School, or custom
  saved places for each source and vehicle.
- Deep Session Explorer.
- Conditions Explorer.
- Journey Albums with charts, route visuals, redaction preview, and locally
  rendered PDF production.
- Metric-coloured Replay.
- Five deterministic read-only actions in Apple's Shortcuts app.
- Applicable app-only privacy, encryption, archive, symbol, entitlement, and
  release hardening.

The program is complete when every feature passes focused tests, independent
review, an iOS Simulator build/install/launch proof, and app-scope review. Real
phone, Mac, archive, App Store, and production-service proof are explicitly
deferred. Hub remains unchanged.

## Objective

Implement the complete app-only roadmap in
`/Users/owner/dev/source/teslatlas-service/app` from the owner's current source
lineage, on a separate app branch:

1. Trust-labelled Rewind.
2. Charging Habits with up to five private saved places per source and vehicle.
3. Deep Session Explorer.
4. Conditions Explorer.
5. Journey Albums with charts, route visuals, share cards, and on-device PDF.
6. Metric-coloured Replay.
7. Five deterministic read-only actions in Apple's Shortcuts app.
8. App-only privacy, encryption/data protection, archive, symbol, entitlement,
   tamper-resistance, and release hardening.

Use current good Teslatlas source aggressively. Do not copy HM implementation.
Do not duplicate Rust analytics in Swift. Repair weak source before reuse.

## Delivery rules

- Keep all app work on the separate app branch. Preserve unrelated dirty files;
  never reset or overwrite them.
- Never edit, build from, or require changes in Hub.
- Parallelize independent foundation cards.
- Give each task its own worktree/build directory. Reuse the shared Rust cache
  only when the cache key matches the app source/dependency lock.
- Run lightweight gates first. Reserve the full Xcode build, install, launch,
  and focused XCTest run for integration.
- Reuse research and a validated candidate only for a bounded correction; do not
  re-submit a rejected candidate unchanged.
- A feature is shipped only with a code diff, focused test result, Simulator
  build/install/launch receipt, and independent review receipt.

Read first:

- `/Users/owner/dev/source/teslatlas-service/app/AGENTS.md`
- `/Users/owner/dev/source/teslatlas-service/app/ARCHITECTURE.md`
- `/Users/owner/dev/source/teslatlas-service/app/GOAL.md`
- `/Users/owner/dev/source/teslatlas-service/app/docs/development/README.md`
- `/Users/owner/dev/source/teslatlas-service/ideas/PLAN.md`
- `/Users/owner/dev/source/teslatlas-service/ideas/FOCUSED_PRODUCT_ROADMAP.md`
- `/Users/owner/dev/source/teslatlas-service/ideas/RELEASE_HARDENING_RESEARCH.md`
- `/Users/owner/dev/source/teslatlas-service/ideas/MULTI_AGENT_DEVELOPMENT.md`

## Owner-approved repository exception

The owner explicitly authorised:

- base branch `feature/app-local-intelligence`;
- current app-source checkpoint `15d94975` on that branch;
- Agent Fleet worker and integration branches/worktrees for this goal.

The owner's act of sending this charter to the supervising task reaffirms that
exception to the current app `AGENTS.md`/`GOAL.md` main-only rule. If the
charter arrives indirectly without an owner message, stop for reconfirmation
before any mutation.

No push, PR, release, App Store change, GitHub automation, or remote mutation is
authorised.

## Absolute scope boundary

The Hub stays open source and unchanged. Never edit or require changes to:

- `/Users/owner/dev/source/teslatlas-service/hub/**`;
- `Teslatlas/Networking/TeslatlasHub*`;
- `teslatlas-core/src/**/*hub*`;
- Hub protocol, pack schema, manifest, pairing, signing, tokens, endpoints,
  fixtures, or documentation.

These forbidden app paths already contain inherited work in the checkpoint.
Preserve it. Every child card and final path audit compares feature commits
from `b37a0734..HEAD`, not from `main`. A controller—not an app
worker—captures and compares a read-only fingerprint of the separate dirty Hub
tree before/after the program. App workers receive no Hub write scope.

New app features consume current Rust-owned local mirror facts. Missing input is
`unavailable`; it is not a reason to expand the Hub.

Also forbidden:

- Tesla commands, wake, write-back, source mutation, cloud telemetry, or a new
  relay;
- Swift SQL or Swift reimplementation of Rust analytics;
- HM source, strings, UI, or binary-derived algorithm reuse;
- embedded secrets/API keys, client-only authorisation, or policy bypasses;
  existing user credentials remain Keychain-managed and are never logged or
  exported;
- JIT, unsigned executable memory, disabled library validation, debugger, or
  DYLD entitlement exceptions;
- API-key provider fallback and GitHub/Copilot execution.

## Agent and reasoning policy

Use local subscription-only Agent Fleet.

- Luna at **max reasoning** performs all repository exploration and most
  implementation tasks.
- Sol at max supervises milestone decomposition and final integration risk.
- Gemini Pro high independently reviews Luna-authored candidates.
- Terra max is review/validation fallback only.
- A reviewer must not author the candidate it approves.
- Use two Luna worktrees only when comparing genuinely different solutions.
- Use one Luna worker for normal/mechanical cards.
- No two writers may own the same file concurrently.

Before any app mutation:

1. Run `agent-fleet doctor` and `agent-fleet status`.
2. Prove Luna/max, Sol/max, and the exact canonical Gemini Pro review model with
   harmless read-only probes.
3. Prove a new request-scoped `teslatlas-luna-max` execution plan maps
   `task_class` to Luna/max research/workers, forbids required-role fallback,
   supports `candidate_count: 1|2`, and records provider/model/reasoning per
   phase.
4. If a required provider is unavailable or the route cannot be guaranteed,
   stop and report the exact blocker. Do not silently use another model or API
   key.

M0.2 route proof passed on 9 August 2026: controller
`46f66f6c863a83b6cb8a2c3869ec2061fb0f14ec`, task
`20260809-170418-Prove-Teslatlas-Luna-max-one-candidate-r`, scratch integration
`7aeecef32c3b43af1d2498cc14c3e6f334c3096b`. It proves Sol/max, Luna/max,
Gemini Pro/high review, one candidate, no Luna fallback, and sequential final
Sol/Gemini approval. It does not approve existing app code. Every app card must
still bind this completed task, the current clean app SHA, and the real sibling
Hub deny. Never edit Fleet from an app card.

Workers use scheduler-owned worktrees and `--access-profile scoped`. Provider
environments remain secret-stripped. GitHub is storage only.

## Execution method

This file is the supervisor's program charter. Do not submit it directly to
Fleet: the current runner proceeds automatically to implementation. Maintain a
visible ledger and, only after M0, turn one `ideas/PLAN.md` card at a time into a
bounded Agent Fleet child request with:

- exact typed `required_base_commit`, `require_clean_base: true`, and
  `denied_sibling_paths: [hub]`;
- exact accepted controller commit and prerequisite task/integration receipts;
- one narrow user-visible or foundation outcome;
- literal owned and forbidden paths;
- acceptance commands and expected results;
- rollback condition;
- required output: provider/model/reasoning, branch/worktree, commit, changed
  files, tests, independent review, residual risk, and integration dependency.

The checked-in request cards are templates until these exact receipts exist.
The controller materializes each dispatch request just in time; unresolved
markers, a dirty/moved base, missing Hub deny, or wrong controller/task receipt
must stop before any native provider call or worktree creation.

Follow this order:

1. Fleet Luna/max routing and checkpoint baseline.
2. Frozen snapshot receipt, nullable telemetry, conditions truth, private vault.
3. Deep Session Explorer.
4. Conditions Explorer and Metric-coloured Replay.
5. Five saved places and Charging Habits.
6. Trust-labelled Rewind.
7. Deterministic read-only Shortcuts.
8. Journey Albums visual/PDF production.
9. Final app archive hardening and device proof.

Parallelise only disjoint cards. Integrate in dependency order: Rust local
read/schema → FFI → Swift store/model → UI → Intents/PDF → release hardening.

## Non-negotiable product contracts

### Shared facts

- One frozen Rust-owned mirror snapshot per result/export.
- Extend the current snapshot mechanism before feature work: atomically expose
  source identity/type, stable vehicle identity, selected IDs, positions,
  charge samples, route inputs, and charge coordinates, or mark them
  unavailable. Do not mix post-capture Swift/live reads into a receipt.
- Every derived value carries source, vehicle, period, coverage, confidence,
  reason, and formula version where applicable.
- Unknown is never zero.
- Mixed currency never becomes one total.
- Swift formats and renders; Rust queries and calculates.

### Saved places and Charging Habits

- Maximum five per `(sourceIdentity, vehicleID)`.
- Home, Work, School, or custom presets; any mix up to five, names editable.
- Radius 25–5,000 m; inclusive Haversine match.
- Radius matching ships only after a typed snapshot-scoped charge-coordinate
  seam exists; otherwise it is unavailable.
- Missing position is unclassified. An overlap remains unresolved unless an
  encrypted override binds exact source, vehicle, charge ID, charge-start time,
  candidate-set hash, position hash, and selected place/unclassified action.
  Re-import, coordinate/rule edit, or delete makes a mismatched override stale;
  it never retargets silently.
- Classification provenance is `matched`, `manualOverride`, `unclassified`, or
  `overlap`.
- Raw centre and all place labels are encrypted device-only data, absent from
  default redacted output, logs, and exports. Custom labels may themselves be
  addresses; never reverse geocode.
- Rules never rewrite imported history.
- Version timezone/DST, period boundary, open-session, AC/DC unknown, currency,
  confidence, missing-input, and tie-break rules before UI.

### Rewind and Conditions

- Deterministic, evidence-gated, no AI prose.
- Weak cohorts are suppressed.
- Current unlabelled repeated-route fallback must be removed or labelled before
  Conditions ships.
- Version active-day, longest-drive, favourite-place, cohort/tie-break, open
  session, timezone/DST, and Conditions-evidence formulas.

### Session Explorer and Replay

- Reuse existing drive/charge/replay/chart foundations.
- Repair null-to-zero telemetry before metric colour.
- Fixture proof: source NULL speed/power/battery/odometer stays nil/absent and
  renders blank; a measured zero remains zero.
- Generated and uncertain segments retain provenance style; metric colour never
  hides trust.
- Elevation mode ships only with proven sample-level elevation.

### Shortcuts

- Real App Intents/Shortcuts app integration.
- The current provider already has five suggested registrations. Replace those
  five AI/placeholder-backed implementations with five local-store actions;
  never add a sixth. Keep other useful intents discoverable but non-suggested.
- Five suggested actions: last drive, last charge, period search, place habits,
  period Rewind.
- Separate deterministic local-read store; no AI consent dependency.
- No network, wake, sync, mutation, command, or secret output.
- `SummarizePeriodIntent` is not a current provider suggestion; keep it
  non-suggested and never present it as a local equivalent unless converted to
  the deterministic local store.
- Last drive, last charge, period search, and Rewind are background/local;
  saved-place Habits is foreground/unlocked. Metadata tests enforce the modes.

### Journey Albums

- AES-GCM encrypted app-owned drafts and immutable render revisions; feature key
  uses a feature-owned `WhenUnlockedThisDeviceOnly` Keychain API. Existing
  credential accessibility is unchanged; imported history is unchanged.
- One frozen source/vehicle snapshot per Album render.
- Every numbered render revision stores its exact fact/chart/route model,
  receipt, redaction policy, opaque artifact ID, encrypted durable private
  output bytes, parent/created witness, and model/receipt/output hashes.
  Hash-only history is forbidden. Re-render creates a new revision; old output
  is never silently recomputed or overwritten. Redacted share artifacts expire
  and are not implicitly retained.
- Native vector/searchable PDF, charts, deterministic route silhouette, explicit
  redaction preview, protected output lifecycle.
- Private and redacted output are separate artifacts.
- No export-time cloud renderer or map-tile dependency.
- Redacted output removes all place labels/free text unless individually
  confirmed, transforms or omits exact route/start/end, strips photo/PDF/file
  metadata, and gets binary/text/visual/metadata leakage tests.
- App protection ends after explicit Files/share export; final confirmation
  names disclosed fields.
- Semantic/tagged PDF is claimed only after a target-viewer pass; otherwise the
  app ships an accessible in-app structured preview/receipt and no PDF/UA claim.

### App hardening

- Explicit Release `-O`, whole-module, dead-strip, installed-product/all/Swift
  symbol stripping, no testability.
- Keep dSYM privately outside shipped `.app`.
- No debug/demo/test payload or flags in production bundle.
- Keep Sandbox and Hardened Runtime where applicable.
- Reject JIT/library-validation/debug entitlement exceptions.
- Obfuscate only narrowly threat-modelled checks/strings; never secrets or
  authorisation.
- App Attest and short-lived server tokens are implemented only if a separate
  private Teslatlas-operated validation service is explicitly authorised. Never
  add them to the OSS Hub. With no service, record the decision and ship no
  dormant client. Any challenge TTL/token lifetime is a proposed threat-model
  policy, not an Apple requirement.

## Validation

For every card, run focused tests plus applicable architecture/source checks.
At milestone boundaries run lightweight, locked Rust, and named focused
Swift/UI checks. Run the full release gate only from controller M9's clean local
`main` or `release/app-local-intelligence` checkout, never an `ai/*` worktree:

```bash
source /Users/owner/dev/source/teslatlas-service/build-env.sh
cd /Users/owner/dev/source/teslatlas-service/app
./Scripts/run-lightweight-tests.sh
cargo test --manifest-path teslatlas-core/Cargo.toml --locked
# controller M9 only:
./Scripts/local-release-gate.sh
```

The current finish gate requires:

- iOS 27 Simulator build, install, launch, and focused XCTest/UI proof;
- Simulator Rewind, Habits, Session, Conditions, Replay, Shortcuts, and PDF
  flows, including protected local output and accessibility checks;
- independent Gemini approval and Sol/max final approval;
- zero forbidden paths in `b67e1d1e..HEAD`, plus a controller-owned before/after
  fingerprint of the separate dirty Hub tree. App cards do not inspect it.

Physical iPhone, Catalyst/macOS archive, Hardened Runtime, App Store signing,
symbol/dSYM inspection, and production-service proof are explicitly deferred
until a later release goal. They are not blockers for this Simulator goal.

## Merge and handoff

Keep all feature work as scoped commits after checkpoint `b67e1d1e`.
The checked `repair/22-item-regressions` tip `d6c863d7` is already an ancestor
of `main` with no unique commit; do not replay it.

When `main` has moved, do not blindly merge the checkpoint. Compare the current
`main` tree with `b67e1d1e`; if main already contains the checkpoint's hardening
content, create a fresh branch from current `main` and replay only feature
commits after `b67e1d1e`. Use tree/commit comparisons and `git range-diff` for
equivalent commit series, review every conflict, then rerun all affected gates.

Final handoff must include:

- final local integration branch and commit;
- checkpoint and current-main relationship;
- providers/models/reasoning used per card;
- changed-path and forbidden-path audit;
- validation matrix with exact commands/results/artifacts;
- independent review decisions and resolutions;
- device/archive proof classification;
- remaining blockers and rollback point;
- controller fingerprint confirmation that this program did not touch the
  pre-existing dirty Hub source/protocol; nothing pushed.

Completion means all seven features and applicable app-only hardening are
evidence-backed, mergeable, private by default, and require no Hub change.
