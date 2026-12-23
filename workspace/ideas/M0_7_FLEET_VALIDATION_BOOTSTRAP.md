# M0.7 Fleet validation bootstrap

## What failed

## Current environment

The Fleet launcher is currently unusable: `/Users/owner/.local/bin/agent-fleet`
executes the missing `/Users/owner/Developer/agent-fleet/.venv/bin/agent-fleet`.
Restore the controller checkout and re-run `agent-fleet doctor` and
`agent-fleet status` before dispatching this retry.

Luna's first controller candidate (`df0ca87763e3b6c0b0e2ccbc5b8ce9f349776110`)
implements exact app-script admission. Its own `uv run --offline pytest` checks
passed. Old controller validation then ran bare `pytest` under Seatbelt and
failed before review because that executable is not on its constrained PATH.

This is a controller bootstrap issue. It does not invalidate the app-script
security design and it changes no Teslatlas app source.

## One bounded retry

New Luna/max worker, clean controller base `46f66f6`:

1. Cherry-pick `df0ca87763e3b6c0b0e2ccbc5b8ce9f349776110` exactly.
2. Add only the exact argv form `uv run --offline pytest …` to the Teslatlas
   validation allowlist. Never allow arbitrary `uv`, networked resolution,
   project scripts, or shell execution.
3. Preserve the two app-script paths and all token/path/symlink/worktree
   containment checks.
4. Run focused and full controller tests with that exact offline command;
   record results in the required Luna receipt.

The bootstrap task itself has only `git diff --check` as automatic acceptance,
because the old controller cannot yet execute the new exact `uv` form. Gemini
and both final reviewers must inspect the manual test receipt and changed
manifest. After promotion, a fresh no-change controller request must prove the
new validator executes the two app scripts and the exact offline `uv` test
command under Seatbelt.
