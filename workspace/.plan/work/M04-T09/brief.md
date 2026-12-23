# Brief M04-T09 - implement Fence every later credential-startup transaction, including failure records after sync waits and resumed rotation

## Context
- Repository: the Hub, `/Users/owner/dev/source/teslatlas-service/hub` (public OSS Cargo workspace). Placement: branch `task/M04-T09-startup-fence` from Hub main; your worktree is the working directory.
- Acceptance criteria: the block whose heading starts "### M04-T09" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`, with its `- verify:` and `- files:` lines.
- Module rules: `/Users/owner/dev/source/teslatlas-service/.plan/ARCHITECTURE.md` (module rows, Interfaces, Conventions) and the Hub's own AGENTS.md.
- Files you own: the M04-T09 block files line (paths inside the hub worktree).
- Review to address first: /Users/owner/dev/source/teslatlas-service/.plan/work/REV3-CX-M04-T05/findings.md. Your branch holds b9d9f09 (verify passed: credential 366, collector_resilience 19). Remaining, narrow: (1) Phase B in `src/auth/credential_migration.rs` (around lines 424 and 431) checks the barrier once and then removes successive files with no fence check: call `connection.startup_fenced()?` before each removal; (2) add the routed-window expiry regressions the review names as missing, for the keyring diagnostic record, Phase B removal and resumed rotation, each failing before the fence. Nothing else. Do not edit production files in place for a fail-before check; use a scratch copy.
- Own code only (DEC-070 rule 1): never open TeslaMate source. No vehicle commands, no network to Tesla; tests use fixtures and injected stores only, never the login or default keychain; AppKit tests never steal focus.
- Build lightly: `cargo check` while developing; at most 3 jobs and 3 test threads, nice 12; run the verify once at the end (one rerun at most).
- Hub main now includes M04-T08 (b8e132e). M03-T24 (src/import/**) and M06-T19 (src/storage/data_recovery*, backup files) and M06-T17 (backup password) are other writers; do not touch their files. Heavy cargo runs go through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 7200 -- ...`.
- Repository conventions: CLAUDE.md and AGENTS.md at the workspace root.

## Task
1. If the review is a file path, read it and address every numbered item before anything else; each item ends up fixed, or answered with a reason in the RESULT. If it is not a path and not none, it is the instruction itself (for example a rebase onto the base branch with conflicts resolved): carry it out first.
2. Read the criteria and the module row. If a criterion is ambiguous, contradicts the architecture or needs files outside your ownership, stop and report blocked with the exact question.
3. No block for M04-T09: proceed only for a mechanical removal (`git rm` of the owned paths plus `.plan/CLEANUP.md` rows: path, reason, evidence, approved, commit, with the commit cell always the literal `pending`; the orchestrator fills the sha after the merge, never you); otherwise report blocked.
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
The block starts with a line that is exactly: ## RESULT M04-T09

## RESULT M04-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.

Placement note from dispatch.sh (overrides any commit step above): dispatch.sh owns the commit on this branch, so do not run git add, git commit or git rm --cached. Leave every change in the worktree. When you report done or partial, dispatch.sh commits each changed path on task/M04-T09-startup-fence with an explicit pathspec. List every changed path under changes, report done when the criteria are met, and run verification against the working tree.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T09

## RESULT M04-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T09

## RESULT M04-T09
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T09/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M04-T09/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T09 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
