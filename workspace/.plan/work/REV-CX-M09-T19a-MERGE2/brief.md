# Brief REV-CX-M09-T19a-MERGE2 - yes or no on the Fleet line's second merge of main

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `37ee797a` (branch `task/M09-T19a-fleet-repair-service`): the merge `437f44d6` (parents `7c5688bc`, the Fleet line, and `0746980d`, main) and two test commits after it, `8f665dac` and `37ee797a`. Read with `git show`, `git diff` and `git grep` (for the resolution: `git show 437f44d6` with its combined diff, and `git diff 7c5688bc 437f44d6`, `git diff 0746980d 437f44d6`); do not check out or switch branches.
- You approved this line's first merge of main (`/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19c/findings.md`). The lead's brief for this one: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/merge-main-2-brief.md`; the writer's record, file by file: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/merge-main-2.md`; its result: `result.md` in the same folder. The Fleet line's contract: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`.
- The writer states: four conflicts resolved (`dispatch.rs`, `exchange.rs`, `macos_launch_agent/tests.rs`, `diagnostics.rs`); main's Start `preflight` is the library's and reads only bounded data, with the Fleet waiting states as a third macOS rule; every token request body is owned by its request and wiped on release, the Fleet refresh included (`FleetAuthApi::refresh` in `src/api/fleet_api.rs` changed from an unwiped copy to the wiping owner; the owner path in `exchange.rs` no longer uses `mem::take`); tests moved into two new files because of the 3000-line limit; four assertions changed and two tests no longer exist, each with its reason in the record.
- Reported executing results at 37ee797a, umask 022: `cargo check --locked --all-targets`; 528 named library tests; the binary's tests 176; Clippy with -D warnings; the Linux compile check; the four gates. One test (`fleet_keys_refuses_wide_permissions_and_busy_writer`) failed once on a lock race and passed on every rerun.

## Task
Answer yes or no: is this merge a correct union of both sides? Check in particular:
1. Token request bodies: on every path that sends a token request (owner sign-in exchange, refresh, the Fleet code exchange, the Fleet refresh, the redeem, the partner token), is the body owned by its request and wiped when the last reference drops, as main's pull request made it? Is the change in `src/api/fleet_api.rs` complete and is nothing copied into an unwiped buffer on the way (logging, retries, error paths)?
2. `preflight` and the production start: do main's bounded-read rules still hold with the Fleet waiting states added (no whole-store check, no pack opened, the zero-read assertions still binding)? Does the code compile for Linux with the Fleet verbs (no macOS-only item named from shared code)?
3. `diagnostics.rs` and `status`: free of place names, addresses and coordinates, the Fleet lines included.
4. The changed assertions and the two tests that no longer exist (the record's risk list): is each change forced by a rule of one side that the other side's test contradicted, and is the kept rule the right one (main's codes and words for shared rules, the Fleet contract for Fleet rows)? Name any assertion that was weakened without need.
5. The moved tests: moved whole, none lost (compare the test names of `7c5688bc` and `0746980d` with `37ee797a`).
6. Anything of main's 20 review fixes, of the dependency update or of the Linux fix that the resolution dropped or bypassed on a Fleet path (path admission before a store open, the listener policy on the Fleet ingress, the client claim check).

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19a-MERGE2/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this merge.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 37ee797a`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M09-T19a-MERGE2

## RESULT REV-CX-M09-T19a-MERGE2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19a-MERGE2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19a-MERGE2/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M09-T19a-MERGE2 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
