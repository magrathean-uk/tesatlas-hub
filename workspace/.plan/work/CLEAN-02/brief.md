# Brief CLEAN-02 - fingerprint the untracked workspace src/ folder for G

## Context
- Folder: `/Users/owner/dev/source/teslatlas-service/src/`, untracked in the private workspace repository, with five subfolders and 43 entries. G approved moving it to the Trash only if empty; it is not, so G decides with this evidence.
- Comparison repositories (all history): `/Users/owner/dev/source/teslatlas-service/hub` and `/Users/owner/dev/source/teslatlas-service`.

## Task
1. List every file under the folder with size and modification time (UTC); give file and byte totals per subfolder.
2. For each file, compute `git hash-object --no-filters` and test whether that blob exists in either repository (`git -C <repo> cat-file -e <sha>`); report per subfolder how many files match hub, the workspace, or neither.
3. For up to five matching files, the newest commit containing the blob (`git -C <repo> log --all --find-object=<sha> -1 --format='%h %cI'`).
4. The newest modification time in the folder, and every file that matches neither repository (paths only).

## Constraints
- Never open, print or copy file contents: names, sizes, times and hashes only. Change, move or delete nothing; no git command that writes.

## Done when
- The RESULT block (40 lines max) has the totals, the per-subfolder match counts, the newest modification time and the unmatched paths.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CLEAN-02

## RESULT CLEAN-02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CLEAN-02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
