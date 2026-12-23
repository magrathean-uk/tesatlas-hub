# Brief M08-T13 - rename tool and keep-list for Teslatlas -> Tesatlas (DEC-160)

## Context
- Workspace repo `/Users/owner/dev/source/teslatlas-service`; your worktree is the working directory on branch `task/M08-T13-rename-tool`. Decision: DEC-160 in `.plan/DECISIONS.md`. Scope and inventories: `/Users/owner/dev/source/teslatlas-service/.plan/work/RENAME-SCOPE/` (scope.md, inv-app.md, inv-hub.md, inv-machine.md).
- Three repos will be renamed later by other tasks: the private App (`/Users/owner/dev/source/teslatlas-service/app`), the public Hub (`.../hub`) and this workspace. You write the tool only and prove it on throwaway copies; you never edit those repos.

## Round 2 (lead)
- Your round 1 is committed (def9558); report in `.plan/work/M08-T13/report.md`. Fix two things, then rerun the clone proof:
  1. Content keep is not path keep. A directory whose name holds the old name is renamed even when it contains kept files (for example `teslatlas-core/`, `home-assistant/custom_components/teslatlas_hub/`, `sdk-swift/Sources/TeslatlasCurrentHub/`); kept files move with it and keep their content. Only archive and frozen-evidence path globs keep their own paths (a directory under such a glob is not renamed).
  2. `unknown` hits (1 in the App, 2 in the Hub): list each with path:line and form in the report and handle the form (or add it to the keep-list with a reason).

## Task
1. Write `scripts/rename/tesatlas-rename.py` (Python 3, standard library only):
   - Case forms: `teslatlas`->`tesatlas`, `Teslatlas`->`Tesatlas`, `TESLATLAS`->`TESATLAS`, and mixed forms found by the inventories (report any other form instead of guessing).
   - Works on git-tracked files of a repo given by `--repo PATH`; text files only (skip binaries by content sniffing; report them); moves tracked paths whose names contain the old name with `git mv` (deepest first), contents first then paths.
   - Keep-list file `scripts/rename/keep.txt` (one rule per line: path glob to skip, or `literal:` exact strings to keep): archives and frozen evidence (`docs/development/archive/**`, `docs/review/**`, `runtime/forward/**`, dated `.plan/work/**` folders and `.plan/archive/**`, receipts and `SHA256SUMS`-bound fixtures only if the owning task regenerates them), the App Store bundle ID `com.magrathean.TeslatlasApp` (and `com.magrathean.TeslatlasApp.direct`), StoreKit product IDs `com.magrathean.teslatlas.lifetime` and `com.magrathean.teslatlas.yearly`, and any string the old code must still read for a migration (marked by a trailing comment `rename:keep` on the same line; the tool leaves such lines alone).
   - Modes: `--dry-run` prints per-file counts and a total, and writes nothing; `--apply` changes the tree; `--check` exits non-zero when any old-name hit remains outside the keep-list and lists them.
2. Test it: `scripts/rename/test_tesatlas_rename.py` with unit tests (case forms, keep-list globs and literals, `rename:keep` lines, path moves, binary skip, idempotence: a second `--apply` changes nothing).
3. Prove it on throwaway clones only: `git clone --local --no-hardlinks` each of the three repos into `$TMPDIR/rename-proof/<name>`, run `--dry-run`, `--apply`, then `--check`; save the counts and the `--check` output in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T13/report.md`, with the list of kept hits by rule. Do not build the clones. Delete the clones at the end.

## Constraints
- Edit only `scripts/rename/**` in your worktree and write only `.plan/work/M08-T13/` in the main checkout. Never touch the real app/, hub/ or workspace trees, never push, no network.

## Done when
- The unit tests pass; the report shows dry-run counts, the apply result and a clean `--check` on all three clones (or each remaining hit explained); work committed on your branch.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T13

## RESULT M08-T13
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T13/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T13/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T13 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.

Placement note from dispatch.sh (overrides any commit step above): dispatch.sh owns the commit on this branch, so do not run git add, git commit or git rm --cached. Leave every change in the worktree. When you report done or partial, dispatch.sh commits each changed path on task/M08-T13-rename-tool with an explicit pathspec. List every changed path under changes, report done when the criteria are met, and run verification against the working tree.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T13

## RESULT M08-T13
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T13/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T13/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T13 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.

Placement note from dispatch.sh (overrides any commit step above): dispatch.sh owns the commit on this branch, so do not run git add, git commit or git rm --cached. Leave every change in the worktree. When you report done or partial, dispatch.sh commits each changed path on task/M08-T13-rename-tool with an explicit pathspec. List every changed path under changes, report done when the criteria are met, and run verification against the working tree.
