# Brief REV-M02-T13 - independent review of M02-T13 at 7c80898

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `7c80898` (branch `task/M02-T13-owner-car-discovery`). Review `git diff de23ee9...7c80898` only.
- Criteria: the block "### M02-T13" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: on 7c80898, umask 022: lib credential_sign_in 32 passed, lib owner_discovery 6 passed, bin teslatlas-hub sign_in 8 passed, lib collection_window 49 passed (writer's runs, loopback stub only). You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: You reviewed the exchange at de23ee9 (REV-M02-T12, four findings). This diff (de23ee9..7c80898, ignoring the merge of main 194ab09 at 3c79d6d) holds the four fixes (61aa62d, 1503690, 90b3d6f, 4e02f5b) and car discovery (3c6629b to 7c80898). Check: (A) each of the four findings is really closed, and in particular finding 4: a closing window now waits without limit while an exchange holds its permit, where the design asks for the existing grace limit; can a stalled exchange, persistence or discovery keep a window from closing or the host claim from being handed back, and is every wait under the permit bounded by a deadline that cancellation cuts; (B) vault custody: taking the vault from a running collector cannot leave two holders, lose refresh exclusivity, or leave the collector stopped for good after a refused or failed sign-in; (C) discovery: it cannot reach any host but Tesla's pinned owner host, only through the egress gate with an Open window, only with the vault's own pair; the list is bounded and strictly parsed; a failure leaves the pair and no car; the resume path (same material within 10 minutes, same process) cannot be used to mint a second chain, replay an exchange, or configure cars for a different stored pair; (D) no token, code, verifier, VIN or name in output, logs, errors or Debug; (E) the deleted-binding function added in src/storage/db/credential_pairs.rs cannot remove a committed pair or another attempt's binding. Rule 1 (DEC-070): do not open TeslaMate source. Correctness and security only; at most the blocking findings plus a short list of non-blocking ones..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T13/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T13/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 7c80898`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M02-T13

## RESULT REV-M02-T13
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T13/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T13/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-M02-T13 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
