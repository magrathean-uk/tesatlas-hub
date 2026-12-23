# Coordinated Mac repair directive

Revision: 2026-09-20 after [completion review](POST_COMPLETION_REVIEW.md).
State: **DRAFT_NOT_SENT**. GPT-5.6 Sol/high coordinates; normally one Hub worker and
one bounded consumer worker run alongside it. One writer per repository, Hub owns
shared runtimes. Use Luna only for mechanical evidence checks. No broad re-audit.

## MR-0 — establish the actual starting point

Read authority, the review, runtime manifest and assigned product PLAN/STATUS.
Preserve all existing code and acceptance evidence. The six main HEADs have not
advanced; substantial implementation and new files are uncommitted. The
[review source snapshot](archive/2026-09-20-post-completion-review/review-source-snapshot.json)
records the reviewed changes, not retrospective build provenance.

Recheck runtime ownership, exact launchd label/listeners, binary/app paths and disk.
The review found no 21444 job/listener and roughly 14 GiB free; the previous task
had verified it running at 15:48:09 UTC. Do not assume why it stopped or manipulate
the unrelated provisional 21443 service. Reconcile the existing HA guest and forwards
without disturbing other tasks. Keep Keychain/Touch ID/signing entirely out of scope.

Before a heavy job, recover at least 30 GiB through proven inactive reproducible
output only, respecting source/data/receipt exclusions and the shared lock. Prefer
retained artifacts and focused checks. Do not delete unique rollback/evidence/private
data or make a new guest. Choose stable final runtime artifact paths so rebuilding
a shared target does not silently change the next restart's binary.

Pass: one truthful owned runtime/source map and a safe bounded implementation path.

## MR-1 — repair native Hub behavior and managed composition

First close MR-F1: successor import must not overwrite a live-created drive sharing
its numeric ID. Add a realistic colliding-ID regression and preserve live data,
import ownership/provenance and failure atomicity. Cover the affected successor,
unchanged and legacy materialisation paths; inspect related IDs only where the same
collision mechanism applies. Use synthetic data and do not rerun remote capture.

Close MR-F2 with local Legacy adapter emulation: same VIN/new provider EID must
retain internal identity and user settings through implicit single, explicit and
batch setup. Cover disabled/non-default settings and ambiguous inventory. Do not
use real accounts or commands.

Close MR-F3 by making the existing source-run control app manage fresh standalone
and optional local Edge configurations. An ordinary empty/import-only setup must
not require fabricated vehicles or test fixture seeds. Separate fixture limitations
from the actual source-run mode as needed, preserving production admission and
strict TLS/private ownership. The same app must Start/Stop/Restart the chosen Hub
configuration and report startup failures accurately. Test unsafe configuration
rejection as well as success. Keep installed-service/package behavior intact.

Close MR-F6 using the pinned receiver → encrypted Edge spool → app-managed native
Hub path. Prove one durable readable projection, commit-before-ACK, bounded
quota/backpressure, credential rotation, status/doctor and restart/recovery. Reuse
unchanged fault-test evidence for other cases with exact source/contract bindings.
No public listener or vehicle producer is authorized; use fresh synthetic input.

Pass: standalone and optional ingestion work under the actual operator control path,
with identity/settings preserved and no weakened trust or lost data.

## MR-2 — make acceptance checks decisive

Swift: fetch fresh current/history after restart and compare full canonical semantics.
A fake/restarted backend with the same vehicles but missing or altered data must fail.
Do not write a cached pre-restart snapshot as recovery proof.

TypeScript: the Mac sync gate requires valid signed 200 manifest/no-op and matching
pack bytes. HTTP 406/503, invalid signatures and malformed required responses must
fail. A diagnostic partial mode may remain only if explicit and separate from the
gate. Add focused negative regression tests and run the affected checks once.

Protocol rich/current-Hub/compatibility/Edge contracts remain distinct. Retain valid
reference coverage. HA has no established new runtime defect; only repeat affected
connection/data/restart behavior against the final managed Hub. Avoid package,
platform or protocol expansion. Consumer workers must not restart the shared Hub.

Pass: each repaired gate detects its demonstrated false-positive case and passes
against the correct final runtime.

## MR-3 — integrate, retain and hand off

Use one fresh owned synthetic cohort and final source selection. Run Hub alone,
then the optional Edge/receiver and HA paths; show consistent TS Node/strict-NSS
browser/Swift/HA views of their supported fields. Coordinate one controlled restart
and recovery check with fresh post-restart reads, strict auth/TLS and the repaired
sync gate. Reuse the accepted real-data import/recovery receipt for unchanged
assertions; do not reacquire data or silently reuse closed credentials. If a code
change invalidates a real-data assertion, identify exactly which assertion and
request only the additional input/authority required after ready work is complete.

Retain the usable owned setup deliberately, with private secrets and no unsolicited
monitoring. Verify its current process/listener, launched artifact, next-restart
artifact and source identity. Record actual commands and data/log locations, scoped
trust, pairing, opt-in components, failure recovery and sample-data labels. The
operator guide should be sufficient to repeat these paths without hidden harness
knowledge. Fix the pinned Node PATH in its command.

Have one independent Sol/high reviewer check the repairs and final handoff. Update
root and all six product plans/status together. Preserve original receipts and the
previous goal's completed record; distinguish old accepted slices from current
aggregate status. Use existing authority for validated source-only commits/pushes
to the six existing repositories, selecting files explicitly and verifying remote
heads. Exclude caches, generated outputs, private inputs and credentials. Root plans
remain local where the workspace Git indirection is unusable; do not repair it here.
No CI, releases, tags, binary publication, signing or packaging campaign.

Pass: all MR findings closed with traceable focused evidence, source saved accurately,
and the working Mac setup available to the owner. Mark the new native goal complete
only after this passes. Packaging, broader F0–F7, old OS floors, app/ and Viewer remain
outside the directive.
