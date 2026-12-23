## RESULT M01-T01
status: done
summary: All 12 REV-M01-T01 findings fixed or answered with evidence (review-r1-answers.md). The runner now classifies fenced words on parsed shell words, multi-line in full, with no allowances; rounds are mandatory per part; selections are validated up front; independence follows ruling 1.
  `part-check.sh selftest` added: 33 synthetic cases including the reviewer's four, run in mktemp -d under $TMPDIR and removed on pass.
  Audit-only on the current logs: E, K, S, M and V2 now FAIL, mostly deny-list literals in Python heredocs and python3 -c code that the first-line audit never read; it also exposes the E writer's memory-registry search (M2P-29). V2 lacks the rebase round; V1 has no m2v1g round yet.
  M coverage: the fix1 transcript holds all 345 tool uses of rounds 1 to 3.
changes: $TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh (sha256 ec3f5266...), part-checklist.md (sha256 58044c2c...), part-check-logs/ (audit-only runs), .plan/work/M01-T01/{review-r1-answers.md,evidence.md,notes.md}
verification: Done-when chain (test -s, bash -n, selftest) pass rc 0, 33 of 33; part-check.sh BOGUS rc 2 pass; audit-only E/K/S/M/V1/V2 rc 1 (expected under the new rule), independence rc 0 with note; no cargo or build run
risks: Under the strict rule every accepted historic part fails its fence audit until the manager rules on carrying over past acceptances.
  Python heredoc and python3 -c contents are scanned as plain text, so any fenced name there fails, including in guard lists.
  The anchored JSONL fence patterns (old, comparison) match test names and messages in M; this is conservative by design.
questions_for_g: How should accepted historic dispositions (M2P-29, M2P-72(d) and the guard lists) be carried? Recommend a coordinator-owned list of reviewed decisions keyed by log sha256, record and token, which the runner honours; the alternative is to leave historic parts failing and gate only new rounds.
