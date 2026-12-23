## RESULT TRIAGE-HUB
status: done
summary: 25 take, 3 take-after-fix (#302, #271, #272: hosted XCTest never run), 2 close (#273, #284: Debian packaging, built after the Mac Hub).
summary: Blockers without a PR: 28 in total, 20 in shipped code (10 public issues, 10 private) and 8 in retired edge/ and sdk-swift/.
summary: #278 (terrain cache quota deletes unrelated files, severity critical) is missing from review-blockers.md. #185 is the only blocker with a PR (#302).
summary: Integration is 5 batches. Only batch 1 needs a fresh review, for #302 and #271, which have no independent review and were only build-tested.
changes: .plan/work/TRIAGE-HUB/triage.tsv, .plan/work/TRIAGE-HUB/blockers-without-pr.md, .plan/work/TRIAGE-HUB/batches.md, .plan/work/TRIAGE-HUB/progress.md
verification: git rev-parse, merge-base, diff and merge-tree (base-to-head and 6 overlapping pairs): pass. No builds or tests run, as briefed.
risks: File paths for most blocker issues are guesses from titles (marked ~ in blockers-without-pr.md); the issue bodies were not fetched.
risks: Most take PRs were proven on Linux only (Hub 03, 05, 08, 09 and others), not on the Mac. Run the full quick gate after each batch; baseline SDK typecheck exit 2 and SDK tests exit 1 are expected.
risks: Closing #273 and #284 leaves issues #145 and #147 open until the Linux goal, and #272 adds labels with English fallbacks only.
questions_for_g: none
### Findings
- Output folder: .plan/work/TRIAGE-HUB/
- triage.tsv: 30 rows, 15 columns. The reason and gate-receipt columns carry the per-PR detail.
- blockers-without-pr.md: 28 findings, split by shipped versus retired package, with size estimates.
- batches.md: batch 1 is #302, #271, #272 (blocker first, review needed). Batch 2 is #305, #298, #277, #290, #293, #294, #288, #283. Batch 3 is #285, #297, #296, #291, #299, #286, #287, #274. Batch 4 is #304, #300, #303, #295, #276, #301, #292, #275. Batch 5 is #289.
- #303 must be rebased onto #299, and #295 onto #291; re-run each regression after the rebase.
