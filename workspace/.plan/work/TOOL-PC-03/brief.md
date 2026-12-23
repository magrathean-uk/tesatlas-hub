# Brief TOOL-PC-03 - fix the runner review's false negatives (DEC-058)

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
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-03/report.md`.

## Constraints
- Write only `M2/part-check.sh.next`, `part-checklist.md`, the runner's fixture and log directories, and `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-03/`. No git writes. `python3 -I -B`.

## Done when
- The candidate's selftest passes, every probe shape has a case, and the RESULT gives the per-part counts with the candidate.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT TOOL-PC-03

## RESULT TOOL-PC-03
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-03/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
