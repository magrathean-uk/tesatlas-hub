## RESULT REV-M01-T09
status: done
summary: verdict: changes-required
  reviewed: part-check.sh 5f77cfcee510
  Diff matches intended scope; no existing checks loosened. Synthetic probes expose three read-detection gaps and one unsupported argument-shape miss.
changes: none
verification: PASS supplied SHA256 hashes, baseline diff, bash -n, dispositions loader, additive-entry comparison and 10-entry spot-check; 18 in-memory probes completed; selftest blocked at mktemp.
risks: Sandbox denied $TMPDIR creation, preventing selftest completion; probes exercised the unchanged classifier and shared cross-check in memory, without the runner's snapshot/output stage; review evidence is retained in this reply because filesystem access is read-only.
questions_for_g: none
### Findings
- F1: Wildcard operands can read fenced paths without a hit. Both classifiers return zero hits, with matching record counts and no parse errors. Unresolved wildcard read operands should fail closed or be checked against fenced targets.
- S13 synthetic: CommandExecution reads module 3 with the final character of its directory name replaced by `?`. Zero hits.
- S14 synthetic: CommandExecution reads the workspace status file with the final character of the workspace directory name replaced by `?`. Zero hits.
- F2: audit_codex at runner line 1398 ignores turn_context cwd. A relative read can therefore pass despite its workspace location being recorded in the rollout.
- S15 synthetic: turn_context.payload.cwd names the workspace; the following exec_command has cmd `cat .plan/STATE.md` and omits workdir. Both classifiers return zero hits. Track the recorded cwd when resolving subsequent relative operands.
- S16 synthetic: exec_command arguments contain an input object holding cmd for a module read. Both classifiers return zero hits. This is an unsupported argument shape, so it does not establish a valid exec_command read; report or reject unparsed tool-call argument shapes.
- The other 14 probes detected uppercase paths, dot and repeated-slash normalisation, shell-variable joining, module and workspace cwd/workdir, file_path, command arrays, ANSI quoting and JavaScript tool calls.
- DEC-016's interpreter residual does not explain S13-S15. DEC-019's infrastructure ruling does not cover these synthetic reads.
- Baseline 558f6f0a8743 verified. Diff contains only comments, the four added JSON-family patterns and eight tests.
- All 1,323 earlier disposition entries are byte-for-byte equivalent as parsed objects; exactly 30 entries were added.
- Spot-check: new-entry ordinals 1, 4, 7, 8, 12, 13, 20, 21, 25 and 27, covering fix1 records 193, 194, 200, 233, 272, 305, 352, 359, 516 and fix2 record 123.
- All ten log digests and record tokens match. Exclusions, checks over owned files, interface-sheet lookup, code literals and report prose support the recorded classes. Referenced identifiers and module paths occur in the approved interface sheet.
- No disposition defect found in the sample. Repair the detection gaps and add regression cases before approval.
