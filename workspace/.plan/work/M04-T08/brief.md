# Brief M04-T08 - implement Close the M04-T05 review findings (window-fenced credential startup, one tick transaction, pack cleanup after install)

## Context
- Repository: the Hub, `/Users/owner/dev/source/teslatlas-service/hub` (public OSS Cargo workspace). Placement: branch `task/M04-T08-collection-review-repair` from Hub main f0d1703; your worktree is the working directory.
- Acceptance criteria: the block whose heading starts "### M04-T08" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`, with its `- verify:` and `- files:` lines. The earlier M04 blocks (T01, T02, T06, T07) in that file give the original intent.
- Module rules: `/Users/owner/dev/source/teslatlas-service/.plan/ARCHITECTURE.md` (module rows, Interfaces, Conventions) and the Hub's own AGENTS.md.
- Files you own: the M04-T08 block files line (paths inside the hub worktree).
- Review to address first: continue from the branch state; do not restart. Finding 3 is committed (56e7a9a). The fixes for findings 1 and 2 are in the worktree, uncommitted, restored by the lead from your saved patch (the fail-before revert is undone; backup of the timed-out tree in /Volumes/4TB/dev/jobs/teslatlas-service/M04-T08-rescue/). Commit findings 1 and 2 with their tests, run the verify once and the lint once, then report. Do not repeat the fail-before experiment by editing production files in place; if you need it, do it in a scratch copy. Findings: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M04-T05/findings.md.
- Own code only (DEC-070 rule 1): never open TeslaMate source. No vehicle commands, no network to Tesla; tests use fixtures and injected stores only, never the login keychain; AppKit is not in scope.
- If a heavy slot is busy, run cargo through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 7200 -- ...` so it waits instead of deferring.
- Build lightly: `cargo check` while developing; at most 3 jobs and 3 test threads, nice 12; run the verify once at the end (one rerun at most).
- Repository conventions: CLAUDE.md and AGENTS.md at the workspace root.

## Task
1. If the review is a file path, read it and address every numbered item before anything else; each item ends up fixed, or answered with a reason in the RESULT. If it is not a path and not none, it is the instruction itself (for example a rebase onto the base branch with conflicts resolved): carry it out first.
2. Read the criteria and the module row. If a criterion is ambiguous, contradicts the architecture or needs files outside your ownership, stop and report blocked with the exact question.
3. No block for M04-T08: proceed only for a mechanical removal (`git rm` of the owned paths plus `.plan/CLEANUP.md` rows: path, reason, evidence, approved, commit, with the commit cell always the literal `pending`; the orchestrator fills the sha after the merge, never you); otherwise report blocked.
4. Implement the smallest change that meets every criterion, with tests where the criteria or the module conventions call for them.
5. Run the verify command from the criteria block until it passes; also run the module verification command when it differs. Without a criteria block, the module verification command is the verify command.
6. Commit in small conventional commits on the current branch with an explicit pathspec, for example `git add -- <paths>` then `git commit -m "feat(scope): title" -- <paths>`. Commit as you go, after each criterion that works, so a timeout loses nothing.
7. Before reporting, run the repository lint command once (the lint entry in the Conventions of `.plan/ARCHITECTURE.md`, or in your module's row) and fix what it reports on your files; not after every edit.

## Constraints
- Edit only paths matching the owned files. Never touch `.plan/`, other modules or shared config unless it is listed there.
- Never `git add -A`, `git add .` or `commit -a`; never push, merge, switch branches, create tags or rewrite published commits. Rebase only when the review asks for it, or `git rebase <base>` on your own task branch before the final verify when it is behind base.
- Lists such as `ci/retired-paths.txt` are append-only: add lines, never reorder or delete existing ones. A task that removes a documented path owns `ci/docs-baseline/` for that change; if the files line omits it, raise it as a question.
- Before reporting, check each factual claim you wrote in an owned doc against the file it names, and exercise every failure and retry path the criteria imply (not only the happy path). When a test fixture pins a value you changed (a marker, a version), update it in the same run. No calendar dates in doc prose unless the date is a recorded fact.
- Code or CI changes: before reporting, run one negative case per new check (an input that must fail) and quote its fail output in `verification:`.
- Document rewrites: grep the removed terms across the file and each cited path, and list every survivor in the RESULT.
- Parser or checker tasks: list the token delimiters and edge cases from the DEC entries before coding, and test each.
- Before writing an evidence path, check it for untracked files left by an earlier attempt; read them first and never overwrite them blindly.
- No new dependencies unless the criteria name them. No secrets, tokens or credentials in code, tests or commits.
- Do not change an interface listed in ARCHITECTURE.md; raise the need as a question instead.
- Nothing beyond the criteria; note follow-ups under risks.

## Done when
- Every criterion is met and the verify command passes on the committed branch head (verification shows the command and pass); the repository lint ran once and is listed there too.
- `git status --porcelain` in the worktree is empty.
- changes lists every committed file; the summary marks each criterion met; with a review, each item is listed as fixed or answered.
- The RESULT block is at most 60 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T08

## RESULT M04-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T08 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T08

## RESULT M04-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T08 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T08

## RESULT M04-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T08 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T08

## RESULT M04-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T08/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T08 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
