# Brief HF-RESTORE - fix review blockers: #187 and two further restore findings

Repository /Users/owner/dev/source/teslatlas-service/hub; your worktree and branch come from this dispatch (base: hub local main). Scope: Hub restore path, including the restore query for #187 (src/sync/prepared_map/restore_rekey.rs, src/storage/db). This is Tier A (backup encryption): keep secrets out of logs and test output.
Issue texts: /Users/owner/dev/records/teslatlas/review-runs/pr-data/hub-blocker-issues.json (public issues); the review reports in /Users/owner/dev/records/teslatlas/review-runs/ (find each issue number in the matching report for the finding, evidence and suggested test). <unpublished security findings>. #187 is in /Users/owner/dev/records/teslatlas/review-runs/hub-05-store-core/report.md.

For each finding, one outcome: (1) a test named after the issue that fails on the base and passes after your fix (show red by reverting the fix locally, run that one test, restore); (2) the smallest fix that makes it pass without breaking neighbours; (3) one commit per finding with a pathspec. Where you show a finding is wrong, pin the correct behaviour with a test and say why in notes.md instead of changing code. Then the quick gate (DAY-RULES 25 for the Hub; for the App: cargo check, cargo clippy -- -D warnings and the tests of the changed files in tesatlas-core; Swift: build-for-testing only, and list the hosted test selectors G must run). No full suite, no push, no GitHub writes.

Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md, all of it, including rule 27 (reviews keep finding) and rule 23 (no app launch, no hosted XCTest). Every cargo, clippy, xcodebuild or test run beyond one changed-file check goes through `~/dev/planner/manager/slot --label tesatlas-HF-RESTORE -- nice -n 15 <cmd>` with -j 3 / -jobs 3 and 3 test threads.

notes.md in your work directory: per finding the commit, the test, red and green evidence (job paths). RESULT block: per finding fixed / shown-wrong / not done (why), and the quick gate status.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT HF-RESTORE

## RESULT HF-RESTORE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HF-RESTORE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HF-RESTORE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label HF-RESTORE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HF-RESTORE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
