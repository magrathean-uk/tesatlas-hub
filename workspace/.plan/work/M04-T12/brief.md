# Brief M04-T12 (follow-up) - the lead's ruling after the reviewer's yes-or-no

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M04-T12). Your worktree: `/Volumes/4TB/dev/worktrees/hub/M04-T12`, branch task/M04-T12-stream-outage, head 9dcc7052. The reviewer's answer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CL-M04-T12/findings.md`. B1, S3 and S4 are accepted as fixed. One blocking point is open, which the repair itself introduced, and three notes. The review rounds are used; the points below are done now and accepted on the lead's reading of the diff and on their tests.

1. B2. An outage ends only when a session has been stable, that is, has delivered data for sixty seconds (the existing stable timer, `on_stable`). A session's first accepted frame does not end the outage and does not reset the retry schedule or the five-minute clock of the fast phase; shorter sessions leave both running; a duplicate sample alone resets nothing. So when sessions are accepted, deliver one sample and are refused again within seconds (two listeners taking the stream from each other), the fast phase still ends five minutes after the outage began, and the waits are then the slow ones until a session is stable. Tests with a stub: sessions that each deliver one sample and then end, for twenty minutes: the number of connection attempts in the first five minutes and in each later five minutes is bounded as ruling 2 of the repair brief says; and a session that stays up for sixty seconds ends the outage. Correct the older tests whose expectations rested on "one accepted frame counts as delivered data" (the reviewer names them: sc68, sc53, sc59, sc60, sc82 and the sixty-second r37 test), saying for each which rule it now follows.
2. N1. The stream-check pending flag is cleared when its check is answered, so the sixty-second limit cannot delay or cancel a check the scheduler needs for another reason. Test.
3. N3. The error type goes to the INFO record only when it does not contain the vehicle tag anywhere in it (not only when it is not equal to it). Test.
4. N5. The stable-reconnect test's log assertion that can never fail is made able to fail, or removed.

N2 and N4 are accepted as they are; say so in your notes in one line each.

Limits as in the repair brief: nothing in `tick.rs`, `owner_supervision.rs` or `src/runtime/operator/authority.rs`; the egress gate and the sleep rules are unchanged; a test file of the modules you change is always in scope. Verify in one lane entry: check for all targets; the stream, outage and m04_t12 tests by name; Clippy with -D warnings; the layout, provenance, strict name-policy and own-code gates.

Done when: the four points hold at your final commit, the worktree is clean, and the RESULT names that commit and the test for each point.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M04-T12

## RESULT M04-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M04-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
