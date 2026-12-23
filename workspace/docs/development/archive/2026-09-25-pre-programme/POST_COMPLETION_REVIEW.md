> Historical review from 2026-09-20. Current findings and closure dispositions are in
> [GROK_COMPLETION_REVIEW.md](GROK_COMPLETION_REVIEW.md); do not rerun already-closed repairs from this document.

# Review of the completed Mac goal

Reviewed 2026-09-20 at the owner's request. **MACOS_REVIEW_REOPENED**: substantial
bounded evidence is valid, but the overall working-product claim needs repair.
This review changes plans only. It does not reopen another task's native goal,
start implementation, change a runtime, or authorize new real-data access.

## What actually completed

Task `01a0bdc0-ff49-7e13-ba92-faeab3dad1e3` received the Mac goal at 07:39:00 UTC
and marked it complete at 15:48:45 UTC. Its final response at 15:49 reported
MAC-0–MAC-5 accepted. The task transcript was read, including the owner's later
no-Keychain instruction and bounded read-only TeslaMate capture authorization.
The private real-data receipt still matches SHA-256
`a98bebe3aa828ceed3bde30b381690133b6019f44552d75d7a71b3b150e699db`.
The read-only import, matching Node/browser/Swift outputs, isolated recovery and
HA lifecycle results are retained; this review does not erase those observations.
No further remote capture, Tesla access or reuse of closed credentials is implied.

Three Sol/high workers reviewed Hub, consumers, and HA/Edge; one Luna/medium
worker audited the implementation transcript. The coordinator reviewed the native
control path, operator instructions, source state and current local process state.
No product builds or live integration tests ran during this review. The new TS
scripts passed syntax checks. Findings below distinguish source defects, gaps in
checks, and present runtime drift.

## Findings and required closures

### MR-F1 — P2: successor import can overwrite a live-created drive

[Import materialisation](../../hub/src/storage/db/import_finalization.rs#L2575)
unconditionally upserts imported drives on `(vehicle_id, drive_id)`, even when
the existing row was created by live collection and was not owned by the prior
import. The collector allocates IDs above the import maximum known at that time
([projection.rs](../../hub/src/collection/collector/projection.rs#L762)); a later
TeslaMate snapshot can independently reach the same ID.

Example: import IDs 7/8, create live drive 9, then import a successor containing
source drive 9. The new import replaces the live row. The existing preservation
test uses live ID 99 and never exercises this collision. An in-memory SQLite
probe of the actual new upsert confirmed replacement of a synthetic live row;
this was not a full Hub runtime test. The function promises to preserve live-only
rows at lines 2423–2425, so this is a defect in the new import materialisation.

Pass: a focused collision regression fails before the fix and passes after it.
Reject or safely reconcile non-import-owned collisions without losing live history,
and preserve transaction rollback, import provenance and unchanged/successor
publication. Include any affected charge/session/pack identities in the bounded
analysis; do not replace this with a broad storage redesign.

### MR-F2 — P2: Legacy setup does not preserve identity/settings on provider ID change

[Legacy setup](../../hub/src/collection/collector/fleet_setup.rs#L1088) still selects
and restores settings by provider EID only at lines 1095–1119 and 1164–1170.
If the same VIN receives a new EID, the implicit single-car path selects the old
EID and fails. Explicit new-EID or batch setup misses the old settings and can
write default enabled/streaming settings over user choices. Fleet has a VIN-aware
settings helper at lines 424–446; Legacy does not use it. This is a remaining
behavior defect, not a claim that this change first introduced every aspect of it.

Pass: local emulated single/default/explicit/batch Legacy setup handles EID change
for the same VIN, preserves the Hub vehicle identity and all user settings,
particularly disabled collection/streaming, and rejects ambiguous identities.
No real Tesla calls or vehicle actions are needed.

### MR-F3 — P2: the Mac control app cannot manage the required optional composition

[DevelopmentHubRuntime.swift](../../hub/macos/TeslatlasHubApp/TeslatlasHubApp/DevelopmentHubRuntime.swift#L453)
always puts `TESLATLAS_HUB_DEVELOPMENT=1` into its LaunchAgent. The corresponding
[Serve preflight](../../hub/src/platform/macos_launch_agent.rs#L119) rejects any
Edge/Fleet/periodic collector and, at lines 166–175, an empty published catalogue.
It is a fixture-only path. A separately launched Hub can exercise Edge, but that
does not make Start/Stop/Restart in the native control app manage the combined
source-run product. The fresh operator path also depends on a seeded fixture.

Pass: a documented source-run mode supports fresh standalone setup and the
explicitly configured local Edge composition under the same native control app.
Start/Stop/Restart and actionable failures work. Empty/import-only state must not
require fictitious vehicles. Preserve production admission, strict TLS, private
ownership and no-Keychain controls; do not solve this by bypassing them.

### MR-F4 — P2: Swift's restart check can pass after current/history loss

[CurrentHubConsumer.swift](../../teslatlas-sdk-swift/Examples/CurrentHubConsumer/Sources/CurrentHubConsumer/CurrentHubConsumer.swift#L173)
checks only discovery, health, readiness and vehicle count after restart. Lines
184–192 then encode `currentStates` and `histories` fetched before restart.
A restart that retains vehicle rows but loses or changes their data passes.
The real-data equality receipt remains a valid observation of the values actually
read; this code does not establish fresh post-restart data equality.

Pass: re-read current and every bounded history page after restart and compare
fresh semantics. A regression test with unchanged vehicle count but lost/changed
data must fail. Report the fresh post-restart digest, not cached inputs.

### MR-F5 — P2: the TS sync verification command succeeds on a missing no-op

[test-hub-sync-contract.mjs](../../teslatlas-sdk-typescript/scripts/test-hub-sync-contract.mjs#L61)
accepts no-op HTTP 406/503 and exits zero, emitting a partial PASS at lines 94–100.
The Mac gate requires a valid signed HTTP 200 no-op. A partial diagnostic result
must not be accepted by the documented verification command.

Pass: required no-op unavailability, invalid signatures and malformed responses
fail the gate. If a diagnostic partial mode is retained, make it explicit and
keep it separate from the completion gate. Preserve the previously successful
signed no-op observation; it does not prove the gate rejects future failures.

### MR-F6 — P2: MAC-2 lacks the requested combined runtime proof

The retained `mac2-runtime-summary-r2.json` explicitly says the receiver lane and
Edge-to-Hub fault lane are separate tests, not one continuous receiver-to-Hub
process chain (lines 58–62 and 87–89). Its SHA-256 is
`39fc465999ae699ccfe114158c4fe48e48263c38248454235ebf271d5ce5bfb3`.
The evidence is under the owner-only lab runtime
`mac2-current-source-20260920-r1/evidence/`. It proves useful delivery, ACK,
replay, failure and restart behavior. The retained runtime matrix does not show
quota/backpressure, credential rotation and status/doctor in the combined setup;
source unit checks do not replace these requested operator/runtime cases.

Pass: use one fresh synthetic event path from the pinned receiver through the
real Edge spool into the app-managed native Hub. Show durable commit before ACK,
readable projection, bounded capacity/backpressure, credential rotation and
status/doctor, plus affected restart/recovery checks. Reuse unchanged exact-source
fault evidence instead of rerunning every prior matrix.

### MR-F7 — P2: the durable handoff was internally inconsistent

Before this review, the master/runtime/task records said accepted, all six product
plans still said pending, and root authority/coordinator/launch documents said the
goal had not started. Some product `acceptance_limit` fields described historical
synthetic slices as if they limited the newer real-data result. Source HEADs alone
do not identify new dirty/untracked acceptance code.

The current read-only check also found no launchd job for the documented
`com.teslatlas.hub.development.fe85e295a83e4cbf` and no listener on 21444. This is
**current drift**, not proof the final task report was false: its transcript
verified the job running and ready at 15:48:09 UTC. The later disappearance is
unexplained by that transcript; this review did not restart it.

The binary currently at the documented shared build path hashes to `4749ad…`,
while the accepted retained process used `d74ff7…`. The transcript explains the
later rebuild overwriting the path while the old process remained running. The
app dylib now hashes to `372003…`, rather than recorded `ff5458…`; its current
identity needs reconciliation. Host free space is about 14 GiB, below the 30 GiB
heavy-build floor. These are observations, not permission to clean shared output.

Pass: retain a verified usable setup at deliberate stable artifact paths, record
source plus relevant dirty-file identity, process and on-disk identities separately,
and reconcile all active plans/status/guide against final checks. The operator's
npm command must set the pinned Node PATH: the absolute npm executable alone uses
ambient Node 26.8.2 through its shebang, while the repo requires 26.7.0.

## Disposition

Reopen the affected MAC-0/1/2/3/5 acceptance claims. Keep bounded MAC-4 HA and
Protocol/reference results and unaffected import/recovery evidence. No new HA
runtime defect was established. This review does not claim exhaustive correctness
or invalidate every test because a later source path changed.

Active root and all six product plans/status have now been reconciled by this
review. MR-F7 remains open only for final runtime/source binding and the repaired
operator handoff, not for repeating the completed document correction.

The coordinated repair sequence is in [NEXT_PHASE_PLAN.md](NEXT_PHASE_PLAN.md).
The unsent Sol/high directive is [GOAL_PROMPT.md](GOAL_PROMPT.md). Original
completion/planning bytes are preserved in the
[review archive](archive/2026-09-20-post-completion-review/manifest.json), alongside
a current changed-source inventory. Immutable receipts were not rewritten.
