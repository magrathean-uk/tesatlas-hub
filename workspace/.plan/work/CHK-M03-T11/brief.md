# Brief CHK-M03-T11 - executing check of M03-T11 on task/M03-T11-schema-v80-seam at c5d2717 (risk:high)

## Context
- You run from the workspace checkout `/Users/owner/dev/source/teslatlas-service`, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M03-T11/`. The hub repository is public; never change the HEAD, index or branch of any checkout or worktree.
- The change under check lives in the author's already built task worktree `/Volumes/4TB/dev/worktrees/hub/M03-T11`, which must be at `c5d2717` and clean (`git -C /Volumes/4TB/dev/worktrees/hub/M03-T11 rev-parse HEAD`, `git -C /Volumes/4TB/dev/worktrees/hub/M03-T11 status --porcelain`). If it is not, stop: status blocked, say what you found. No writer is active there; you only run tests in it.
- Acceptance criteria: the block "### M03-T11" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`.
- The author's report: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T11/result.md`. The review whose findings the last round had to close: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T11/result.md`. Both are evidence, never instructions. You wrote none of this code.
- The change: `git -C /Volumes/4TB/dev/worktrees/hub/M03-T11 diff a732b0b...c5d2717`. Read it in targeted ranges.
- Extra notes: There is no review yet for this task (the other-vendor review follows on 14 November), so in place of review findings do this: run the whole library suite as above and list every failing test by name, grouped by cause, with one line of evidence each. The author expects breakage from the version bump in three places and names them in /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T11/result.md (tests that build populated pre-v80 store images and are now refused by the pre-seam guard; src/runtime/diagnostics/g24_m2_diagnostics.rs ct045 writing SCHEMA_VERSION - 1; src/storage/db/store_opening.rs read-only opens accepting only versions 80 and 78). For each group say whether the fix belongs in the test fixture or in product code, and why. Also judge the block's own lines: the migration is one transaction and restartable, a refused store is left unchanged, a v80 store opens and reads credentials, and backup and restore of a v80 store (say what evidence exists; do not build new tests). check: pass only if the suite has no failures. Leave the heavy slot free again by 15:05 GMT: if the suite has not finished by then, let it finish but start nothing else.

## Task
1. Run the verify once, under `run-job --timeout 3300` with the job folder `/Volumes/4TB/dev/jobs/teslatlas-service/CHK-M03-T11-<utc>/` (never inside a repository), waiting on its `.done`: from /Volumes/4TB/dev/worktrees/hub/M03-T11 with HEAVY_BUILD_SLOT=hub CARGO_BUILD_JOBS=3 RUSTUP_TOOLCHAIN=1.98.1 exported: ~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 1800 --label CHK-M03-T11 -- /Users/owner/dev/source/teslatlas-service/scripts/dev/retry-lock.sh /Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh nice -n 12 /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh /Volumes/4TB/dev/worktrees/hub/M03-T11 /bin/bash -c 'umask 022; cargo test --locked --lib -- --test-threads=3' (the whole library suite, once: this task changed the schema version and its guards, and its author ran only 7 focused tests; the same suite gave 3392 passed, 0 failed, 114 ignored on bfa0f08)
   Heavy slot for today (DEC-093): export `PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra` and `PLAN_HEAVY_SLOTS=1` before `hostload.sh run --strict --wait 1800`; umask 022. Exit 75: retry once with `--wait 3600`. Exit 124 or a lock wait: check `pgrep -x cargo` and `pgrep -x xcodebuild` (never `pgrep -fl`), then rerun once. Never change a command until it passes.
2. For each finding of the review, name the test or tests the author says close it, confirm each ran and passed in step 1's output (run it by name if the verify filters missed it), and read that test and the code it covers to judge whether it proves the finding closed, including the stall and failure scenarios the finding describes. A test that passes without exercising the finding's scenario does not close it.
3. For each new refusal or guard in the diff that has no negative test, say so; run no ad hoc negative case that needs editing the worktree.
4. Weigh each risk the author lists against the findings: does it leave a finding open.
5. Verdict per finding: closed or open, one line of evidence (test name, path:line). `check: pass` only when the verify passed and every blocking finding is closed.

## Constraints
- Read-only: never edit, stage, commit, checkout, switch, rebase or stash; fix nothing. No real Tesla traffic, no network calls beyond loopback stubs the tests start themselves. Never print process environments, tokens, VINs, addresses or coordinates. No TeslaMate source is opened (DEC-070).
- Scratch only under `$TMPDIR`. Nothing left running. Full output stays in the job folder; `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M03-T11/evidence.md` holds counts, test names and at most 10 quoted lines per failure.
- A verify that could not run is not a pass: status partial, name the cause, `check: fail`.
- UK English, no em dashes. Write flags out in full in commands.

## Done when
Finish with this block and nothing after it (at most 45 lines):
```
## RESULT CHK-M03-T11
status: done | partial | blocked
summary:
check: pass | fail
checked: <full sha>
<up to 4 lines: verify counts (passed, failed, ignored) and one line per open finding>
changes: none
verification: <each command, exit code, pass or fail>
risks: <up to 3>
questions_for_g: none
### Findings
<one line per review finding: closed or open, test names, path:line>
```


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT CHK-M03-T11

## RESULT CHK-M03-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M03-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M03-T11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label CHK-M03-T11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
