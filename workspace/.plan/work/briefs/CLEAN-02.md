# Brief {{TASK_ID}} - fingerprint the untracked workspace src/ folder for G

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
