## RESULT REV-M05-R5
status: done
summary: Decision is `partial`: no independent comparison review covers every row-5 unit at an input f576e79 admitted unchanged.
Row 5 is three units: C3 (collector cadence), C4 (stream), C5 (auth fuse and refresh). f576e79 touches all three.
Of the three units, only C5 has a comparison review (`C5-review-upstream`). It is independent, was run on 13 October 2026 before the fix rounds, and records no tree hash.
All earlier changes_needed items closed through fix reports plus Opus and Codex re-checks, except one.
changes: `.plan/work/REV-M05-R5/receipt.md` (written; `test -s` passes)
verification: `test -s receipt.md` pass; every other check was a read-only `git show/log/diff`, `ls`, `grep` or JSON read, none failed
risks: The row stays open until a fresh comparison review runs on the f576e79 tree.
risks: The final admitted-tree check (Codex precommit, bf076937) ended changes_needed.
risks: The 3 surviving mutants M24, M25 and M27 and the carried limits in work order section 11 are accepted by ruling, not review.
questions_for_g: none

### Findings
Receipt status by unit:
- C5: the comparison review is stale (pre-fix tree, no hash). Correctness approvals exist on later trees: Opus and Codex on fix4, Codex on fix5.
- C3: no comparison receipt. Correctness approval only, from round 3 plus fix passes.
- C4: no comparison receipt. Round 3 Opus approved, and Codex round 3 closed R01 to R12.

Open items:
- O1: C3 and C4 have no comparison review at all; C5's is on a pre-fix tree with no hash.
- O2: Codex's last check (`B2-proof2/precommit-20261019/codex-check.md`) raised a medium finding on the R3-LIVE-HEALTH equivalence claim. It was closed only by a coordinator ruling, with no re-review.
- O3: no record that the bf076937 state-hash and the f576e79 git tree (67993019) are the same content, so linkage rests on the commit message.
- O4: the three surviving mutants and the carried limits.

Closed by approvals, details in `receipt.md` section 3:
- `C5-fix`: closed the C5 test and spec findings to round 2.
- `B2-codex-fix`: closed Codex R01 to R12; Codex round 3 approved.
- R3 fix passes 1 to 5 (`B2-fix/R3/`): closed round-3 items; Opus and Codex approved fix4, Codex approved fix5.

Report: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-R5/receipt.md`
