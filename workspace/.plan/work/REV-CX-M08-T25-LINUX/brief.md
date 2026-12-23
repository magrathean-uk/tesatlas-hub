# Brief REV-CX-M08-T25-LINUX - yes or no: the Start check moved to a module every Unix platform compiles

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `04ae9fb9` (branch `task/M08-T25-LINUX-preflight-linux`), one commit over `00c05d06`. Read with `git show`, `git diff 00c05d06..04ae9fb9` and `git grep`; do not check out or switch branches.
- Background. Since M08-T25 (which you reviewed twice: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T25/findings.md` and `REV2-CX-M08-T25/findings.md`) the binary's `preflight` verb called `macos_launch_agent::start_preflight`, a module exported only on macOS, so the Hub no longer compiled for Linux. The lead's brief for the fix: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25-LINUX/start.md`; the writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25-LINUX/notes.md`; its result: `result.md` in the same folder.
- The writer states: `start_preflight` never calls launchd; it now lives with its folder and clock checks in the new `src/platform/start_preflight.rs`, compiled on every Unix platform; the macOS module re-exports it, so macOS keeps the same name, answers and reads; the idle and awaiting-sign-in rules belong to the macOS serve admission and stay macOS-only; on Linux `preflight` leaves both out and checks every Hub as a configured one, as it did before M08-T25.
- Reported executing results at 04ae9fb9: `cargo check --locked --all-targets`; Clippy with -D warnings; library tests at umask 022 and 077: `preflight` 20 (19 earlier and 1 new), `macos_launch_agent` 73, `production_start_admission` 3, `diagnostics` 27, `doctor` 18; the binary's `preflight` tests 2; the compile check for aarch64 Linux passes (`cargo-zigbuild check --locked --all-targets`); the four gates.

## Task
Answer yes or no: is this change safe to land? Check in particular:
1. macOS, unchanged behaviour: is the code in the new module the code that left `macos_launch_agent.rs`, with the same order of checks, the same reads, the same answers, codes and words? Name every difference that is more than a move (signatures, visibility, the clock, the two macOS-only rules now passed in or gated) and say for each whether a macOS answer or read can change. Do the zero-read and bounded-read assertions of M08-T25 still bind the moved code?
2. The contract your second review accepted (the six rulings of `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/repair.md`): does every named state keep its answer on macOS?
3. Other platforms: what does `preflight` answer on Linux for a never-configured Hub, an idle Hub awaiting sign-in, and a configured one? Is it what the verb answered on Linux before M08-T25 (main `7a6e17b5`)? Does anything on Linux now claim a check that did not run?
4. The cfg gates: can the new module, the re-export and `dispatch.rs` compile on macOS, on Linux and under `cfg(test)` on both, with no path that names a macOS-only item from shared code? Is the new unit test meaningful on both branches?
5. Scope: only the four files, no change to the service's own start admission.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T25-LINUX/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 04ae9fb9`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M08-T25-LINUX

## RESULT REV-CX-M08-T25-LINUX
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T25-LINUX/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T25-LINUX/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M08-T25-LINUX -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
