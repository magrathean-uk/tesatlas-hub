# M09-T21 repair - `setup-fleet figures` after its review: four points

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T21; all eleven rules). Your branch is task/M09-T21-fleet-figures (7c5688bc). First `git merge --ff-only task/M09-T19a-fleet-repair-service` (37ee797a: the Fleet line after it took main 0746980d; your commit is in it), then repair on top. The review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T21/findings.md` (reviewed at 37ee797a; read R1 to R4 in full, their path:line references are to that commit). The contract: section 12 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`. This is the one repair; the reviewer then answers yes or no once.

Why it matters. The Mac app's consent page shows exactly this verb's answer and records the owner's acceptance of it before the first billed request. A figure the service does not act on, or an answer the app's reader rejects, breaks that consent.

The lead's rulings:
1. R1, the truth of every interval. A polling interval that the scheduler cannot act on as written must never be stated, and the service must not run with it either. Put the bound where both meet: the shared cadence validation refuses, for every Fleet polling interval (state check, inventory and updating included), a value that the scheduler would replace with its fallback or cannot represent as a deadline on a supported platform; choose the bound from the scheduler's own arithmetic, state it in one constant, and use that constant on both sides. The verb then answers `collector_cadence_invalid` for such a configuration and the service refuses it at start with its existing cadence refusal. Test: for the reviewer's example and for the largest accepted value of each interval, the deadline the scheduler really constructs equals the stated figure; one above the bound is refused by the loader, by the verb and by the start admission.
2. R2, nothing written. The verb is handled before the development journal is initialised and before any command event is recorded: with the development variables set it creates and changes nothing in the journal folder, and with an unusable journal folder it still answers. Tests through the built binary for both cases (a usable folder stays byte-identical and gains no file; an unusable one does not turn the answer into a journal error).
3. R3, the streams. On success standard error is empty, also for a configuration with an accepted deprecated spelling; on a refusal standard error is exactly the one contracted line. The loader's diagnostics for this invocation are collected instead of printed; they are dropped (this verb is read by a program). Do not change what other verbs print. Test through the built binary with the deprecated table of the reviewer's example, success and refusal.
4. R4, the refusal line. First read what the app parses (`HubFleetRefusal.parse` in `macos/TesatlasHubApp/TesatlasHubApp/HubController.swift` on the branch task/M09-T12-fleet-app, with `git show`; do not edit the app) and what the other `setup-fleet` verbs of sections 10 and 11 print. There is one convention for all of them. If the other verbs print the binary's `tesatlas-hub: ` prefix and the app reads that, section 12 is wrong: correct the section to the common form and keep the code. If the others print the bare `<code>: <text>` line, make this verb do the same. Either way the tests assert the whole standard error line for all four refusal codes, not a substring. Say in your notes which case it was.

Limits: `src/runtime/fleet_figures.rs`, the verb's dispatch in `src/application/main/dispatch.rs` and `control.rs` as far as point 2 needs, the cadence validation in `src/runtime/config.rs` and the scheduler constant it shares, `tests/cli_admission.rs`, section 12 of the interface note if point 4 requires it. No app file. No change to the answer's shape.

Verify in one lane entry, umask 022: `cargo check --locked --all-targets`; `cargo test --locked --lib fleet_figures`, `config`, `scheduler` and `production_start_admission` by name; `cargo test --locked --test cli_admission`; Clippy with `-D warnings`; the Linux compile check `/bin/bash /Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/linux-check.sh <your worktree> <a job folder on the 4TB>` (result line `LINUX RESULT 0`); the four gates. No app tests.

Notes go to `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T21/repair-notes.md`: one section per point, with the bound you chose and why. Done when: the four points hold at your final commit and the RESULT names it and the test for each.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T21

## RESULT M09-T21
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T21/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T21/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T21 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
