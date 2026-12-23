# M08-T19: the lead's ruling after the reviewer's yes-or-no (17 November 2026)

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M08-T19; all eleven rules). The answer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T19/findings.md` (reviewed ac951d81). It confirms B1, B2 and S5 as met, the scope as clean and the remaining second decode at candidate admission as harmless on this path, and says no on one point, R1: two of the tests of S2 do not yet show what they are named for. This was the one yes-or-no. The production code at ac951d81 is accepted as reviewed and goes into tonight's whole-suite run as it is; the point below is tests only, done now and accepted on the lead's reading of your diff and the lane run.

Your worktree `/Volumes/4TB/dev/worktrees/hub/M08-T19` is at ac951d81. First `git merge --no-ff --no-edit main` (main is 7a6e17b5; a true merge, never a rebase; git forecasts no conflict).

1. R1, exactly once. The once-only assertions for the comparison's reads and for the context copy's reads (`src/import/source_db/importer/seam_physical_route_handback_tests.rs`, about `:1844` and `:1863`) count only `pack-decode`. They count every authentication event of their phase instead (the decode, the reader check and the file digest, as the log names them), so that a second verification of a pack in the same phase fails the test. Show it: put a second verification back in front of the authenticated decode in a scratch change, see each assertion fail, and discard the scratch change. Say so per test.
2. R1, the damaged pack. The test for a damaged pack of the current head (about `:2235`) shows that the refusal comes from the first state lookup: the failed check is identified as that lookup's (its phase is recorded with the event, or the test asserts that no emission and no comparison event precedes it), and the test no longer depends on whether the damaged bytes happen to fail decompression.
3. Tests only. A test-only label on an event is allowed if it compiles to nothing outside tests. No production behaviour changes; if one of the two points cannot be met without one, stop and say why.

Verify in one lane entry: `cargo test --locked --lib -- handback physical_ seam stage:: prepared_map`; Clippy with `-D warnings`; all four gates. Commit with pathspecs; never push.

Done when: both points hold at your final commit and the RESULT names it, with the scratch-change result for each assertion.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T19

## RESULT M08-T19
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T19/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T19/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T19 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
