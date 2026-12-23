# Brief HUB-INTEG-R1 - integrate Hub review PR batches 2 to 5

Hub repo /Users/owner/dev/source/teslatlas-service/hub; your worktree and branch come from this dispatch, based on main 3fe86550. Plan: /Users/owner/dev/source/teslatlas-service/.plan/work/TRIAGE-HUB/batches.md and triage.tsv (read both). PR heads are local refs refs/remotes/origin/pr/<n>; PR bodies in /Users/owner/dev/records/teslatlas/review-runs/pr-data/hub-prs.json.

First merge the <reviewed auth fix>.

Then, batch by batch (2, 3, 4, 5, in the order and pairings batches.md gives):
1. `git merge --no-ff --no-edit refs/remotes/origin/pr/<n>` per PR (merge, never rebase or squash, so each PR head stays reachable). Where batches.md says a PR conflicts with its partner (303 on 299, 295 on 291), resolve the conflict in the merge commit keeping both fixes, then run that PR's named regression test.
2. At the end of each batch run the Hub quick gate (DAY-RULES rule 25) on the integrated tree. Baseline SDK typecheck exit 2 and SDK tests exit 1 are expected and not a regression. 283 also runs its Home Assistant pytest floor; 289 its two ConfigTests if they need no app host.
3. A failure caused by one PR: fix it in a small separate commit if the cause is clear and under about 30 lines, else revert that PR's merge and record why. Never weaken a test.
Do not merge batch 1 (302, 271, 272), 273 or 284. Do not run a full suite; do not push; do not touch GitHub.

Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md, all of it (machine load: every cargo, clippy or test run beyond one changed-file check goes through `~/dev/planner/manager/slot --label tesatlas-integ -- nice -n 15 <cmd>` with `-j 3` and 3 test threads; no app launch or hosted XCTest).

Output integ.md in your work directory: per PR merged (merge commit) or dropped (reason), conflicts and how resolved, quick gate result per batch with job paths. RESULT block: final head SHA, merged count, dropped list, gate status.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT HUB-INTEG-R1

## RESULT HUB-INTEG-R1
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HUB-INTEG-R1/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HUB-INTEG-R1/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label HUB-INTEG-R1 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HUB-INTEG-R1/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
