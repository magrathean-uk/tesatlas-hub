## RESULT RETRO-M01
status: done
summary: Appended "## M01" (Spend, Failures and retries, Proposed brief fixes, Keep) to .plan/RETRO.md; diff is 64 additions, 0 deletions.
summary: 90 ledger rows over 38 ids; 36 non-zero exits (14 blocked, 17 partial, 4 failed, 1 timeout); total cost_usd <cost> for Claude rows only.
summary: All 45 codex and codex2 rows have a blank cost_usd, so the spend total is incomplete.
summary: Ledger gaps: no rows for M01-T03, M01-T04 or the REV-M01-T07/T11/T13/T15/T16 reviews; M01-T06, T07 and T11 are "done" in the milestone but partial or timeout in the ledger.
changes: .plan/RETRO.md (appended section); .plan/work/RETRO-M01/notes.md (selection rule, totals, gaps)
verification: git diff --numstat .plan/RETRO.md shows 64 additions, 0 deletions (pass); no other files edited; no commit made.
risks: Cost figures exclude the codex rows, so the total is a lower bound. Failure causes for the mechanical exits (M01-T09 claude-4, REV-M01-T02, PREP-M01-T11) are not recorded in the ledger.
risks: clean-development doctor was not run: the brief forbids it, and the SessionStart hook reported a lifecycle registration failure, which needs G's attention.
questions_for_g: none
### Findings
- M01-T11 brief: name edit extents and approach budget, since the worker stopped after two CT100(q) approaches (10 attempts, 5 blocked).
- M01-T06 brief: add .gitleaksignore and provenance-manifest.json to files:, since the hook refused commits and about 50 paths fell outside the globs.
- Review briefs (REV-M01-T14h, REV-M01-T09): tell read-only reviewers to return findings in the RESULT block and name a writable scratch path.
- M01-T07 brief: require the RESULT block before the long gate runs and set a seconds budget (timed out at 9003 s with no RESULT).
