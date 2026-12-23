# Brief {{TASK_ID}} - turn a design sheet's task list into milestone task blocks (no code, no repository change)

## Context
- You run from `/Users/owner/dev/source/teslatlas-service`, read-only except `{{WORK_DIR}}/`.
- Source: `{{DESIGN}}` (its build-order section and whatever each task depends on in the other sections). Target format: the task table rows and the `### <id> <title>` blocks of `{{MILESTONE}}` (look at the blocks `### M03-T08` and `### M03-T10` for the exact shape: prose criteria lines, then `- repo: hub`, `- verify: \`<command>\``, `- files: \`<paths>\``).

## Task
Write `{{WORK_DIR}}/blocks.md` with two parts:
1. `## Rows`: one table row per task in the milestone's column order (id, title, owner, size, tags, status), status `todo`; owner `sol` for risk:high or L, else `terra`; tags from the design (`size:S|M|L`, `risk:high` where the design says so, `cross-cutting` where it spans modules).
2. `## Blocks`: one block per task, each self-contained for a writer who has only the block and the design path: 2 to 4 criteria lines that state the behaviour and name the test scenarios from the design; a line naming what it depends on and what must not be touched; `- repo: hub`; one `- verify:` command the writer can run once (focused `cargo test --locked --lib <filter>` filters that will exist after the task; never the full suite); one `- files:` line with the paths the design gives. Each block's first line cites the design: `(design: {{DESIGN}}, section N)`.
Include the tasks the design lists for this milestone only, in build order, plus a final section `## Other plans` listing verbatim any task the design assigns to another plan (for example an App check) with its one-line purpose. Change nothing in the design's decisions; where the design leaves a verify filter or a path open, write `TODO(orchestrator): <what is missing>` instead of inventing it.

## Constraints
- No code, no git writes, no builds. UK English, no em dashes. No VINs, addresses, coordinates or credentials.

## Done when
Finish with this block and nothing after it:
```
## RESULT {{TASK_ID}}
status: done | partial | blocked
summary: <number of rows and blocks; any TODO left>
changes: {{WORK_DIR}}/blocks.md
verification: none
risks: <up to 2>
questions_for_g: none
```
