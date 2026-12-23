# M01-T01 round 2 - answers to REV-M01-T01 (Codex, changes-required)

Lab files: `$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh` (sha256 ec3f52661ec8a5ff93ce889bee3c0e0330a8b7e84a0ba7a04d9100360ca01f3a) and `part-checklist.md` (sha256 58044c2ce9e04f28ee6960ddd2d8feb4e8c201179f43b24246086612af64e9ec). Selftest: 33 of 33 cases.

1. S audit omission - fixed: `part-S/addition/OUT.json.log`, `OUT2.json.log`, `OUT3.json.log` are mandatory S rounds in the runner and the checklist; they now audit (1,196, 138 and 76 records) and carry real hits under the new rule.
2. S count provenance - fixed: checklist reads "25 from the frozen selector record plus four addition tests" (= 29) and suffix 2; executable counts unchanged.
3. M audit command - fixed: the checklist gives `part-check.sh M` plus a per-transcript loop for the seat tool cross-check (one transcript per call).
4. M audit coverage - answered with evidence: fix1 transcript 554347d9 contains all 345 tool-use ids of round-3 session 03591ba8, whose first 266 are continuation b8dbc89d (which references the round-1 tool-result file); so the fix1 audit covers rounds 1 to 3. Round 1's own file d2d4f62a is not on disk; its uses are covered through that prefix (inference). Recorded in the checklist M section.
5. Text allowance hides `cat -- '!fake_tesla.rs'` - fixed: text allowances removed; exclusions are recognised only as parsed exclusion-option values of rg, grep or find. Selftest case "text: cat -- !fake_tesla.rs" fails as required.
6. JSONL `[*]/*` allowance - fixed: `--allow` removed; transcripts and rollouts go through the same parsed classifier. Selftest: `cat '*/fake_tesla.rs'` fails as text, Claude transcript and Codex rollout.
7. Multi-line commands - fixed: a Codex exec record runs from the line after `exec` to the status line or next marker and is parsed in full (heredoc bodies, comments and unparseable text count as plain text). Selftest "text: multi-line command" fails. On real logs this exposed the E writer's memory-registry search on line 4 of its first command (M2P-29), invisible to the first-line tool.
8. Missing mandatory rounds - fixed: every part lists named rounds, each must match at least one log; alternatives within a round are formats. Selftest: missing glob round and missing explicit file both fail. V2 now fails for the absent rebase round.
9. Empty independence selection - per manager ruling 1: no `ind-*` keeps exit 0 with a note; once one exists every area must pass, and a zero-test selection (validated up front, also in audit-only mode), an empty writer-logs directory or a missing spec fails. Selftest covers all four.
10. Retirement inventory - fixed: postimages `{a6,a6b,s3}` of the prep, repair1 and redesign1 packages are listed as retired copied drivers.
11. Repair packet controls - fixed: repair1 `build-control.py`, `controller-input.json`, `baseline-map.json` and `extract-qd-metadata.py` (plus its runner files) are listed as retired.
12. Mediator - fixed: `$R/qd-control-redesign1/package/build-control.py` is named as the per-child completion mediator (its docstring), loaded, closure-listed and sha256-pinned by `qd-control-runner.py` in the same package.
