# Brief M09-T10 - implement the task of that id from milestone M09 (takeover and onboarding)

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub` (public, Rust plus a macOS app). Your working directory is NOT the Hub. Create your own Hub worktree first, branching from the rename branch (not from main): `git -C /Users/owner/dev/source/teslatlas-service/hub worktree add -b task/M09-T10-fleet-partner /Volumes/4TB/dev/worktrees/hub/M09-T10 task/M08-T12-hub-rename`. Work only there. Never edit the Hub main checkout, the rename worktree `/Volumes/4TB/dev/worktrees/hub/M08-T12` or another task's worktree.
- That base is the tree after the product rename to Tesatlas: file and identifier names that the plan text gives in the old spelling have the new spelling in your worktree; find them by content. Never write the old spelling into new prose; old-name literals survive only on lines marked `rename:keep`.
- Criteria: the block whose heading starts "### M09-T10" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`, with its verify and files lines. Design (read the part for your task, the facts in section 0 and the lanes in section E): `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-TOKEN-ONBOARDING/design.md`; code surveys beside it (`survey-token.md`, `survey-fleet.md`, `survey-onboarding.md`). Decision: `## DEC-172` and `## DEC-173` in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- Own code rule (DEC-070 rule 1): never open TeslaMate's source code; its database schema, documented behaviour and public interfaces are fair inputs.
- Other writers are working in parallel on other M09 tasks; stay inside your files line. If you need a change in a file another task owns (design section E), add the smallest hook and list it in the RESULT.

## Task
1. Implement the smallest change that meets every criterion of M09-T10, with the tests the criteria name. Exercise every failure path the criteria imply.
2. Develop with `RUSTUP_TOOLCHAIN=1.98.1 nice -n 12 cargo check --locked --tests -j 3`. Run the verify command once at the end through a heavy slot and WAIT for the slot however long: `run-job /Volumes/4TB/dev/jobs/teslatlas-service/hub-M09-T10-verify -- ~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M09-T10 -- /bin/bash -c 'cd /Volumes/4TB/dev/worktrees/hub/M09-T10 && export RUSTUP_TOOLCHAIN=1.98.1 && <verify command with -j 3 and --test-threads 3>'` (let run-job create the folder). Then Clippy once: `cargo clippy --locked --all-targets -j 3 -- -D warnings` through the slot.
3. Commit with explicit pathspecs and conventional messages as each part lands. Never amend, push, merge or tag. `git status --porcelain` empty at the end.

## Constraints
- Keychain (hard): no Keychain call of any kind on this Mac; never run `security`. Tests use injected stores and fixtures only. No real Tesla traffic, no network. Never print or store a secret, token, key, pairing link, address or coordinate; fixtures must be obviously synthetic.
- Do not install, load, start or stop anything on this Mac; the installed Hub service belongs to the owner.
- Write nothing under any `.plan/` except `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T10/` (notes).
- No new dependencies unless the criteria name them.

## Done when
- Every criterion is met, the verify command and Clippy pass at the branch head, and the RESULT gives the head sha, files changed, test counts, each criterion met or not, hooks added in files you do not own, and what the next task in your lane needs to know.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T10

## RESULT M09-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T10/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T10 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
