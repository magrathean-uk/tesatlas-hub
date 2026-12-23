## RESULT M01-T05
status: partial
summary: Required 1 and the optional step are done in 43da1e3 and e13cc44. Required 2 is blocked: the integration candidate's allow.json and pins.json match the worktree's and hold none of the needed entries.
summary: strict name-policy still reports 10 errors: 2 count mismatches, 7 missing pins (the 4 recovery-flags plus the 3 sqlite fixtures just tracked), and 1 unlisted legacy_names:: reference.
changes: tests/fixtures/catalogue-floor.sqlite, tests/fixtures/catalogue-residue.sqlite, tests/fixtures/data-backup/data/hub.sqlite (added), .gitleaksignore (2 lines removed); notes at hub/.plan/work/M01-T05/round5-notes.md
verification: shasum -c admitted-M01.sha256 66 of 66 PASS; verify-repository-layout.py PASS; verify-provenance.py PASS; gitleaks git main..HEAD PASS (no leaks); gitleaks dir . PASS (no leaks); verify-name-policy.py --strict FAIL (10 errors); cargo skipped as briefed
risks: AGENTS.md requires all three gates to pass, and name-policy fails until a manager rules on new allow.json and pins.json entries, or on lowering the two counts. Those entries are not in the integration candidate, so the M01 admission may be missing a part-level change. The M01-T05 branch has two new local commits, nothing pushed.
questions_for_g: none
