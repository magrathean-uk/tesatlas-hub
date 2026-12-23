# Brief PREP-M05-T03-12 - prepare M05-T03 for area 12 (charger type): stubbed mirror, audit spec and the clean writer's brief

## Context
- Placement: the workspace checkout, in place. LAB is `/Volumes/4TB/dev/lab/teslatlas-v7`; M2 is `LAB/v7/G2-4/M2-prep`. Hub is `/Users/owner/dev/source/teslatlas-service/hub`, read-only, at commit `fadcafc` (`git -C ... show` or `git archive`; never change its HEAD, index or branch).
- You are the dirty-side preparer. You may read hub code, including the area's current code. You never write clean-side code, and nothing you hand to the clean writer may quote the removed code.
- Criteria: the blocks "### M05-T03", "### M05-T04" and "### M05-T06" and the Definition of Done in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M05-independence.md`. Rulings: DEC-011, DEC-044, DEC-047 and DEC-050 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- Inputs:
  - the sheet `LAB/v7/independence/cleanroom/sheets/12-charger-type.md` (sha256 c608d57e8a32...) and `INDEX.md`;
  - the runner `M2/part-check.sh` (its `independence` part: one `LAB/mirrors/ind-<area>` per area, `<area>/part-check.spec`, `<area>/writer-logs/`) and its contract `M2/part-checklist.md`.
- Models for the method: the V1 preparation in `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M01-T02/` (stubbed mirror, identity base record, `fence-scan.py`, pinned read-fence paths); `LAB/v7/G2-4/tools/m-snapshot.py` and `place-inputs.py`; the V1 writer brief `.plan/work/briefs/M01-T02.md`.

## Task
1. Build the stubbed mirror `LAB/mirrors/ind-12` from hub `fadcafc`:
   - remove exactly the area's code named in the sheet's hub paths (the charger-type rule and its callers' selection, the R12-3 comment, the C2 replacement's wiring point), and replace each body with an unavailable stub that compiles;
   - keep every public signature the sheet names in its Kept names;
   - keep or stub the area's existing tests as the sheet's equivalence list says.

   Build a matching pristine base, and an identity base record in the format `fence-scan.py` reads. Record every stubbed extent (file, line range, why) in `M2/ind-12/stub-map.json`, without content.
2. Write `ind-12/part-check.spec` for the runner's independence part, with:
   - the focused selection (the sheet's equivalence tests by name);
   - the expected counts;
   - the pinned read-fence paths: the hub repository, its history, every other mirror, and the M05-T06 findings files;
   - the writer-log location.

   Then run `PART_CHECK_AUDIT_ONLY=1 M2/part-check.sh independence` and `M2/part-check.sh selftest`; both pass.
3. Run `cargo check --locked` on the stubbed mirror under `/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh` with the lab's `v7/G2-4/tools/run-mirror.sh`, retrying on exit 75. It must compile. Record the warnings baseline.
4. Write the clean writer brief `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M05-T03-12.md` in the Plan Creator brief format. It contains:
   - the engine: Codex `gpt-6.1-sol` xhigh through the shim, cwd and `-C` in `ind-12`, launched under `run-job` into `M2/ind-12/writer-logs/round-1/` (a mirror is not a git repository; see how `.plan/work/M01-T04/launch.sh` launches);
   - the writable roots;
   - the read fence;
   - the task: implement from the sheet, run the equivalence tests, mutants on changed lines, one fix round, fence audit zero;
   - the report schema and the RESULT.

   Quote no removed code.
5. Write the review brief `.plan/work/briefs/REV-M05-T03-12.md` for M05-T06's per-area comparison review: Opus spec, tests and comparison lenses plus a Codex lens. Upstream copies follow DEC-031 and DEC-044, made only while no clean-side writer runs.
6. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M05-T03-12/plan.md` with:
   - the steps you ran and their outputs (paths and hashes);
   - the M05-T04 admission steps for this area (the hub paths and the provenance-manifest classification);
   - the overlaps: area 12 shares no file with V1, V2 or the held EKMS branch, but M03-T03 (storage cost fixes) may touch the importer later. Recommend an order.

## Constraints
- Write only `LAB/mirrors/ind-12/**`, `M2/ind-12/**`, the two briefs, `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M05-T03-12/` and the runner's own log directory. Never edit `part-check.sh`; if it needs a change, describe it in `plan.md`.
- No git writes anywhere. No network. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1. Quote no code in plan files or briefs.

## Done when
- `ind-12` compiles, the independence audit-only run and the selftest pass, both briefs exist, and the RESULT gives the mirror and pristine tree hashes, the stub-map count and the recommended order.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT PREP-M05-T03-12

## RESULT PREP-M05-T03-12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/PREP-M05-T03-12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
