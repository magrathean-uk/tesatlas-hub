# M08-T25-LINUX - main must compile for Linux again: the `preflight` verb calls a macOS-only module

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label `prio-M08-T25-linux`; all eleven rules). Your branch is new, cut from main (00c05d06).

Why. Since M08-T25 landed (f92404c9), the Hub does not compile for Linux. The lead's compile check for aarch64 Linux fails with one error: `src/application/main/dispatch.rs:1266` calls `tesatlas_hub::macos_launch_agent::start_preflight(&config)`, and `src/lib.rs:42` exports that module only under `cfg(target_os = "macos")`. The Hub names Linux as a target, the outside review's cloud sessions build on Linux, and yesterday's lesson already says: code that is compiled on every platform must not name a macOS-only module. M08-T25's contract and notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/` (start.md, repair.md, the writer's notes); its reviews: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T25/findings.md` and `REV2-CX-M08-T25/findings.md`.

The check that must pass, in the lane (it compiles only, with zig as the C compiler; about two minutes when the cache is warm):
`/Users/owner/dev/source/teslatlas-service/scripts/dev/day-lane.sh prio-M08-T25-linux -- /bin/bash /Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/linux-check.sh <your worktree> <a job folder under /Volumes/4TB/dev/jobs/teslatlas-service/>` (start it as rule 2 says; the result line is `LINUX RESULT 0`).

The task:
1. Read what `start_preflight` does and why it sits in the macOS launch agent module. Decide by what it does, not by where it is: the part that answers "would the service start and collect" on bounded reads (configuration, folders, store admission, credential and window state) is not macOS-specific and Linux needs it for the same `preflight` verb; a part that asks launchd is macOS-only.
2. Make `preflight` compile and answer on every platform: the platform-neutral part runs everywhere; anything launchd-specific stays under `cfg(target_os = "macos")`, and on other platforms `preflight` leaves that part out without claiming it. Prefer moving the neutral code to a module that every platform compiles over a stub that returns "unsupported"; if you must stub, the answer has to say plainly what was not checked. On macOS nothing changes: same answers, same codes, same words, same reads (the zero-read and bounded-read tests of M08-T25 must pass unchanged).
3. Search for the same fault elsewhere: every use of a module, type or function that is exported or defined only under `cfg(target_os = "macos")` from code that compiles on other platforms (the binary's dispatch, shared tests under `cfg(test)` without a platform gate). Fix what the Linux check reports until it is clean for `--all-targets`. Do not chase the Linux warnings (unused imports in tests); list their count in your notes.
4. Tests: all `preflight`, `macos_launch_agent`, `production_start_admission`, `diagnostics` and `doctor` library tests and the binary's tests that cover `preflight`, by name, under umask 022 and 077; `cargo check --locked --all-targets`; Clippy with `-D warnings`; the Linux check above; the four gates. If the non-macOS path has logic of its own, give it a unit test that compiles on every platform, and say in your notes that on this Mac it could only be compiled for Linux, not run.

Limits: `src/application/main/dispatch.rs`, `src/lib.rs`, the module(s) that hold the preflight, and their tests. No change of the contract of `preflight` on macOS, no change to the app, no new dependency. No app tests (on hold on this Mac; the lane refuses them).

Notes go to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25-LINUX/notes.md`: what you moved or gated and why, what `preflight` answers on Linux, the test counts, the Linux check's result line.

Done when: `LINUX RESULT 0` on your final commit, the macOS tests of point 4 pass, and the RESULT names the commit and the counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T25-LINUX

## RESULT M08-T25-LINUX
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T25-LINUX/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T25-LINUX/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T25-LINUX -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
