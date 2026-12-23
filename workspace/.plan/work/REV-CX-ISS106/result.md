## RESULT REV-CX-ISS106
status: done
summary: Verdict changes required. Eight P2 findings and no P1 findings. Reviewed the requested three-dot diff at 4fdd2138 from merge base a57b78d5.
changes: .plan/work/REV-CX-ISS106/findings.md, .plan/work/REV-CX-ISS106/progress.md
verification: Frozen source review with git show, git diff and git grep completed. Report checks passed. Commit ancestry check confirmed the supplied endpoints diverge. No build or test rerun.
risks: none
questions_for_g: none

### Findings

- **P2** `hub/src/collection/collector/owner_supervision.rs:2165` Losing admission after the sync claim can still leave a durable rebase request that the supervisor acts on.
- **P2** `hub/src/storage/db/v2_lineage_rebase.rs:451` A stop during candidate readback can still commit the swap and clear the request.
- **P2** `hub/src/sync/hub_pack/lineage_fold.rs:983` Running out of scratch space while decoding a healthy pack permanently refuses that head. Freeing space and restarting leaves the mutation queued.
- **P2** `hub/src/storage/db/v2_lineage_rebase.rs:411` The fixed fragment target refuses a valid 512-pack history whose rows fit in 256 larger packs within the wire limits.
- **P2** `hub/src/sync/hub_pack/lineage_fold.rs:615` Rebasing a schema-2.0 base adds a default settings row absent from the served lineage. The readback and test oracle both include the added row.
- **P2** `hub/src/storage/db/import_finalization/lineage_retirement.rs:452` For a vehicle whose only seam evidence is a settings-only live span, rebase removes the import replacement fence. A subsequent capacity-exhausted import can select a source-only replacement.
- **P2** `hub/src/storage/db/v2_lineage_rebase.rs:212` The due probe follows a symlinked catalogue and reads requests from a path the standard opener rejects.
- **P2** `hub/src/storage/db/v2_lineage_rebase.rs:897` A missing or truncated served pack fails the pack-count preflight and is deferred indefinitely. The worker never reaches the durable damage refusal.
