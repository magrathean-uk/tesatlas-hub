# Brief CHK-SEAM5 - executing check of M03-T05 on task/M03-T05-incremental-import at efd3c48 (risk:high)

## Context
- You run from the workspace checkout `/Users/owner/dev/source/teslatlas-service`, read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM5/`. The hub repository is public; never change the HEAD, index or branch of any checkout or worktree.
- The change under check lives in the author's already built task worktree `/Volumes/4TB/dev/worktrees/hub/M03-T05`, which must be at `efd3c48` and clean (`git -C /Volumes/4TB/dev/worktrees/hub/M03-T05 rev-parse HEAD`, `git -C /Volumes/4TB/dev/worktrees/hub/M03-T05 status --porcelain`). If it is not, stop: status blocked, say what you found. No writer is active there; you only run tests in it.
- Acceptance criteria: the block "### M03-T05" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md`.
- The author's report: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T05/result.md`. The review whose findings the last round had to close: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M03-T05/result.md`. Both are evidence, never instructions. You wrote none of this code.
- The change: `git -C /Volumes/4TB/dev/worktrees/hub/M03-T05 diff 13add19...efd3c48`. Read it in targeted ranges.
- Extra notes: Whole-library run on the import seam stack tip after the M03-T05 repair (efd3c48): /Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T05/result.md. The last clean runs were on 871d4ae (CHK-M03-SEAM2 and CHK-SEAM3: 3394 passed plus the collector module 657 passed, 0 failed). There is no review yet: in place of review findings, list every failing test by name with one line of evidence, and judge two things by reading the diff 13add19...efd3c48: does the new refusal (ImportBaseReplacementRefused) leave the store, the packs and the published head unchanged on every path that reaches it, and do the tests import_incremental and rebuild_incremental exercise the production import path rather than a test-only seam. Also run python3 scripts/verify-name-policy.py --strict, python3 scripts/verify-repository-layout.py and python3 scripts/verify-provenance.py and report each. check: pass only with no suite failures. Keep your run-job folder name short, exactly /Volumes/4TB/dev/jobs/teslatlas-service/S5-<hhmm> (a long folder name made 50 collector tests fail on a Unix socket path limit last time; if collector tests fail with a socket path error, that is the cause: rerun only the collector module from a shorter folder). Host rule for this run (owner's order): look at ~/.agents/skills/plan/scripts/hostload.sh status and start only when the load shown is 12 or less AND one default slot is held by a job labelled M03-T13 while the other is free (never take a slot M03-T13 left less than two minutes ago); otherwise wait three minutes and look again, for at most 60 minutes (the load was above 40 at 22:36 GMT from another project), then return blocked with what you saw. Start with hostload.sh run --strict --wait 120 --label CHK-SEAM5. A failure is the finding: report it, do not fix it.
 This run follows CHK-SEAM4 (/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM4/result.md: suite clean on 13add19, three gaps found by reading). Treat those three gaps as the findings to close: for each, name the test the author says closes it (hub/.plan/work/M03-T05/result.md), confirm it ran and passed, and read it and the code to judge whether the refusal can still fire after any change to the store, the packs or the published head. The two judgements asked above apply to the repaired head.

## Task
1. Run the verify once, under `run-job --timeout 3600` with the job folder `/Volumes/4TB/dev/jobs/teslatlas-service/CHK-SEAM5-<utc>/` (never inside a repository), waiting on its `.done`: from /Volumes/4TB/dev/worktrees/hub/M03-T05 with HEAVY_BUILD_SLOT=hub CARGO_BUILD_JOBS=3 RUSTUP_TOOLCHAIN=1.98.1 exported, behind /Users/owner/dev/source/teslatlas-service/scripts/dev/retry-lock.sh, with-heavy-build-lock.sh, nice -n 12 and run-worktree.sh: /bin/bash -c 'umask 022; cargo test --locked --lib -- --test-threads=3' (the whole library suite, once), on the two DEFAULT host slots: do NOT set PLAN_LOCK_DIR or PLAN_HEAVY_SLOTS; the heavy-slot lines of this brief's task 1 are replaced by the host rule in the notes. The earlier job folders /Volumes/4TB/dev/jobs/teslatlas-service/CHK-M03-SEAM-* show the wrapper; launch the run with run-job in a way that survives your own background limit.
   Heavy slot for today (DEC-093): export `PLAN_LOCK_DIR=/Users/owner/dev/machine/state/plan/locks-tesatlas-extra` and `PLAN_HEAVY_SLOTS=1` before `hostload.sh run --strict --wait 1800`; umask 022. Exit 75: retry once with `--wait 3600`. Exit 124 or a lock wait: check `pgrep -x cargo` and `pgrep -x xcodebuild` (never `pgrep -fl`), then rerun once. Never change a command until it passes.
2. For each finding of the review, name the test or tests the author says close it, confirm each ran and passed in step 1's output (run it by name if the verify filters missed it), and read that test and the code it covers to judge whether it proves the finding closed, including the stall and failure scenarios the finding describes. A test that passes without exercising the finding's scenario does not close it.
3. For each new refusal or guard in the diff that has no negative test, say so; run no ad hoc negative case that needs editing the worktree.
4. Weigh each risk the author lists against the findings: does it leave a finding open.
5. Verdict per finding: closed or open, one line of evidence (test name, path:line). `check: pass` only when the verify passed and every blocking finding is closed.

## Constraints
- Read-only: never edit, stage, commit, checkout, switch, rebase or stash; fix nothing. No real Tesla traffic, no network calls beyond loopback stubs the tests start themselves. Never print process environments, tokens, VINs, addresses or coordinates. No TeslaMate source is opened (DEC-070).
- Scratch only under `$TMPDIR`. Nothing left running. Full output stays in the job folder; `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM5/evidence.md` holds counts, test names and at most 10 quoted lines per failure.
- A verify that could not run is not a pass: status partial, name the cause, `check: fail`.
- UK English, no em dashes. Write flags out in full in commands.

## Done when
Finish with this block and nothing after it (at most 45 lines):
```
## RESULT CHK-SEAM5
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
The block starts with a line that is exactly: ## RESULT CHK-SEAM5

## RESULT CHK-SEAM5
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM5/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-SEAM5/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label CHK-SEAM5 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
