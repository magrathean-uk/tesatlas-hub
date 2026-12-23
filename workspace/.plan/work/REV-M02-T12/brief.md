# Brief REV-M02-T12 - independent review of M02-T12 at de23ee9

## Context
- Repository `/Users/owner/dev/source/teslatlas-service`, frozen commit `de23ee9` (branch `task/M02-T12-owner-sign-in-exchange`). Review `git diff b4c1e05...de23ee9` only.
- Criteria: the block "### M02-T12" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M02-token-guard.md`; DEC-070 and DEC-071 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` (rule 1: own code only, no TeslaMate source).
- Coordinator runs: cargo test --locked --lib credential_sign_in: 24 passed; cargo test --locked --bin teslatlas-hub sign_in: 4 passed (writer's runs, loopback stub only). You are the other vendor, in a fresh context.

## Task
1. Correctness within the block's scope; skip style. Focus: The service's setup now exchanges the owner sign-in code itself (src/auth/credential_sign_in/exchange.rs, owner_client.rs, the setup backend in src/application/main/dispatch.rs). Check: (1) no path reaches the token endpoint unless the process-wide egress gate reports an Open window, including redirects, retries, DNS or connect before the permit, and a window that closes mid-request; (2) only a validated exchange answer is stored, with the own-login origin, and no input anywhere accepts a token; a failure at any step leaves no pair, binding or keyring; (3) the endpoint, client and redirect are fixed constants that cannot be overridden by configuration, environment or request material in a production build, and TLS and host checks cannot be bypassed (the loopback stub must be test-only); (4) the response is bounded and strictly parsed, and no code, verifier or token reaches output, logs, errors, panics or Debug; (5) reused-code refusal and its restart limit; the credential_connection_taken case when the collector holds the vault; the refresh constants now pointing at the shared definition keep the one refresh fence intact. The writer reports vehicle discovery is not wired (setup reports not_run); that is a known gap for a follow-up, not a finding. Rule 1 (DEC-070): do not open TeslaMate source. Correctness and security only..
2. Rule 1: flag anything that looks copied or adapted from another project, or an attribution marker.
3. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T12/findings.md`: numbered findings, each blocking or non-blocking, with path:line and the required fix. Write no code.

## Constraints
- Read-only except `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T12/`. No builds and no git writes.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: de23ee9`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-M02-T12

## RESULT REV-M02-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M02-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-M02-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
