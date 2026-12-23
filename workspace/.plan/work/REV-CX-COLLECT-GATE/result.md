## RESULT REV-CX-COLLECT-GATE
status: done
summary: Changes required on `20c9b95b`. One P1 and two P2 findings. The diff stays within the authorised files.
changes: `.plan/work/REV-CX-COLLECT-GATE/findings.md`, `.plan/work/REV-CX-COLLECT-GATE/progress.md`
verification: Frozen source reviewed with `git show`, `git diff` and `git grep`. `git diff --check db395b0f..20c9b95b` passed. No build or tests run in this review.
risks: Fixing the production replay wait and the hand-back read race requires changes outside the original implementation fence.
questions_for_g: none

### Findings

- **P1** `src/collection/collector/owner_supervision.rs:1856` and `src/collection/collector/fleet_supervision.rs:253`. The tick commits, then export replay waits for the same gate before checking the outbox. The next production poll can still stall until the hand-back finishes.
- **P2** `src/storage/db/import_seam_publication.rs:202`. A poll or Hub event can close a charge between the hand-back’s charge and sample queries. The stage sees the samples without their parent, fails preflight and leaves the 1.4 head refused. Delivered discoveries also change lifecycle inputs the hand-back reads. V2 claim and outbox revision checks still protect against double-committing a claimed revision or clearing newer dirty work.
- **P2** `src/collection/collector/tick.rs:1394` and `src/collection/collector/owner_supervision.rs:1970`. If a car’s first snapshot commits while the gate is busy, a restart loses the queued identity. Recovery skips cars without a v2 base, and full-snapshot outbox replay cannot publish that car while it remains absent from discovery.
