# Brief REPO-02 - point the workspace tooling and guidance at the two-repository layout

## Context
- Decision: `.plan/DECISIONS.md`, DEC-074 (read that entry only). REPO-01 has landed on hub `main`: the hub now holds `home-assistant/`, `edge/`, `sdk-swift/` and `viewer/` beside `compute/`, `protocol/` and `sdk-typescript/`.
- The old checkouts `teslatlas-compute`, `teslatlas-edge`, `teslatlas-home-assistant`, `teslatlas-protocol`, `teslatlas-sdk-swift`, `teslatlas-sdk-typescript` and `teslatlas-viewer` in the workspace root are archived on GitHub and are now stale local copies. They stay on disk untouched until G approves their removal.
- Files to change: `scripts/dev/run.sh`, `scripts/dev/run-worktree.sh`, `scripts/clone-children.sh`, `docs/development/ENVIRONMENT.md`, `README.md`, `AGENTS.md` (the "Scope and authority" bullets only), `.clean-development.json`.

## Task
1. `scripts/dev/run.sh`: Home Assistant runs from `hub/home-assistant`. Add the product name `hub-home-assistant` in the style of `hub-protocol` and `hub-sdk-typescript`; the old name `teslatlas-home-assistant` prints a one-line pointer to the new product and exits 2, like the frozen mirrors do. Keep the existing refusals for the retired packages, with wording that names their new hub directories.
2. `scripts/dev/run-worktree.sh`: the Home Assistant root becomes the `home-assistant/` directory inside a hub worktree; a standalone `teslatlas-home-assistant` root is no longer accepted. Keep every other behaviour.
3. `scripts/clone-children.sh`: only the hub and the App are cloned.
4. `docs/development/ENVIRONMENT.md`, `README.md` and the `AGENTS.md` scope bullets: describe two repositories (the public hub and the private App); list the hub's seven package directories with their status (home-assistant parked and kept working; edge, sdk-swift and viewer retired with source preserved, not built by the hub gates); say the seven old checkouts are archived stale copies that must not be edited. Keep every other rule in `AGENTS.md` word for word.
5. `.clean-development.json`: add the build and dependency directories under `hub/` for the imported packages (for example `hub/home-assistant/.venv`); keep the old entries while the old checkouts exist.
6. Leave `.gitignore` as it is.

## Constraints
- You own only the files listed above, in this worktree. Do not touch `.plan/` except `/Users/owner/dev/source/teslatlas-service/.plan/work/REPO-02`, nor `hub/`, `app/` or the old checkouts.
- UK English, hyphens not em-dashes, no emojis. No dates beyond the ones already in the files. Shell stays BSD-compatible.
- No `git add -A`, no `--no-verify`, no push. Commit with explicit pathspecs and a conventional message.

## Done when
- `bash -n` passes for the three scripts, and any existing self-test of them (look for `scripts/dev/test-*.sh`) still passes.
- `scripts/dev/run.sh hub-home-assistant pwd` (or the nearest cheap command the wrapper allows) resolves to `hub/home-assistant` when run from the main workspace checkout at `/Users/owner/dev/source/teslatlas-service`; record the output. If the wrapper needs the lab environment and cannot run, say so and show the resolved path by reading the code.
- `grep -n 'teslatlas-home-assistant' scripts docs/development/ENVIRONMENT.md README.md AGENTS.md` shows only the pointer lines and the stale-copy notes.
- The RESULT block lists the commit id and each file changed.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REPO-02

## RESULT REPO-02
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REPO-02/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
