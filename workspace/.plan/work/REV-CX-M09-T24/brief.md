# Brief REV-CX-M09-T24 - review of the contracted refusal lines for the `setup-fleet` verbs

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. The change is one commit, `fc05e624` on branch `task/M09-T24-fleet-refusal-lines` (parent 7cdf8930, the Fleet line). Files: `src/application/main/control.rs`, `tests/cli_admission.rs`, `macos/TesatlasHubApp/TesatlasHubAppTests/FleetSignInFlowTests.swift`, the new fixture `macos/TesatlasHubApp/TesatlasHubAppTests/Fixtures/fleet-refusal-lines.json`, `provenance-manifest.json`. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- What it is for. The contract (sections 1 and 11 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`) says a `setup-fleet` refusal is the bare line `<code>: <text>` on standard error, and the Mac app's `HubFleetRefusal.parse` reads that form. Before this change every verb but `figures` printed the binary's name first, so the app showed raw text. The acceptance: block `### M09-T24` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`. The writer's result and notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T24/result.md`, `notes.md`.
- The writer states: all Fleet verbs except `figures` go through one report path; other commands keep `report_outcome`; no exit code changed; the command-line test checks 29 cases over 11 codes as whole lines and writes the fixture the app test parses; some sign-in refusals print their code twice because `setup_refusal` in `dispatch.rs` is shared with Legacy `setup` (left as it is).

## Task
Report every defect class once, with file and line and a concrete failure (state, event, wrong outcome). In particular:
1. Coverage: is there any `setup-fleet` verb or refusal path (including errors raised before the verb's own code runs, such as argument parsing, configuration loading or a store that cannot open) that still prints a line the app cannot parse?
2. Scope: did any non-Fleet command's output, or any exit code, change?
3. Success paths: does any Fleet verb's success output or standard output change?
4. The fixture loop: can the Rust test pass while the fixture and the binary disagree, or can it write the fixture in a way that leaves the tree dirty in a normal `cargo test` run on a clean checkout?
5. The doubled code: does the app read the right code for those lines, and does anything else (logs, the app's shown text) now show the code twice?

## Output
`/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T24/findings.md`: verdict `approve` or `changes required`, then the findings. Correctness only, no style.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-M09-T24

## RESULT REV-CX-M09-T24
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T24/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T24/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CX-M09-T24 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
