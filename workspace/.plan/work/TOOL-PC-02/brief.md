# Brief TOOL-PC-02 - runner features for independence areas: own paths, pending areas, per-area fences, writer-log location (DEC-055)

## Context
- Placement: the workspace checkout, in place. M2 is `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep`. Runner: `M2/part-check.sh` (as changed by TOOL-PC-01; read `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-01/report.md` first). Contract: `M2/part-checklist.md`.
- The four gaps G1 to G4 and their proposed changes are in section 4 of `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M05-T03-12/plan.md`. The first area is `LAB/mirrors/ind-12`, whose spec is `ind-12/part-check.spec`. Rulings: DEC-011, DEC-030, DEC-054 and DEC-055.

## Task
1. On a copy, `M2/part-check.sh.next`, implement G1 to G4 as plan.md proposes:
   - G1 `own|<path>` spec lines: a hit whose only fenced tokens name an own path, and which reads or writes only under own paths, is not a hit for that area. Any other fenced token still is.
   - G2: a `PENDING` marker means pending, reported, not failed.
   - G3 `fence|<regex>` spec lines: added to both families for that area only.
   - G4: also read `M2/ind-<area>/writer-logs/*/` rollouts.

   Document the spec lines in `part-checklist.md`, which you may edit for this purpose.
2. Selftests for each feature, positive and negative. Keep all earlier selftests passing.
3. Add the `own|` and `fence|` lines plan.md lists to `ind-12/part-check.spec`, and a `PENDING` marker in its writer-logs.
4. Swap atomically when no `part-check.sh` process runs, keeping `part-check.sh.before-tool-pc-02`. Re-run the selftest, and `PART_CHECK_AUDIT_ONLY=1` for `independence`, E, K, S, M, V1 and V2. Report the open counts; none may rise because of this change.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-02/report.md`.

## Constraints
- Write only the runner (by the swap), `part-checklist.md`, `ind-12/part-check.spec`, its `PENDING` marker, the runner's fixture and log directories, and `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-02/`. No git writes. `python3 -I -B`.

## Done when
- The selftest passes, including the new cases. The independence audit-only run reports area 12 as pending, not failed. The RESULT gives the per-part open counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT TOOL-PC-02

## RESULT TOOL-PC-02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/TOOL-PC-02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
