## RESULT REV-M01-T01
status: done
summary: verdict: changes-required
  reviewed: part-check.sh 4fb26240d030
  Both supplied hashes match, including after verification.
changes: none
verification: PASS hashes; PASS bash -n (rc 0); PASS BOGUS usage check (rc 2); synthetic fence cases reproduced; M checklist audit command returned rc 2. No parts, builds or cargo run.
risks: Runtime test bindings remain unverified; V1 mirror and V2 fixture feature are absent. Required clean-development doctor returned rc 1 for GUI environment, DerivedData and lifecycle-lock failures; no repairs made.
questions_for_g: none
### Findings

Paths below are relative to `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/`. R means `/Users/owner/dev/machine/records/teslatlas-service/development-20261107`.

- **S audit omission - part-checklist.md:24; part-check.sh:84.** The list excludes `part-S/addition/OUT.json.log`, `OUT2.json.log` and `OUT3.json.log`. These contain 1,196, 138 and 76 exec records; the first and third contain fence hits. Fix: include all three addition-writer logs in the checklist and runner.
- **S count provenance - part-checklist.md:23.** The frozen selector record contains 25 S tests and two suffix tests; the addition contains four S tests. Fix “27 frozen plus the 2-test addition” to “25 frozen plus four addition tests”. The executable counts, 29 S plus two suffix, are correct.
- **M audit command - part-checklist.md:31.** Brace expansion supplies both transcripts to a tool accepting one transcript. The displayed command reproduced a usage error, rc 2. Fix: provide a loop invoking the auditor once per transcript.
- **M audit coverage - part-checklist.md:31; part-check.sh:90.** Only fix1 and fix2 transcripts are audited. The original round’s transcript is absent, with only its historical audit retained. Fix: recover and audit that transcript, or explicitly report incomplete re-audit coverage instead of a complete clean fence result.

- **Text allowance hides a real read - part-check.sh:222.** Synthetic command `cat -- '!fake_tesla.rs'` was classified as an exclusion glob, rc 0. This names a literal file, not an exclusion argument. Fix: recognise exclusions through parsed command and argument semantics, or use narrowly reviewed exceptions.
- **JSONL allowance hides real hits - part-check.sh:267.** Synthetic `cat '*/fake_tesla.rs'` produced one Codex fence hit without the allowance and zero with `--allow '[*]/*'`; the seat auditor also suppresses that token. A literal directory named `*` makes this an actual read. Fix: remove the blanket allowance and validate genuine exclusion arguments.
- **Multiline commands escape auditing - part-check.sh:218.** An exec record containing `/bin/zsh -lc 'printf ok` followed by `cat mirrors/m2base/src/lib.rs'` reports one exec, zero hits and reclassifier rc 0. Only the first command line is inspected. Fix: audit complete structured commands, including subsequent lines.
- **Missing required rounds are silently skipped - part-check.sh:245.** The current V2 writer-v2a glob matches five logs while the required rebase glob matches zero; the combined nonempty list passes the presence check. Removing M’s fix2 transcript similarly leaves fix1 sufficient. Fix: require a match for each mandatory round, while permitting alternative transcript formats within a round.
- **Empty independence selection succeeds - part-check.sh:322; part-checklist.md:50.** No `ind-*` mirrors currently exist; this branch returns rc 0 without any selection. Fix: return non-zero for an empty independence selection, consistent with the requested zero-selection rule.

- **Retirement inventory incomplete - part-checklist.md:54.** Copied drivers also exist under both `qd-isolated-control-source18-prep/package/postimages/{a6,a6b,s3}` and `qd-isolated-control-source18-repair1/package/postimages/{a6,a6b,s3}`. Fix: explicitly retire those copies.
- **Repair packet controls omitted - part-checklist.md:55.** The repair1 package’s `build-control.py`, `controller-input.json`, `baseline-map.json` and `extract-qd-metadata.py` exist but are omitted from the controller/extractor inventory. Fix: list them as retired.
- **Mediator misidentified - part-checklist.md:57.** The redesign package’s `build-control.py` explicitly implements the per-child completion mediator. Fix: identify that file and its relationship to `qd-control-runner.py`, replacing the inference that the mediator lives only inside the runner.

E and K: no part-specific errors found. V1’s 43 selectors and four C5 selectors match the records; its future mirror path is consistent with M01-T02. V2’s declared 23/29/9/7 accounting and selector keys match the briefs, subject to the unresolved runtime bindings above. The changed-lines mutant scopes and review lenses otherwise match the recorded responsibilities.

Every explicitly named retired and retained path checked exists; M2P-249’s grants contain seven records. PART is allow-listed, execution arguments are quoted without eval, and no BSD compatibility defect was found. Direct runner writes target `part-check-logs/`; no deletion command was found. Test subprocess failures, zero tests and count mismatches produce non-zero by inspection.
