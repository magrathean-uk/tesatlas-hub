# Brief REV-CX-COLLECT-GATE-PG2 - re-check COLLECT-GATE and review PG-2 as one landing pair

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Read with git show, git diff and git grep; do not check out, switch branches or build.

1. COLLECT-GATE, branch task/COLLECT-GATE-cg frozen at f2ab878f; the repair since your review is `git diff 20c9b95b..f2ab878f`. Your earlier findings: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE/findings.md. The lead's ruling: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/COLLECT-GATE-r2.md (P1 and the restart P2 fixed here; the read P2 handed to PG-2). Lead lane at f2ab878f: check and clippy clean; collect_gate_ 7, c9_ 148, live_delta_ 5, handback 58, tick 42, intake_latency 9, p3bf2 38, fleet_loop 3, r56g 15 pass.
2. PG-2, branch task/PG-2-pg2 frozen at 4f4e78d7; the change is `git diff db395b0f..4f4e78d7` (src/storage/db/import_seam_publication.rs, import_seam_ahead.rs, physical_v3_admission.rs, tests). Brief: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/PG-2.md; design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/design.md (sections 1.2 and the PG-2 entry). Lead lane at 4f4e78d7: check and clippy clean; pg2_ 5, handback 58, seam_physical_route_ 16, import_seam 133, design_later_60_ 12, kept_archive 23, live_delta_ 5 pass.

Last round for COLLECT-GATE, first for PG-2. Correctness and fence only, no style. For COLLECT-GATE's P1 and its two P2s say CLOSED or OPEN (the read P2 judged on the pair merged together). Then report only P1 or P2 defects with file, line and a concrete failure, in particular: with both branches merged, can a tick that commits while a hand-back holds the gate still make the hand-back read a sample without its charge, a position newer than its seam plan, or publish a head inconsistent with what it planned? Does the seam dry run's DEFERRED transaction with its IMMEDIATE fall-back ever write while another writer commits, or retry without bound?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE-PG2/findings.md with verdict approve or changes required.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CX-COLLECT-GATE-PG2

## RESULT REV-CX-COLLECT-GATE-PG2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE-PG2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE-PG2/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label REV-CX-COLLECT-GATE-PG2 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE-PG2/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
