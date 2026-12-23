# Brief REPO-03 - make the Home Assistant suite and gate pass from `hub/home-assistant/`

## Context
- Decision: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-074 (that entry only). The Home Assistant integration now lives in the hub at `home-assistant/`; it is parked but must keep working there.
- This worktree's branch starts at `da4f156` (the import plus its follow-up). Evidence from the import task: `/Users/owner/dev/source/teslatlas-service/.plan/work/REPO-01/result.md` and `logs/` (the Home Assistant runs).
- Known failure: `tests/test_matrix_live.py::test_manifest_binds_validator_schemas_actors_and_all_cases`. `home-assistant/tools/matrix-contract.json` records absolute paths into the old standalone checkout, and hashes that no longer match `tools/ha-runtime-v1.schema.json` and `tools/matrix_contract.py`.

## Task
1. Find how `tools/matrix-contract.json` is produced and checked (generator, validator, the test). Re-bind it so every path is relative to the `home-assistant/` directory and every hash is the hash of the file in this tree. If a generator exists, fix the generator and regenerate; do not hand-edit hashes that a tool can write.
2. The binding must stay as strict as before: the test still fails when a bound file changes. It must pass from any checkout location, including a git worktree.
3. Make `home-assistant/tools/gate.sh` run from `hub/home-assistant/` (it was written for a standalone repository root). Fix only assumptions about the repository root, the remote or sibling checkouts; keep every check it runs.
4. Search `home-assistant/` for other absolute paths or references to the old standalone layout (`teslatlas-home-assistant`, a sibling `../hub`, the old GitHub URL) that break behaviour or tests; fix those that do, and list those that are documentation only without editing them.
5. If the hub's name-policy digest pins or provenance entries cover a file you changed, update them in the existing convention (`scripts/name-policy/pins.json`, `provenance-manifest.json`).

## Constraints
- You own `home-assistant/**` and, only where step 5 requires it, `scripts/name-policy/pins.json`, `scripts/name-policy/allow.json` and `provenance-manifest.json`. Nothing else in the hub, no `.plan` path except `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-03`, no other checkout.
- Do not edit `home-assistant/LICENSE` or `NOTICE`. No behaviour change in `custom_components/` unless a test proves the old layout assumption breaks it.
- No `git add -A`, no `--no-verify`, no rebase, no push. Commit with explicit pathspecs and a conventional message (`fix(home-assistant): ...`).
- uv and pytest caches go where the environment routes them; the `.venv` stays inside `home-assistant/` (git-ignored). Temp files under `$TMPDIR`. No toolchain installs.
- Two failed approaches on one failure: stop on it, record both, finish the rest.

## Done when
- In `home-assistant/`: `uv run --locked pytest` ends with 0 failed, `uv run --locked ruff check` passes, and `tools/gate.sh` passes. Logs in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-03/logs/`.
- At the hub root: `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` pass.
- `git status` is clean; the RESULT block lists the commit id, each file changed and the documentation-only references you left alone.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REPO-03

## RESULT REPO-03
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-03/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
