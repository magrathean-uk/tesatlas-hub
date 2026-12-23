# Brief {{TASK_ID}} - fix the runner review's false negatives (DEC-058)

## Context
- Placement: the workspace checkout, in place. M2 is `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep`. The runner `M2/part-check.sh` is installed (sha256 8131fe6ef8c0...). Contract: `M2/part-checklist.md`.
- Findings to fix: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-TOOL-PC/findings.md`, items 1 to 8, 11 and 12 (items 9 and 10 are documented limits, DEC-058 item 3). The reviewer's probes and the outcomes from the real macOS tools are in `.plan/work/REV-TOOL-PC/evidence.md` and `probe*.py`; reuse them as selftest cases.

## Task
1. On a copy, `M2/part-check.sh.next`, fix every listed item so that each probe shape where a real tool read fenced content is flagged:
   - an exclusion counts only if it covers the fenced paths under the actual search root;
   - `find -d` and other forms that defeat `-prune`;
   - `git grep` with a tree-ish, `--max-depth` and pathspecs;
   - option tables in named tools;
   - Claude `Grep` and `Glob` calls;
   - an unknown cwd is unverifiable;
   - `diff -r` and `-ruN`, `cp -R`, `tar c` and `rsync` are directory reads;
   - G1 and G3 precedence.
2. Add a selftest case for each probe shape, positive and negative, and keep every earlier case passing. Run the selftest with the session TMPDIR, and note the reviewer's observation that a TMPDIR inside the workspace trips the workspace token.
3. Document the directory-read rule and its limits in `part-checklist.md`.
4. Do not swap the installed runner: the sandbox cannot check for running audits, and the coordinator swaps. Run every part's audit-only with the candidate (`bash M2/part-check.sh.next` with `PART_CHECK_AUDIT_ONLY=1`), and report the open counts and any new records against the installed runner's counts.
5. Write `{{WORK_DIR}}/report.md`.

## Constraints
- Write only `M2/part-check.sh.next`, `part-checklist.md`, the runner's fixture and log directories, and `{{WORK_DIR}}/`. No git writes. `python3 -I -B`.

## Done when
- The candidate's selftest passes, every probe shape has a case, and the RESULT gives the per-part counts with the candidate.
