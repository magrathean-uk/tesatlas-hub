# Brief TRIAGE-HUB - disposition of the Hub review campaign PRs

Read-only on code. Hub repo /Users/owner/dev/source/teslatlas-service/hub (public GitHub magrathean-uk/tesatlas-hub), main 3fe86550 = the review base. PR metadata (heads, files, linked issues, bodies) is in /Users/owner/dev/records/teslatlas/review-runs/pr-data/hub-prs.json and every PR head is fetched as refs/remotes/origin/pr/<n>, so no network is needed. You may run `git log/diff/show`, `git merge-tree`. Do not comment on, close, merge or push anything; do not build or run tests.

Inputs: /Users/owner/dev/records/teslatlas/review-runs/review-summary.md (Hub rows), review-blockers.md, review-checkpoints.md, and each Hub report hub-02 to hub-15 `report.md` in that folder. Skip hub-01-auth entirely (private; handled elsewhere). Release scope: the "release_scope" line of /Users/owner/dev/source/teslatlas-service/.plan/STATE.md; `edge/`, `sdk-swift/` and `viewer/` are retired packages (source kept, not built or shipped).

For every open campaign PR on tesatlas-hub (30, drafts) record in `triage.tsv` (tab-separated, header row):
pr, review (hub-NN), head_sha, head_matches_report (y/n/unknown), issues_fixed, worst_grade (blocker/medium/low/speculative, from the report), files_changed, lines (+/-), gate_receipt (job path and exit from review-checkpoints.md or the report; none if absent), independent_review (who reviewed the fix, or none), merges_clean_on_3fe86550 (y, or the conflicting files, from `git merge-tree`), overlaps (other PR numbers touching the same files), recommendation (take / take-after-fix / close), reason (one line), needs_review (y when substantive, not under about 30 lines covered by its test, and not already independently reviewed).
Close when: retired package with no effect on the shipped Hub, speculative only, duplicate or superseded by another PR or by main, or a change with no demonstrated failure. Take-after-fix when the fix is right but its receipt failed or its head differs from the report.

Also write:
- `blockers-without-pr.md`: every blocker-graded Hub issue (review-blockers.md plus any blocker in the reports) that no PR fixes: issue number, one line, files, and your size estimate (S/M/L).
- `batches.md`: integration order for the take PRs in batches of at most 8 with disjoint files, blockers first, and which batches need a review.

Output folder: the work directory this dispatch names. Return the RESULT block with counts (take, take-after-fix, close, blockers without PR) and the three file paths.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT TRIAGE-HUB

## RESULT TRIAGE-HUB
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 40 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/TRIAGE-HUB/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/TRIAGE-HUB/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label TRIAGE-HUB -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/TRIAGE-HUB/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
