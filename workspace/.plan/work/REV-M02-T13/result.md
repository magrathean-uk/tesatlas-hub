## RESULT REV-M02-T13
status: done
summary: verdict: changes-required
reviewed: 7c80898
Four blocking findings. Previous findings 1-3 are addressed on inspected paths; finding 4 remains open.
Read-only sandbox prevented saving findings.md and progress.md; findings follow here.
changes: none
verification: PASS - frozen git diff, git show and source-path inspection, excluding unrelated main-merge changes. No builds or tests run.
risks: Runtime behaviour was not independently exercised; coordinator test results remain writer evidence.
questions_for_g: none

### Findings

1. Blocking - Exchange persistence can prevent window closure indefinitely.
   `src/auth/credential_sign_in/exchange.rs:332` checks the permit once, then synchronously runs binding creation, key publication, database commits and durability barriers while retaining it. Those operations receive no deadline or cancellation signal. `src/collection/window/supervisor.rs:151` cancels exchanges after the grace but now waits indefinitely for their permits to disappear. A stalled storage operation can therefore retain Closing and the host claim beyond the required 60 seconds. The added test pauses before the final check, leaving this case uncovered.
   Required fix: make persistence waits deadline-aware and cancellable, with a safe committed-or-refused outcome and no late writes after handback. Cover a stall after the final permit check and demonstrate closure within the existing grace.

2. Blocking - Discovery can retain custody indefinitely and configure cars after handback.
   `src/auth/credential_sign_in/discovery.rs:130` immediately drops its preflight permit. The list's separate permit ends before local configuration finishes. The new call at `src/collection/collector/fleet_setup.rs:332` reaches `src/collection/collector/authentication.rs:1814`, whose publication-gate acquisition retries indefinitely (`src/storage/db/maintenance.rs:8`). This wait has no window cancellation. Setup retains the vault and custody meanwhile, preventing collector restart; Closing can finish because no exchange remains counted. Once the gate becomes available, configuration continues after closure.
   Required fix: retain window authority through discovery persistence, cancel bounded waits on closure, and recheck authority before mutations. Test publication-gate contention across expiry, proving custody release and no subsequent configuration writes.

3. Blocking - A failed discovery can leave cars configured.
   `src/collection/collector/fleet_setup.rs:332` and `:336` route discovery through helpers that perform separate committed mutations. `src/collection/collector/projection.rs:522` stores car settings before further fallible materialisation and publication. A later failure returns `discovery_failed` despite configured cars remaining. With `--all-vehicles`, failure partway through can leave only part of the selection configured. Setup then releases custody and can restart collection on that partial result.
   Required fix: commit the selected configuration atomically, preserving existing configuration on failure. Treat publication after a successful configuration commit as explicit pending aftercare if necessary. Inject failures after the first car and after settings persistence.

4. Blocking - Conflicting duplicate vehicle identities are accepted.
   The new discovery path at `src/collection/collector/fleet_setup.rs:332` relies on `src/api/owner_api.rs:663`, which checks the envelope count and individual records but not inventory-wide identity uniqueness. The ambiguity check only compares against existing cars, so it does nothing on a fresh Hub. The all-cars helper then silently deduplicates by EID at `src/collection/collector/fleet_setup.rs:1458`; explicit selection takes the first matching EID. Two otherwise valid records sharing an EID but carrying different VINs can therefore configure an arbitrarily selected identity.
   Required fix: validate the complete list for conflicting EID, stream-id and VIN mappings before any mutation. Refuse inconsistent inventories with `discovery_answer_invalid` and test both explicit and all-car selection.

No additional defect found in host restriction, vault-pair selection, resume generation binding, secret-safe reporting or targeted binding deletion. The deletion addresses only its attempt UUID; successful pair replacement consumes that binding transactionally, and no pair deletion cascades from it.

No copied/adapted-code or foreign attribution markers found in the reviewed additions. TeslaMate source was not opened.
