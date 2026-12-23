# Brief REPO-01 - import the four archived satellite repositories into the hub with history

## Context
- Decision: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-074 (read that entry only).
- Precedent to copy exactly: hub commits `b04a85d`, `6fa2e95`, `14f32d2` (history imports) and `3ec7691`, `a4f888c` (follow-ups). Read their messages and stats, not their full diffs.
- Sources (local checkouts, read-only, never modify them): `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant`, `teslatlas-edge`, `teslatlas-sdk-swift`, `teslatlas-viewer` (same parent directory).
- Hub rules: `AGENTS.md` in this worktree (gates at lines 50-60), `scripts/gate.sh`, `scripts/verify-repository-layout.py`, `scripts/verify-provenance.py`, `scripts/verify-name-policy.py`, `REUSE.toml`, `provenance-manifest.json`, `Cargo.toml`.

## Task
1. For each source, confirm its local `main` equals the archived GitHub `main` (`git ls-remote origin main`, read-only). A difference is reported, and the local `main` is still the import source.
2. Make a throwaway clone of each source under `$CLEAN_DEV_BUILDS` (`git clone --no-local`, `main` only, no tags). Rewrite it under its target directory: `home-assistant/`, `edge/`, `sdk-swift/`, `viewer/`. Use `git filter-repo --to-subdirectory-filter DIR` (run it as `uvx git-filter-repo` if it is not installed; install nothing on the machine). If filter-repo cannot be run, stop and report blocked; do not substitute another method.
3. In this worktree, merge each rewritten history with `git merge --allow-unrelated-histories --no-ff`, one merge commit per package, message `Import teslatlas-<name> history under <dir>/` with a body like the precedent (source repository, source commit, licence kept, "Owner authorisation 2026-11-11 (two repositories, DEC-074)"). Order: home-assistant, edge, sdk-swift, viewer.
4. One follow-up commit, touching only files outside the four imported directories, so that the hub's gates pass with the new directories:
   - `REUSE.toml`: an Apache-2.0 annotation for `home-assistant/**`, `sdk-swift/**` and `viewer/**`, in the form used for `compute/**`. `edge/` is AGPL-3.0 like the hub; annotate it only if the copyright line must differ.
   - `provenance-manifest.json`: classify the new files with entries modelled on the compute, protocol and sdk-typescript entries.
   - `Cargo.toml`: keep `edge/` out of the workspace (`exclude`), so the hub build is unchanged.
   - `.gitignore`: negations for imported tracked files that the hub's patterns would ignore (`git ls-files -ci --exclude-standard`), as the precedent did for protocol and sdk-typescript.
   - `.clean-development.json`: add the new packages' git-ignored build and dependency directories.
   - Name policy (`scripts/name-policy/pins.json`, `allow.json`): the smallest entries that make `--strict` pass for the imported directories, in the existing convention. Do not rename anything inside the imports.
   - The hub's package list (where compute, protocol and sdk-typescript are described, for example `.github/README.md` and the map in `AGENTS.md`): add the four directories. Wording: home-assistant "parked, kept working"; edge, sdk-swift and viewer "retired, source preserved, not built or tested by the hub gates". Plain and neutral.
5. Run and record: `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict`, `python3 scripts/verify-own-code.py`, `reuse lint` if available, and `cargo metadata --locked --format-version 1 >/dev/null` (no cargo build or test; the Rust sources are unchanged). Also run `verify-own-code.py` against the four new directories if it accepts a path or directory option, and report what it finds without editing the imports.
6. Home Assistant must keep working from its new place: in `home-assistant/`, run its own test suite the way its `tools/gate.sh` or README says (uv and pytest; caches go where the environment routes them). Report pass or fail with counts.

## Constraints
- You own this worktree's branch only. Never touch the hub checkout at `/Users/owner/dev/source/teslatlas-service/hub`, the source checkouts, or any `.plan` path except `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-01`.
- The four imported trees stay byte-identical to their sources: after your last commit, `git rev-parse HEAD:<dir>` must equal the source's `git rev-parse main^{tree}` for all four. Put that table in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-01/tree-identity.txt`.
- Never edit `LICENSE`, `NOTICE`, `LICENSES/` or any file a checksum lock covers. If a gate can only pass by changing one, leave it failing and report the exact change needed.
- Own-code rule (DEC-070): do not open TeslaMate's source; nothing from it enters the hub.
- No `git add -A`, no `--no-verify`, no force, no rebase, no squash, no push, no tags. Commit the follow-up with explicit pathspecs. The pre-commit hook runs gitleaks; a finding is reported, never bypassed.
- Temp files under `$TMPDIR`, clones under `$CLEAN_DEV_BUILDS`; delete only what you created there. No toolchain or brew installs. Never print secrets or process environments.
- Two failed approaches on one gate: stop on that gate, record both, carry on with the rest.

## Done when
- Four import merge commits plus one follow-up commit sit on `task/REPO-01-import-satellites`; `git status` is clean.
- The tree-identity table shows four matches.
- Layout, provenance, strict name-policy and own-code checks pass (or each remaining failure is listed with the exact cause), and the Home Assistant suite result is recorded.
- Logs of every check are in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-01/logs/`; the RESULT block lists the five commit ids, the gate results, tags or branches of the sources that were not imported, and anything left for G.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REPO-01

## RESULT REPO-01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
