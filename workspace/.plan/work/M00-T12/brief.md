# Brief M00-T12 - move the three approved empty folders to the Trash

## Context
- Working directory: the private workspace checkout, in place.
- Criteria: the block "### M00-T12" under "## Acceptance criteria" in `.plan/milestones/M00-foundation.md` (G approved in round 2, answer 7).
- Ledger: `.plan/CLEANUP.md` (keep its table format).

## Task
1. For each of `src/`, `sites/` and `child-local-files/` at the checkout root: confirm it is untracked (`git ls-files -- <dir>` prints nothing) and holds no file other than Finder `.DS_Store` files (`find <dir> -type f ! -name .DS_Store -print` prints nothing; empty subdirectories are fine, DEC-006). If any check fails for any folder, move nothing and report blocked with what you found.
2. Confirm nothing references them: `rg -n -F` for each folder name with a trailing slash over the tracked workspace files (`git ls-files`), excluding `.plan/`; record the command and its result.
3. Create one Trash folder `~/.Trash/teslatlas-M00-T12-<UTC timestamp>/`, move the three folders into it with `mv`, and write `MANIFEST.txt` there: per folder the original absolute path, the reason (untracked, unreferenced, no content: only empty directories and Finder `.DS_Store` files), and "approved by G, plan v2 round 2, answer 7".
4. Add one row per folder to `.plan/CLEANUP.md` with the cell exactly `| src/ |` (likewise `| sites/ |`, `| child-local-files/ |`) for the path, then reason, the reference evidence in one line, "G round 2", and commit `n/a (untracked; Trash: <folder>)`.
5. Run the verify command from the criteria from the checkout root.

## Constraints
- Touch only the three folders, the new Trash folder and `.plan/CLEANUP.md`. Never `rm`, never empty the Trash, no git command that writes.

## Done when
- The verify command passes; the RESULT block (40 lines max) names the Trash folder and lists the three rows.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M00-T12

## RESULT M00-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M00-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
