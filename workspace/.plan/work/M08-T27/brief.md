# M08-T27 - two boundary tests for changes made at the outside review's intake

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M08-T27; all eleven rules). Your branch is new, cut from main (0746980d). The acceptance is the block `### M08-T27` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md`; the notes it comes from are N2 and N3 of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B1-INT/findings.md`.

The task: one test for each boundary, each failing if the boundary moves.
1. `src/collection/window/controller.rs`: every hand-back end is capped at the window's signed expiry. Add the missing case: a reboot, or another close, that is seen after the expiry still yields an end equal to the signed expiry, not later. Show that the test fails when the cap is removed or moved (say how you checked, and restore the code).
2. `src/runtime/lifecycle/drive_and_charge.rs`: a gap charge is corroborated only by a strict rise of the battery. Add the missing case: a battery that returns to exactly its earlier value across the gap does not corroborate a charge. Show that the test fails when the comparison is made non-strict (say how you checked, and restore the code).

Limits: the two areas' test files only. No product change: if a boundary turns out to be wrong in the product, stop and report it instead of changing it.

Verify in one lane entry, with umask 022: `cargo test --locked --lib collection::window` and `cargo test --locked --lib runtime::lifecycle::charge_tests` (name the counts), your two tests by name, Clippy with `-D warnings`, the four gates. No app tests (on hold on this Mac).

Done when: both tests are committed, each shown to fail on its moved boundary, and the RESULT names your commit and the counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T27

## RESULT M08-T27
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T27/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T27/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T27 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
