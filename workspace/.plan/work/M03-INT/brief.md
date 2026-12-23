# Brief M03-INT - integrate batch 5 (importer schema, clippy, Mac app translations) and run each suite once

## Context
- Decisions: `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`, DEC-076, DEC-081, DEC-086 and DEC-087 only. Rule 1 (DEC-070): no TeslaMate source or migration file is read, copied or adapted, on disk or on the web.
- Your worktree starts at hub `main` (b4c1e05). Three finished branches, each with notes under `/Users/owner/dev/source/teslatlas-service/.plan/work/<task>/` (`result.md`):
  - `task/M03-T08-accept-schema-20261014` at f1a80d8: the importer accepts the 20261014120000 source set (release 4.4.0); round 2 closed the three findings of `.plan/work/REV-M03-T08/result.md`. Its Swift changes were only syntax-checked.
  - `task/M08-T08-clippy-backlog` at 2c879d0: clippy backlog cleared (45 files, mechanical).
  - `task/M08-T09-mac-app-translations` at 2347a9f: 108 Mac app lines turned into keys and translated in 56 locales; count pin 613 to 721. It edited `HubController.swift` and every `Localizable.strings`, as M03-T08 did for `HubController.swift` and `en.lproj`.

## Task
1. Merge with merge commits (never a rebase): M03-T08, then M08-T08, then M08-T09. Resolve conflicts keeping both intents.
2. M03-T08 changed the English value of ten keys from 4.2.0 to 4.4.0 in `en.lproj` only (listed at the end of its `result.md`). Bring every other locale's value for those ten keys in line: the existing translation with the version number, and any wording that depends on it, updated; en-AU, en-GB and en-IN follow `en.lproj` in their own spelling. Then `python3 -I /Users/owner/dev/source/teslatlas-service/.plan/work/M08-T09/l10n.py check` must report 0 problems and no locale may still say 4.2.0 for those keys.
3. `cargo check --locked --tests`, then `cargo clippy --locked --all-targets -- -D warnings` once on the merged tree (fix what the merges reintroduced; mechanical fixes only). `python3 scripts/verify-repository-layout.py`, `python3 scripts/verify-provenance.py`, `python3 scripts/verify-name-policy.py --strict` and `python3 scripts/verify-own-code.py` must pass.
4. The one run of each suite for this batch (DEC-081), with `umask 022`, each under `run-job` with a new job folder on the 4TB outside any repository: `cargo test --locked --lib -- --test-threads=3`; `cargo test --locked --bin teslatlas-hub -- --test-threads=3`; `cargo test --locked --test cli_admission`; `cargo test --locked --test delivery_restart -- --test-threads=3`; `scripts/test-macos-appkit.sh` (record the executed test count from the xcodebuild log or result bundle, and that `SourceReportModelTests`, `SourceDiscoveryHarnessTests`, `OnboardingHubControllerTests` and `HubLocalizationTests` ran). If a suite fails, fix test-side causes and merge mistakes and re-run only the failing tests by name. The M03-T08 Swift changes compile and run here for the first time: a fault in them is yours to fix, with the fix listed. Any other product fault is listed with file, line and the failing assertion, not patched.

## Constraints
- Product code changes are limited to the merges, step 2, and fixes to the M03-T08 Swift changes. No other behaviour change.
- AppKit rules: no window activation, no test window in front, built-in screen only.
- Use `HEAVY_BUILD_SLOT=hub`, `CARGO_BUILD_JOBS=3`, toolchain 1.98.1, nice 12 through `scripts/dev/run-worktree.sh` with `retry-lock.sh` and `with-heavy-build-lock.sh` in front; on exit 75 wait and retry (another Hub writer is building). Never delete or reuse a job folder. Leave no job running.
- No `git add -A`, no `--no-verify`, no rebase, no push. Commit after each merge and each fix with explicit pathspecs. Never print secrets or process environments. Write flags out in full in commands. UK English.
- Draft the RESULT block before the last long run and fill in the counts, so a timeout does not lose it. Two failed approaches on one failure: stop on it, record both, carry on.

## Done when
- The branch holds the merges and fixes, `git status` is clean, clippy is clean, and the five suite results on the final commit are recorded with logs in `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-INT/logs/`.
- The RESULT gives the final commit id, the counts of each suite, every conflict and how it was resolved, every test changed, every Swift fix, and every product fault found.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-INT

## RESULT M03-INT
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-INT/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-INT/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M03-INT -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
