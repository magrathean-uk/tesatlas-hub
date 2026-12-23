# Brief REV-CL-M04-T12 - the one review of the live-connection outage handling at effaad3b

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `effaad3b` (branch `task/M04-T12-stream-outage`). Review `git diff 878cd3ca...effaad3b` (three commits, eight files under `src/collection/tesla_stream/` and `src/collection/collector/`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. A GPT model (Codex) wrote it.
- Why it exists. On <date>, during a drive, two loggers held logins for the same car: this Hub and another logger. Tesla's legacy live stream serves one listener per car. While the other logger held it, every Hub attempt failed within 1 to 8 seconds (`stream_outage source=protocol_violation`), the Hub's retry gaps grew, and recovery took 614 seconds in one case and never came in another; that part was recorded from polling only, 25 times coarser. Sessions that worked ended after exactly 301 seconds (`transport_ended`). The task: record the exact reason a session was refused or ended, fall back to polling promptly, keep trying to get the stream back without long gaps, and notice a second listener. Task brief: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M04-T12-stream-outage.md`; acceptance: the block "### M04-T12" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M04-collection.md`; the writer's diagnosis and checklist: `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T12/notes.md`, evidence `evidence.md` beside it. Claims to be checked, not trusted.
- Reported executing results at effaad3b: all-target check; 260 stream tests, 8 outage tests, 8 m04_t12 tests; Clippy with -D warnings; the repository gates. The whole suite has not run on it.

## Task
1. Reasons: is each way a stream session can be refused or end now recorded as a fixed class that names what happened (and nothing of the car's data or identity), and is "another listener holds the stream" told apart from a network fault, an expired token and a sleeping car, as far as the wire lets the Hub know? Where the wire does not let it know, does the code say "unknown" rather than guess?
2. Retry cadence: "normal stream reconnect waits are capped at thirty seconds". Follow every path that schedules a reconnect: what is the shortest and the longest gap now, in each failure class, including a refusal that repeats for hours (the second-listener case)? Can the Hub now send connection attempts to Tesla at a rate that a rate limit or an abuse rule would answer, where it did not before? Is every attempt still asked at the egress gate, and does everything stop at window expiry and while the car sleeps (no attempt may wake it)?
3. Fallback: when the stream is refused or ends, does polling take over within one interval, without a gap in what is stored and without storing the same observation twice when the stream comes back?
4. The 301-second end of a healthy session: is it treated as a normal end with an immediate reconnect, and can the join between two sessions lose or double positions?
5. Interplay with the collector's state machine: can the new paths leave the collector stuck in a state that never polls and never streams, or flapping between the two?
6. The tests can fail for the faults they are named for; name any that cannot.

Report blocking defects, then at most five should-fix items, then at most three notes, each with path:line and the concrete sequence. Blocking means: collected data can be lost or doubled; a sleeping car can be woken; Tesla is contacted outside an open window or at a rate that risks the account; the collector can stop collecting. No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M04-T12/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one review of this change: list every defect now.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: effaad3b`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CL-M04-T12

## RESULT REV-CL-M04-T12
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-CL-M04-T12/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-CL-M04-T12/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CL-M04-T12 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
