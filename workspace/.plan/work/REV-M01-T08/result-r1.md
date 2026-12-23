## RESULT REV-M01-T08
status: done
summary: verdict: changes-required
  reviewed: part-check.sh 287b8de54c98
  Dispositions reconcile correctly; the late log hash permits a synthetic bypass.
changes: none
verification: PASS - all three hashes, bash -n, 30-entry spot-check, reconciliation of 1,288 keys and 9,132 hit lines, and in-memory probes. BLOCKED - selftest at mktemp. No part tests run.
risks: Sandbox denied $TMPDIR writes, leaving selftest unverified; evidence could not be saved; race probes used in-memory file substitution.
questions_for_g: none
### Findings

- **Required change [P2]:** [part-check.sh:1281](/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-check.sh:1281) hashes the log after both auditors have read it. Replacement between those reads binds dispositions to different bytes. Make both auditors consume one immutable snapshot, derive its digest from those bytes, and reject live-log changes before acceptance. Add replacement and concurrent-append selftests.

Successful synthetic bypass cases:

- **C1 - replacement:** Audited an unreviewed read, then substituted reviewed benign bytes before hashing. The matching record, bracketed token and kind were dispositioned using the substituted digest: rc 0, dispositioned 1, open 0. Keeping the unreviewed bytes stable returned rc 1.
- **C2 - concurrent append:** Appended an uncovered read after both auditors finished, before hashing. With an empty disposition table, the runner returned rc 0 and reported one record although the final bytes contained two. Stable appended bytes returned rc 1. The underlying append race also exists in round 3.
- **C3 - case variant:** An uppercase spelling returned rc 0 with zero detected hits in both versions. This is an inherited case-sensitive matcher limitation.

Other checks passed:

- Exact-key mismatches for digest, record, token and kind remained open. Path normalisation did not bypass matching. `possible-read` returned rc 1.
- Missing/corrupt JSON, unknown classes, duplicate members, duplicate keys and count mismatches returned rc 3.
- All 25 inherited classifier functions/classes have unchanged ASTs.
- M’s 1,266 lines reconcile to 509 keys; all five mixed-class keys preserve the required precedence.

The 30 spot-checks passed. Numbers below are 1-based ordinals in the merged `entries` array:

| Part | Sampled entries |
|---|---|
| E | 1, 38, 51, 16, 2, 3, 4 |
| K | 60, 64, 65, 66, 54, 67, 68 |
| S | 70, 74, 133, 152, 172, 135, 145, 148 |
| M | 780, 995, 1086, 1115, 1147, 1198, 1230, 781 |

DEC-014 coverage verified: M fix1 r7, r268, r347, r379, r435 and fix2 r8, r64; K writer-codex r57 and writer-fix r32, r38, r40. All seven M reclassifications and four K notes match the ruling.
