# Brief REV2-AS-M09-FLEET - yes or no on the service part of the Fleet repair

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Frozen commit `e003bfaf` (branch `task/M09-T19a-fleet-repair-service`, before the lead merged other branches into it). This round covers the repair only: `git diff 55e7a814..e003bfaf` (two commits, 26 files). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your review of c204f696: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-FLEET/findings.md` (B1 to B6, S1 to S4, notes). What the repair was told to do, with the lead's rulings: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T19-fleet-repair.md` (rulings 1 to 8 and 10) and `M09-T19a-fleet-repair-service.md` beside it. The writer's result, the new contract for the Mac app and its notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/result.md`, `interface.md`, `needs-from-library.md`. Claims to be checked, not trusted.
- Not in this round: the partner library (`src/api/fleet_api/partner.rs`, `src/auth/fleet_keys.rs`); its repair has its own approving yes-or-no from another reviewer.
- Reported executing results at e003bfaf: `cargo check --locked --all-targets`; Clippy with -D warnings; `--test cli_admission` 15 of 15; 916 library tests in the Fleet, sign-in, vault, launch-agent, operator and collector areas with one test that fails only under suite load; the repository gates.

## Task
1. For each of B1 to B6 and S1 to S4: fixed or not at e003bfaf, with path:line.
2. Look hardest at:
   - B1: is every vehicle action refused before any send at the command line and at both places where a running service would execute it (Legacy and Fleet), for every mapped action and for wake; is there any other reachable caller of the send functions; does the test drive a running service in an open window and assert that nothing was sent;
   - B2: can a configuration that carries telemetry or command-proxy sections still lead to a send, at admission, at start, or through the maintenance loop;
   - B3: the three waiting states and the two new verbs (`setup-fleet discover`, `setup-fleet activate`): can any of them let the Hub serve in a state it should refuse, send anything before the owner acts, or leave the owner in a new dead end; the writer notes that discover does not refresh the stored access token, so a late retry needs a new sign-in: is that a dead end or an honest refusal with a way out;
   - S4 and ruling 4: a successful redeem no longer switches collection on, and nothing but the activation step does;
   - S1, S2 and ruling 5: the sixth key (the binding), abandoned attempts, failures before a send, and the replay record per issuer, application and slot;
   - B6: the scope check before the replacing commit, and that the old login survives a refused grant;
   - B4, S3: the protected output paths (also through a linked parent) and the temporary file;
   - B5: wiping from the moment of decoding, part-way failures, and the pre-sized buffers; the writer notes that the JSON parser's scratch space for escaped strings is not wiped: say how far that reaches.
3. Name a new defect only where the repair itself introduces one.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-FLEET/findings.md`.

Blocking means: a secret or token can leak, be lost or be used outside its rules; anything reaches Tesla outside a window; a vehicle command can be sent; the user is left without a working login; or the offered Fleet path cannot be completed in production. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one yes or no for the service part of the Fleet repair. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: e003bfaf`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-AS-M09-FLEET

## RESULT REV2-AS-M09-FLEET
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-FLEET/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-FLEET/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-AS-M09-FLEET -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
