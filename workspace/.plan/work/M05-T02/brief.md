# Brief M05-T02 - write the dirty-side interface sheets for the open independence areas (M05-T02)

## Context
- Placement: the workspace checkout, in place. Lab: `/Volumes/4TB/dev/lab/teslatlas-v7` (LAB below). Hub: `/Users/owner/dev/source/teslatlas-service/hub` (read-only; read its committed `main` tree with `git -C ... show` or plain reads; never change its HEAD, index or branch).
- Criteria: the block "### M05-T02" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M05-independence.md`, plus that file's Goal and Definition of Done. Rulings: DEC-011 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- Inputs:
  - the gap list `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T01/gap-list.md`;
  - its check `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T01/check.md`, whose corrections (C1 to C8: paths and overlaps) win over the gap list;
  - the audit `LAB/v7/independence/audit-20261010.md` and comparison `LAB/v7/independence/comparison-20261010.md`;
  - the earlier sheets as format examples: `LAB/v7/independence/cleanroom/C1-interface.md`, `C10-interface.md` and `C11-interface.md`. For area 11, read `C11-spec.md` and `C11-spec-review-r3.json` too.
- You are the dirty-side sheet writer, in a separate context. You never write clean-side code, and you never brief a clean writer beyond handing over the sheet path. The clean writer (M05-T03) will get only a stubbed mirror and your sheet, so the sheet must be complete enough to rewrite from, and must quote no code.

## Task
1. Write one sheet per area below, at `LAB/v7/independence/cleanroom/sheets/<file>`:
   - `b-cli-config.md`: area (b), CLI verbs, config keys and output text. List each old verb and config key, its current replacement, and the deprecated-alias behaviour M05-T05 needs (hidden, allow-listed, warning text, removal rule).
   - `d-rust-residue.md`: area (d). One row per residue item from the gap list and check C3: what it names, why it exists, the neutral replacement, and any compatibility constraint (serialised keys, file names on disk).
   - `e-stored-names.md`: area (e), key-file names and the handover marker. Cover what is persisted, where, who reads it (Rust and macOS), the rename and migration behaviour for existing installs, the rollback behaviour, and the tests that prove both.
   - `11-latest-position.md`: area 11, the latest-position and current-state summary (paths per check C6). Reuse `C11-interface.md` where it still matches the current hub, and bring it up to date where it does not. Address each `changes_needed` item of `C11-spec-review-r3.json`, or record why it no longer applies.
   - `13-sync-pack.md`: area 13, the sync pack schema and writers (paths per check C7). Specify the current behaviour for a clean rewrite of the same contract, not a redesign; the G2-5 pack redesign is out of scope.

   Out of scope here: area 8 (C10, delivered by M01), area (j) (legal, M05-T07), rows 9, 10, 12 and 14 (exclusions waiting for G), and rows 5 and 15 (re-verify only, which needs a comparison review, not a sheet).
2. Each sheet has these sections:
   - behaviour;
   - inputs and outputs (types and formats described in words or as field tables);
   - error cases;
   - persisted state and compatibility;
   - the hub paths a rewrite replaces;
   - the overlap with M02 to M07 tasks (from check.md);
   - the equivalence test list, naming each test by behaviour, with the existing hub test names it must keep passing.

   Public names the rewrite must keep (function signatures at module boundaries, CLI verbs, config keys, stored names, wire field names) may appear. Function bodies, SQL statements copied from source files, comments and private helper names may not.
3. Prove each sheet quotes no code. Write a small checker under `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/` that tokenises the sheet and the area's hub files and reports every shared run of 8 or more consecutive code tokens. Public names the sheet declares in a "Kept names" list are excluded from the tokens. The result must be 0 runs per sheet. Also scan each sheet for the fence words in `LAB/v7/G2-4/M2-prep/part-check.sh`'s deny list, if it has one: 0 hits outside the "Kept names" list. Record the method, the counts and each sheet's sha256 in `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/evidence.md`.
4. Write `LAB/v7/independence/cleanroom/sheets/INDEX.md`, with one row per sheet: area, file, sha256, hub paths, overlap and the order you recommend for M05-T03 (one area at a time).

## Constraints
- Write only `LAB/v7/independence/cleanroom/sheets/**` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/`. Read-only everywhere else. No git writes anywhere. No cargo, no builds and no test runs. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1.
- Quote no code in the sheets or in plan files. Never print secrets. No source-project name in plan files; in the sheets, only where a "Kept names" entry needs it.

## Done when
- These pass: `test -n "$(ls /Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/)"` and `test -s /Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/INDEX.md`; and the checker reports 0 shared code runs for all five sheets.
- The RESULT lists each sheet with its sha256 and shared-run count, the recommended M05-T03 order, and any area where the hub contradicts the gap list.


## Round 2 (fix round after CHK-M05-T02; DEC-032)
- You are a fresh Codex session. The five sheets and `INDEX.md` in `/Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/` are round 1. Apply every fix item in `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/check.md` section 2, under the rulings in DEC-032 (`/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`). Verify each claim against hub `fdf932b` before changing a sheet.
- Sheet 13 item 5: use DEC-032 item 1. If a stored table text that existing packs must match exists only in hub code, not in a published profile file, record it as `STOP-13-5` in your fix log and leave that part as it is.
- Sheet d: drop item D6 (DEC-032 item 3).
- Quote checks, both 0 after Kept-name and Kept-value exclusions:
  - the round-1 checker `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/sheetcheck.py`;
  - the stricter `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/nocode_check.py` (6-token runs, 12-character literals, 5-token SQL windows).

  Run each the way its evidence file shows.
- Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/fix-log.md`: one row per check item with its disposition (fixed, with sheet lines; or STOP and why). Update `INDEX.md` hashes and `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/evidence.md`.
- Write only the sheets directory and `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/`. No builds, no git writes, no code outside the sheets. Use `python3 -I -B` with PYTHONDONTWRITEBYTECODE=1.


## Round 3 (continuation of round 2 with the right engine; DEC-033)
- Round 2 ran on the wrong model and stopped early. It fixed parts of sheets d and 11 and left `fix-log.md`. Continue from the current sheets and fix log, and finish every remaining item in `CHK-M05-T02/check.md` section 2.
- Sheet 13 item 5: apply DEC-033. Document options (a) and (b) in sheet 13, list the eleven tables, and mark that part `not ready (DEC-033)`. Fix every other sheet-13 item.
- Quote checks: run both checkers. Every raw hit of the stricter checker is either fixed, or triaged in `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/evidence.md` as a path, generic phrase, Kept name or Kept value, one line each. No untriaged hit remains.
- Done when every check item has a disposition in `fix-log.md` (fixed with sheet lines, or DEC-033), both checkers are clean after triage, and `INDEX.md` carries the new hashes.


## Round 4 (final pass; DEC-034)
- A fresh Codex session. Apply exactly the 23 fix items in `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M05-T02/check.md` (round 2): b1 to b3, d1 to d4, e1 to e3, 11-1 to 11-5, 13-1 to 13-8. Item details are in `.plan/work/CHK-M05-T02/r2/item-*.md`. Rulings: DEC-034 (e-3: drop the key-mutation path; d: D1 (b) with the d2 statement and the no-production-path test).
- Change only the lines those items need. Area 13 item 5 stays as documented under DEC-033.
- After the edits, run both checkers, `sheetcheck.py` and `CHK-M05-T02/nocode_check.py`: 0 real hits after triage. Append the round-4 rows to `fix-log.md`: item, sheet lines changed. Update `INDEX.md` hashes.
- Write only the sheets directory and `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/`. No builds, no git writes.


## Round 5 (sheet d only; DEC-035)
- DEC-035 withdraws DEC-034 item 3. Sheet d now selects D1 (a): keep the report and its types, constants, digest pin and both D1 allow entries. The field's serialised name must equal `PARITY_PRESERVED_KEY`, proven by one test (`NAMES::serialized_names_tests::persisted_keys_keep_their_serialised_names` keeps its report assertions). Nothing is deleted.
- Rewrite every line of `d-rust-residue.md` that states the D1 (b) selection (round 4 changed lines 35 to 38, 51, 58 to 60, 74, 84, 88 and 119), so that the sheet consistently selects (a). Keep the d1, d3 and d4 fixes. Change no other sheet.
- Run both checkers on sheet d (0 real hits after triage), append the round-5 rows to `fix-log.md`, and update `INDEX.md`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M05-T02

## RESULT M05-T02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
