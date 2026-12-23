# Brief REV-REPO-01 - independent review of the satellite import into the hub (frozen at da4f156)

## Context
- Decision: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, entries DEC-070, DEC-072 and DEC-074 only.
- Under review: the hub branch `task/REPO-01-import-satellites` at commit `da4f156`, checked out at `/Volumes/4TB/dev/worktrees/hub/REPO-01`. Base is hub `main` at `25f7ef8`. Commits: `8066eba` (home-assistant), `75dab0a` (edge), `8f21921` (sdk-swift), `5f6b5d1` (viewer) are history-import merges; `da4f156` is the follow-up.
- Sources: `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant`, `teslatlas-edge`, `teslatlas-sdk-swift`, `teslatlas-viewer` (branch `main` of each).
- The writer's brief, result, notes and logs: `/Users/owner/dev/source/teslatlas-service/.plan/work/REPO-01/` (`brief.md`, `result.md`, `notes.md`, `logs/`).
- Precedent for the method: hub commits `b04a85d`, `6fa2e95`, `14f32d2`, `3ec7691`.

## Task
Review correctness only; skip style. Read by path with git and file reads; change nothing. Answer each point with evidence (commands run, paths and lines).
1. History fidelity. For each import merge, the second parent's history holds exactly the source `main` commits (same count, authors, author dates and subjects, in order), every path in it lies under the target directory, and `da4f156:<dir>` equals the source's `main^{tree}`.
2. The follow-up commit `da4f156` touches nothing inside the four imported directories and no `LICENSE`, `NOTICE` or `LICENSES/` file. Its `REUSE.toml` annotations state each package's real licence (check each package's own `LICENSE`); its `provenance-manifest.json` entries classify the new files truthfully and in the existing form; `Cargo.toml` and `Cargo.lock` leave the hub's built package set unchanged.
3. Gate integrity. The changes to `scripts/verify-repository-layout.py`, `scripts/name-policy/allow.json` and `scripts/name-policy/pins.json` are the minimum for the imports and do not loosen any check for paths the hub already had. Run the three verifiers and `scripts/verify-own-code.py` if the sandbox allows, and report.
4. Own-code rule (DEC-070, DEC-072). Judge the ten hits in the writer's `logs/own-code-imports.log`, above all `edge/packaging/fleet-telemetry-bridge/0001-teslatlas-http-dispatcher.patch`: what upstream it patches, under which licence, and whether attribution is kept. Say plainly whether anything in the four directories is recorded as copied, translated or adapted from TeslaMate. Do not open TeslaMate's source for this.
5. Secrets and private data. Scan the imported trees and the imported histories (`25f7ef8..da4f156`) for credentials, tokens, private keys, VIN-shaped strings, coordinates, home addresses and private hosts or IP addresses; use `gitleaks` if it is installed. Home Assistant's last four commits (`origin/main..main` in its source checkout) were never on GitHub, so read their diff with particular care. Report the location and kind of any finding, never its value.
6. Side effects. Nothing in the imported directories runs on the hub's normal paths: root build (`build.rs`, the Cargo workspace), `scripts/gate.sh`, packaging and Docker contexts (`Dockerfile`, `compose.yaml`, `.dockerignore`), or any glob in the hub's scripts that now matches imported files.
7. The one failing Home Assistant test (`tests/test_matrix_live.py::test_manifest_binds_validator_schemas_actors_and_all_cases`): confirm the cause, say whether it also fails in the source checkout, and name the smallest correct fix.

## Constraints
- Read-only. No edits, commits, pushes, installs or network writes. Do not print secrets or process environments.
- Findings need a path and line or a reproducible command. At most 60 lines in the final message.

## Done when
The final message is the RESULT block. `summary:` starts with `verdict: approve` or `verdict: changes-required` and `reviewed: da4f156`. Each blocking finding is marked BLOCKING with its evidence and the exact change required; lesser findings are marked NOTE.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-REPO-01

## RESULT REV-REPO-01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-REPO-01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
