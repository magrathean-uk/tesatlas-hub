# Brief REV-CX-M09-T19c - yes or no on the merge of main into the Fleet line

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `def2e823` (branch `task/M09-T19a-fleet-repair-service`, the Fleet line, not on main). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A Claude model (Opus) made the merge.
- What it is. The Fleet line (parent c3a93d47) took main (parent 7a6e17b5) in the true merge `3b4d3431`. Git reported conflicts in three files, resolved by hand: `src/collection/collector/fleet_setup.rs`, `src/collection/collector/tests/runtime_and_setup.rs` and `src/platform/macos_launch_agent/tests.rs`. Two commits follow: `787acbdd` (the Fleet waiting states are decided by main's bounded production admission, with a Fleet copy of main's test that the start reads neither the whole store nor a pack) and `def2e823` (two Fleet gate tests updated for an argument main added to `EgressGate::open`). The writer's record, per conflicted file: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/merge-main.md`. Use `git show --remerge-diff 3b4d3431` to see what the hand resolution changed against git's own merge.
- Both lines had implemented the refusal of every vehicle action (main in its task M08-T18, taken from this line's repair). The rule of the merge: one implementation of each shared rule with main's codes and words, every test of both sides kept, nothing of main's later work lost (the production start on bounded reads with its inventory behind the listener, the Try Again repair of the upgrade, the intake latency figure, the live connection's outage handling, the import with broken drives, the Linux build fixes, the silent app tests), and nothing of the Fleet repairs lost (the contract is `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`).
- Reported executing results at def2e823: `cargo check --locked --all-targets`; 262 lib tests of the touched areas passed, one failed (`fleet_unknown_refresh_does_not_mask_independent_credential_failures`, which the writer says failed the same way on c3a93d47 before the merge); the command-line refusal tests; Clippy with -D warnings; two AppKit classes; the four repository gates.

## Task
Correctness of the merge only. Answer yes or no.
1. The three conflicted files: does the resolution keep the behaviour of both sides? Compare the test functions of each parent in these files with those at def2e823: is any test of either side missing, weakened or duplicated with different expectations?
2. The refusal of vehicle actions: is there exactly one implementation at def2e823, with main's code and words, and can no path of either side (the resident executor, the command line with and without its confirmation flag, the Fleet command proxy) send a vehicle command?
3. Files that both sides changed and git merged by itself (among them `src/application/main/dispatch.rs`, `src/application/main/control.rs`, `src/platform/macos_launch_agent.rs`, `src/collection/window/gate.rs`, `src/collection/collector/tests/write_guard.rs`): is there a place where the two sides' changes are each right alone and wrong together? In particular: the production start's order (admission on bounded reads, operator channel, listener, then the inventory) with the Fleet set-up verbs and waiting states; main's refusal of vehicle actions with the Fleet line's command handling.
4. `787acbdd`: are the three Fleet waiting states decided as before the merge, now without any whole-store check or pack read before the listener? Is a state admitted or refused differently than on c3a93d47?
5. The one failing test: is the writer's statement plausible from the source (the failure does not come from the merge)?

Blocking means: a behaviour or a test of either side is lost; a vehicle command can be sent; a combination that is wrong together; a Fleet state decided differently. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19c/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this merge.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: def2e823`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M09-T19c

## RESULT REV-CX-M09-T19c
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19c/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19c/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M09-T19c -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
