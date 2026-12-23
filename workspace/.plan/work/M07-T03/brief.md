# Brief M07-T03 - move Home Assistant to a served hub-http-v1 profile (M07-T03)

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant` (teslatlas-home-assistant, public; parked but must keep working). You work in the task worktree on `task/M07-T03-served-profile`.
- Criteria: the block "### M07-T03" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`; DEC-005 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (served: `hub-http-v1@1.3.0`; `1.2.0` retired as advertised revision with its keys as 1.3.0 aliases; `1.0.0` retired).
- Item 10 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T01/decision.md` section 3 lists where Home Assistant still pins `hub-http-v1@1.0.0`: `compatibility/hub.json:3-5`, `custom_components/teslatlas_hub/current_hub_client.py:48` (sent at `:350`), `README.md:20`, `docs/reference/product-versioning.md:13` and `docs/reference/protocol-readiness.md:3`.
- The served profile files are in the hub repository at `1a5eeb8`: `/Users/owner/dev/source/teslatlas-service/hub/protocol/profiles/hub-http-v1/1.3.0/` (read-only).
- Codex sandbox: do not call `nice`. Network only for loopback tests and locked dependency installs (`uv sync --locked`); no other fetches.

## Task
1. Make `PROFILE_ID` name `hub-http-v1@1.3.0`, and update everything the client sends and accepts to the 1.3.0 contract (the request shape is unchanged where 1.3.0 keeps 1.2.0's keys as aliases). Bundle the 1.3.0 profile exactly as the hub publishes it, with matching `SHA256SUMS`.
2. Fix `compatibility/hub.json`: profile, hash and `test_receipt_paths`, each pointing at files that exist. Update the docs named in item 10.
3. Run the verify: `uv run --locked pytest && uv run --locked --no-default-groups --group floor pytest && uv run --locked ruff check .` If a test needs a running Hub, use the repository's own fixtures and record which.

## Constraints
- No source-project name, no secrets, no live Hub or Tesla traffic. Never touch the repository's `.plan` link.

## Done when
- The verify passes, and the RESULT lists each item-10 location with its fix.


## Round 2 (scope clarification)
- The M07-T03 block's file scope is the whole repository (`**`). The minimal inventory repair recorded in `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T03/notes.md` is approved: `tools/matrix_contract.py`, `tools/ha-runtime-v1.schema.json` and `tests/test_matrix_live.py`, with the installed members going from 32 to 64.
- Keep the retired `hub-http-v1/1.0.0` bundle; removing it is a deletion that needs G (BACKLOG).
- Continue on your branch from commit `a99089f`. Then run the full verify: `uv run --locked pytest && uv run --locked --no-default-groups --group floor pytest && uv run --locked ruff check .`


## Round 3 (REV-M07-T03 changes-required)
- Findings: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M07-T03/result.md`. Continue on your branch from `63c764b`.
  - F1: the discovery check at `current_hub_client.py:339` must accept any `hub-http-v1@1.y.z` with y of 3 or more, under 1.3.0's `additive_policy` and the discovery schema pattern. It still refuses other majors and anything older than 1.3.0.
  - F2: add tests for the discovery-profile rule (accepted additive minor, refused downgrade and major) and for "canonical keys, including null, win over legacy aliases" (`:513-521`) to `tests/integration/test_current_hub_client.py`.
  - F3: add a test that ties `PROFILE_SHA256` and `compatibility/hub.json` to the bundled 1.3.0 `SHA256SUMS` and its per-file sums.
  - F5: update `docs/architecture/overview.md:5` and the current-docs test in `tests/test_documentation.py:25`, so that current docs name 1.3.0 and 1.0.0 appears only as retired.
  - F6: add 413 to the pairing-error set (`:289`).
- F4 is fixed on the workspace side (the evidence receipt is now tracked).
- Verify as before: `uv run --locked pytest && uv run --locked --no-default-groups --group floor pytest && uv run --locked ruff check .`


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M07-T03

## RESULT M07-T03
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant/.plan/work/M07-T03/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.

Placement note from dispatch.sh (overrides any commit step above): the workspace-write sandbox cannot write this worktree's git metadata, so do not run git add, git commit or git rm --cached. Leave every change in the worktree. When you report done or partial, dispatch.sh commits each changed path on task/M07-T03-served-profile with an explicit pathspec. List every changed path under changes, report done when the criteria are met, and run verification against the working tree.
