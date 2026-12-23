## RESULT REV-M01-T09
status: done
summary: verdict: changes-required
  reviewed: part-check.sh 9eca0d5774c8
  S13-S16 regressions pass, but four further synthetic cases escape detection. Last-round findings require the manager's ruling.
changes: none
verification: PASS bash -n, supplied hashes, baseline diff, additive dispositions check, 10-entry spot-check and 19 in-memory probes; selftest blocked at mktemp.
risks: Sandbox denied $TMPDIR creation; probes covered classifiers and shared reconciliation, excluding snapshot/output stages; durable evidence could not be written under the read-only sandbox.
questions_for_g: none
### Findings
- F1 partly fixed: S13 and S14 now hit. However, GLOB_SPELL=3 at runner line 365 introduces an unauthorised literal-spelling floor. The brief requires a hit whenever a fenced path could match.
- S17 synthetic: exec_command cmd `cat src/auth/so*.rs` returns zero hits, allowing a glob matching module 1.
- S18 synthetic: exec_command cmd `cat src/auth/le*/mod.rs` returns zero hits, allowing a glob matching module 2.
- F2 partly fixed: S15 now hits; session cwd, relative workdir and direct relative-path controls also work. JavaScript calls still ignore their literal workdir.
- S23 synthetic: turn cwd `/x/hub`; js function_call code `await tools.exec_command({cmd:"cat source_db/mod.rs",workdir:"/x/hub/src/import"})` returns zero hits despite resolving to module 3.
- S16 partly fixed: the original nested input object now produces real and unverifiable hits; its benign counterpart produces unverifiable. Other unsupported shapes remain silently accepted.
- S24 synthetic: exec_command arguments `{"input":"cat src/auth/legacy_owner_credentials/mod.rs"}` return zero hits. This establishes an unsupported-shape miss, not a valid exec_command read.
- S17, S18, S23 and S24 also return zero after shared-tool reconciliation; call counts agree and neither classifier reports malformed JSON.
- Other probes detected uppercase and normalised paths, bracket spelling, workspace globs, recorded cwd, relative workdir and direct path arguments. Non-fenced cwd and glob controls passed.
- Baseline 558f6f0a8743 verified. Round 2 extends beyond the original four patterns and tests into the authorised glob, cwd and argument-shape repairs. No unrelated loosening identified.
- All 1,323 previous disposition entries remain identical; exactly 30 M entries were appended.
- Spot-checked new-entry ordinals 1, 4, 7, 8, 12, 13, 20, 21, 25 and 27 against fix1 records 193, 194, 200, 233, 272, 305, 352, 359, 516 and fix2 record 123.
- All ten digests and record tokens match. Exclusions, code literals, searches over owned files, interface-sheet lookup and report prose support their classifications. No sampled disposition defect found.
- Remove or explicitly rule on the glob floor, honour JavaScript call workdirs, and fail closed on unsupported string input shapes before approval.
