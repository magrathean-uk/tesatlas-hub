# Brief REV-CX-COLLECT-GATE - review: a poll tick commits without waiting for the publication gate

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/COLLECT-GATE-cg frozen at 20c9b95b; the change is `git diff db395b0f..20c9b95b` (src/collection/collector/tick.rs and tests). Brief: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/COLLECT-GATE.md. Diagnosis it acts on: /Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/diagnosis.md (F1). Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/COLLECT-GATE/notes.md. The lead's lane passed check, clippy and the filters collect_gate_ 5, c9_ 148, live_delta_ 5, handback 58, tick 42, intake_latency 9, p3bf2 38.
Read with git show, git diff and git grep. Do not check out, switch branches or build.

Correctness and fence only, no style. Report P1 and P2 defects with file, line and a concrete failure. Answer in particular:
1. With the gate held by a hand-back publication, can a tick's commit now interleave with that publication so that a published head, the sync mutations it carries, or the export outbox is inconsistent or double-published?
2. Is every compatibility publication deferred by a busy gate run exactly once later, including across a restart between commit and publication?
3. The author notes that discovery and Hub-event rows now commit without the gate while a hand-back holds it: is anything the hand-back reads under the gate changed underneath it?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-COLLECT-GATE

## RESULT REV-CX-COLLECT-GATE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-COLLECT-GATE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
