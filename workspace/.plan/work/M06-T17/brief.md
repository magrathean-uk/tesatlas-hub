# Brief M06-T17 - finish the backup password repair: rebase, tests at head, and the CR-1 guest proof bound to source

## Context
- Hub repository, branch `task/M06-T17-keychain-password-repair` at 6993f60; your worktree `/Volumes/4TB/dev/worktrees/hub/M06-T17` is the working directory. Continue from the branch state; do not restart or rework anything already committed. CR-2 to CR-8 are fixed.
- Earlier brief (rules, owned files, criteria pointer): `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/brief.md`. Your predecessor's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/job-*/progress.md` and `output.md` in that folder.
- The open review item: CR-1 in `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T17/findings.md` (read its "evidence assessment": the earlier guest log did not prove which executable ran; it needs the source commit and sha256 of each binary and `codesign -dvv` output, for two product builds).
- Guest scripts from the earlier runs: `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/probe2/` (`host-run4.sh`, `host-run5.sh`, `guest-hub4.sh`, `guest-hub5.sh`, `verify5.sh`). Guest: Tart VM `<lab-guest>` under `/Volumes/4TB/dev/lab/VM` (`./vm-tart`), admin, Mac key already installed. Never touch `macos27-base` or another project's guests.
- Host rule text: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/HOST-RULE.txt`, with `hostload.sh run --strict --wait 7200`.

## Task
1. Rebase the branch onto Hub main (`git rebase main`; main is da80b1d and now holds M06-T19, which touched the backup Swift files). Resolve conflicts by hand, keeping both M06-T19's truthful-completion and Finder-metadata behaviour and this task's service-owned password item and app hand-off. `cargo check --locked --tests` after it.
2. At the rebased head, once, in one heavy slot under run-job (folder under `/Volumes/4TB/dev/jobs/teslatlas-service/`, let run-job create it): `cargo test --locked --lib backup_ -- --test-threads 3` and `scripts/test-macos-appkit-focused.sh BackupSettingsTests`.
3. The CR-1 proof, in the guest only, inside a heavy slot, guest stopped at the end: build the product at the old commit 4e29495 and at the rebased head; for each record the source commit, the sha256 of the app executable and of the embedded service, and `codesign -dvv` of both; then run the hand-off journey in the guest so the log shows the old build's behaviour and the new build's behaviour with messages that exist only in the matching source. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/evidence.md` with the table (build, commit, sha256, identifier, team, result) and the path of the raw guest log.
4. Commit with explicit pathspecs; `git status --porcelain` empty at the end.

## Constraints
- Keychain (hard): no Keychain call of any kind on the host Mac except what codesign does when signing. Never run `security` on the host. Every Keychain proof runs in the guest. One system dialog or a securityd incident on the host: stop and report; never kill a process that is waiting on a dialog.
- The VM boots only inside the heavy slot and is stopped when the run ends. No simulator.
- No push, merge, tag or branch switch. Never amend. No secrets or passwords in logs, evidence or commits (test passwords must be obvious fixtures).
- If a fail-before or probe script edits a production file in place, restore it and confirm `git diff --quiet` before any commit.
- Start long jobs as background commands and wait for their completion; do not poll or sleep.

## Done when
- The branch is rebased on da80b1d, the two test runs pass at its head with counts in `verification:`, and `evidence.md` binds both builds to their source as CR-1 asks. If the guest proof cannot be completed, say exactly which step failed and what is kept; report partial, not done.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M06-T17

## RESULT M06-T17
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T17/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M06-T17/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M06-T17 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
