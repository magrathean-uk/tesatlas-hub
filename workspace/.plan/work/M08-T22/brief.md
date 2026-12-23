# M08-T22: the lead's ruling after the reviewer's yes-or-no (17 November 2026)

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M08-T22). The answer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T22/findings.md`. It confirms that the admission's decisions are unchanged and that the whole-store check is gone from the production start, and says no on one point: other work whose cost grows with the store still runs before the operator channel and the listener open. This was the one yes-or-no; the points below are done now and accepted on the lead's reading of the diff, the focused tests and a lab-guest run on a 2.28 GB store.

Your worktree `/Volumes/4TB/dev/worktrees/hub/M08-T22` is at 0e5cddb7 (your two commits merged with main as it was at 16:10 GMT). Main has moved since: first `git merge --no-ff --no-edit main` (it brings the Try Again fix, which edits `src/platform/macos_launch_agent.rs` and its tests too; if git reports a conflict, keep both sides and make it compile; a true merge, never a rebase).

1. The runtime inventory (`log_runtime_inventory`, called at `src/application/main/dispatch.rs` before the operator channel binds; it counts every pack reference and every raw observation) moves behind the opening: it runs after the operator channel is bound and the listener is open, on a blocking task, with the same log line. A slow or failing inventory can then never delay serving. A test if the order can be observed without a real listener; if it cannot, say so.
2. Make the words true: the admission reads a number of rows that grows with the number of cars, not with history or packs. Correct the doc comments and your notes.
3. No other code change. In `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T22/notes.md` add a short table of what still runs before the listener, taken from the reviewer's table and checked by you, with what each one's cost is bound to (outstanding write-ahead log, leftovers of interrupted work, number of cars, length of the credential history, one pack only for a base without a binding, first open after an older schema). The lead takes that list to the storage design task; nothing of it is changed here.

Verify in one lane entry: `cargo check --locked --all-targets`; `cargo test --locked --lib macos_launch_agent`; `cargo test --locked --lib preflight`; the tests of the serve start you touched, by name; Clippy with `-D warnings`; the layout, provenance and strict name-policy gates. Commit after every step that compiles; never push.

Done when: the three points hold at your final commit and the RESULT names it.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T22

## RESULT M08-T22
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T22/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T22/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T22 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
