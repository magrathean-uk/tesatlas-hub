# Brief BLOCKS-M03-SEAM - turn a design sheet's task list into milestone task blocks (no code, no repository change)

## Context
- You run from `/Users/owner/dev/source/teslatlas-service`, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/BLOCKS-M03-SEAM/`.
- Source: `/Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md` (its build-order section and whatever each task depends on in the other sections). Target format: the task table rows and the `### <id> <title>` blocks of `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md` (look at the blocks `### M03-T08` and `### M03-T10` for the exact shape: prose criteria lines, then `- repo: hub`, `- verify: \`<command>\``, `- files: \`<paths>\``).

## Task
Write `/Users/owner/dev/source/teslatlas-service/.plan/work/BLOCKS-M03-SEAM/blocks.md` with two parts:
1. `## Rows`: one table row per task in the milestone's column order (id, title, owner, size, tags, status), status `todo`; owner `sol` for risk:high or L, else `terra`; tags from the design (`size:S|M|L`, `risk:high` where the design says so, `cross-cutting` where it spans modules).
2. `## Blocks`: one block per task, each self-contained for a writer who has only the block and the design path: 2 to 4 criteria lines that state the behaviour and name the test scenarios from the design; a line naming what it depends on and what must not be touched; `- repo: hub`; one `- verify:` command the writer can run once (focused `cargo test --locked --lib <filter>` filters that will exist after the task; never the full suite); one `- files:` line with the paths the design gives. Each block's first line cites the design: `(design: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-SEAM-R3/design.md, section N)`.
Include the tasks the design lists for this milestone only, in build order, plus a final section `## Other plans` listing verbatim any task the design assigns to another plan (for example an App check) with its one-line purpose. Change nothing in the design's decisions; where the design leaves a verify filter or a path open, write `TODO(orchestrator): <what is missing>` instead of inventing it.

## Constraints
- No code, no git writes, no builds. UK English, no em dashes. No VINs, addresses, coordinates or credentials.

## Done when
Finish with this block and nothing after it:
```
## RESULT BLOCKS-M03-SEAM
status: done | partial | blocked
summary: <number of rows and blocks; any TODO left>
changes: /Users/owner/dev/source/teslatlas-service/.plan/work/BLOCKS-M03-SEAM/blocks.md
verification: none
risks: <up to 2>
questions_for_g: none
```


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT BLOCKS-M03-SEAM

## RESULT BLOCKS-M03-SEAM
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/BLOCKS-M03-SEAM/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/BLOCKS-M03-SEAM/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label BLOCKS-M03-SEAM -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
