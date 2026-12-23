# Brief REV2-CL-M09-APP - yes or no on the Mac app side of the take-over repair

## Context
- Repository: the Hub. Your working directory is a detached checkout at the frozen commit `78bfb83a` (branch `task/M09-T05-migration-app-path`). This round covers the repair only: `git diff 2e6d1ab2..78bfb83a` (five commits; `HubController.swift`, `OnboardingWindowController.swift`, `SourceDiscovery.swift` and `SourceTakeoverFlowTests.swift` under `macos/TesatlasHubApp/`). Read-only: do not edit, build or test.
- You are the independent reviewer of this part: GPT-6.1 (Codex) wrote the repair, and GPT-6 Astra wrote the review it answers. Neither is to be trusted on its own word.
- The review being answered: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-TAKEOVER/findings.md`. The app side owns: B2 (after a failed or declined take-over, "Sign in with Tesla Instead" must reach a working sign-in), B3 (a committed take-over must never be shown as "not taken over", and the keep-it-stopped warning must survive a lost reply, a restart and a failed caption write), B5 (what the app says about the first refresh must come from stored facts, not a clock comparison), S1 (discovery must find a source that is already stopped), S2 (retry after a dead connection; restart resumes the take-over step, not the import), S3 (the key field cleared on every abandoning path; the app's own copies of the key short-lived and wiped), and the comment in note N4.
- The contract with the service, which is settled and already reviewed: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T16/interface.md` (`refreshProgress`, `already_taken_over`, the awaiting-sign-in route, and the `history_import_required` refusal). The service side is on another branch; here you judge whether the app uses that contract correctly.
- The writer's result and evidence: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T17/result.md` and `evidence.md`. Reported executing results at 78bfb83a: 34 focused AppKit tests and 435 wider ones pass, none failed or skipped. Claims to be checked, not trusted.

## Task
1. For each of B2, B3, B5, S1, S2, S3 and N4: fixed or not at 78bfb83a, with path:line. Walk the sequence the original finding describes and say where it now ends.
2. Look hardest at:
   - B3: every way the app can end up saying "not taken over" (failed command, empty output, restart, `slot_occupied`, a `status` that cannot be read). Is absence ever claimed without being established? Does the warning and its acknowledgement depend only on the durable `legacyCredentials.origin`?
   - B5: every text about the first refresh and about going back to the source application. Does each of the four `refreshProgress` values, and a missing or unknown value, lead to a true statement? An unknown value must not read as "untouched".
   - B2: the route from decline to a working sign-in. Does the app write the collecting configuration the interface asks for without damaging an existing configuration, does it wait on the right signal, and what happens when a step of that route fails half-way?
   - S2: what is persisted for the pending step. It must hold no secret and no key, and a stale or corrupt record must not start anything.
   - S3 and the key: any new place where the key, the database password or the take-over input is kept, logged, written, put into defaults, or left in a retained object; the wiping of the app's own buffers on success and on every error path.
   - S1: that finding a stopped source keeps the refusals for none and for more than one, and that the stop check still means stopped.
3. Name a new defect only where the repair itself introduces one (including a test that asserts the wrong thing or forces the outcome it claims to prove).
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CL-M09-APP/findings.md`.

Blocking means: a key or token can leak, be lost or be used outside its rules; the user's Tesla login can be broken without being told; the Hub is left without a working login; or data is lost. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, no tests, no git writes, no network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one yes or no for the app side. It is not a fresh review of the take-over path or of the app.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 78bfb83a`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CL-M09-APP

## RESULT REV2-CL-M09-APP
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV2-CL-M09-APP/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV2-CL-M09-APP/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CL-M09-APP -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
