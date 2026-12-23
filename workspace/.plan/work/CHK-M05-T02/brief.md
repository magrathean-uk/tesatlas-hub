# Brief CHK-M05-T02 - independent check of the five M05 interface sheets before any clean writer sees them

## Context
- Placement: the workspace checkout, in place, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/`. Hub: `/Users/owner/dev/source/teslatlas-service/hub`, read at commit `fdf932b` with `git -C ... show/grep` only. Never change its HEAD, index or branch.
- Sheets: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/` (`b-cli-config.md`, `d-rust-residue.md`, `e-stored-names.md`, `11-latest-position.md`, `13-sync-pack.md`, `INDEX.md`). The writer's evidence is in `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/` (`evidence.md`, `notes.md`, `areas.json`, `sheet-conventions.md`, `sheetcheck.py`).
- Criteria: the blocks "### M05-T02" and "### M05-T03" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M05-independence.md`. Area scope: `.plan/work/M05-T01/gap-list.md`, with the corrections in `.plan/work/CHK-M05-T01/check.md`.
- Why this check: a clean writer will rewrite each area from its sheet alone. Two sheets (11, 13) were drafted by subagents and reviewed only section by section.
- You wrote none of the sheets and none of the hub code.

## Task
1. No code: write your own checker under `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/`; do not reuse `sheetcheck.py`. It reports, per sheet:
   - shared runs of 6 or more consecutive code tokens with the area's hub files;
   - verbatim string literals of 12 or more characters from those files;
   - SQL statements, or statement fragments of 5 or more tokens.

   Names in each sheet's "Kept names" list are excluded. Expected: 0 everywhere.
2. Completeness, per sheet:
   - every hub path that the gap list and check name for the area is covered;
   - every public entry point in those paths appears (CLI verb, config key, stored name, wire field, public function at a module boundary);
   - error cases match the code's real failure paths;
   - every hub test named in the equivalence list exists at `fdf932b`.

   List each gap with the hub path:line that shows it.
3. Design choices: list every rule a sheet adds beyond current behaviour (for example (e)'s rename, refusal and rollback rules, and (b)'s alias and warning behaviour). Mark any that changes user-visible behaviour, persisted data or an owner-protected file.
4. Confirm or refute each contradiction in `.plan/work/M05-T02/notes.md`, with path:line.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/check.md`, with a per-sheet verdict: `ready`, or `fix-needed` with numbered items, each giving the sheet line, the problem and the required change.

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/`. No builds, no test runs, no git writes. Quote no code in `check.md`: cite path:line and names only. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1.

## Done when
- `test -s /Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/check.md` passes, with a verdict for each of the five sheets.
- The RESULT gives each sheet's verdict, the checker counts, every design choice that changes user-visible behaviour, persisted data or a protected file, and the fix items.


## Round 2 (last review round for the sheets; DEC-032)
- The sheets were fixed by a Codex session against your round-1 items: fix log `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/fix-log.md`; your round-1 check is kept as `check-r1.md`. Rulings: DEC-032.
- For each round-1 item, confirm it is fixed at the sheet lines the fix log names, or say why not. Re-run your `nocode_check.py` and the writer's `sheetcheck.py` on all five sheets: 0 after Kept-name and Kept-value exclusions. Check the new text for new errors only where it changed.
- Report any `STOP-13-5` item with what a ruling must settle.
- Write `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/check.md` again with a per-sheet verdict `ready` or `fix-needed`. After this round the manager rules on whatever remains.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CHK-M05-T02

## RESULT CHK-M05-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
