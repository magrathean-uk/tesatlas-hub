# Brief DESIGN-M03-T26 - design: the Hub repairs broken drives on a schedule

Read-only design. Hub repository /Users/owner/dev/source/teslatlas-service/hub (read with git show at main; do not build). Inputs: the task block "### M03-T26" in /Users/owner/dev/source/teslatlas-service/.plan/milestones/M03-import.md, the M03-T25 work in /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T25/notes.md (how the import treats broken drives today), and the live 4.5.0 import counts in /Users/owner/dev/source/teslatlas-service/.plan/work/TM450-PIN/notes.md (83 unclosed, 83 broken drives, 83 detached positions).
G's words (17 Nov 2026): "in the hub, we could have a implementation which fixes these every month or so".
Rules: TeslaMate source code is never opened; its documented behaviour and DB schema are fair inputs. No positions, addresses or place names in output; counts only.
Write /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T26/design.md (at most 150 lines): which rows count as broken; what one repair does (e.g. joining a run of fragments to the drive they belong to, closing an unclosed drive); what it never touches (drives the Hub collected itself, anything a person edited); how often it runs and its trigger; how the result is shown to the user and undone; storage and sync effects (how the App learns about a repaired drive); failure and restart behaviour. Then replacement task blocks for the plan: 1 to 3 tasks, each with files, acceptance criteria and a verify command, in the same format as the other "###" blocks in that milestone file. End with any decision only G can make (prefer none; pick sensible defaults).


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DESIGN-M03-T26

## RESULT DESIGN-M03-T26
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T26/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T26/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label DESIGN-M03-T26 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
