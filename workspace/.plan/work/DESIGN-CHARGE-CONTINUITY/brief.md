# Brief DESIGN-CHARGE-CONTINUITY - one rule table for charge records that cross a window boundary

<task>
Read-only design. Real case on G's Hub (<date>): window 22 recorded a charge already in progress with 9.5 kWh where 8.90 were added in the span, because the record took the car's whole session counter after the old rule's mixed-source odometer test reset its baseline. Three implementation rounds (branch task/CHARGE-SEGMENT-ENERGY-cse, 05d5c753 then 8826e4ad and 61fd8b0f) each fixed the cases raised and opened new ones; the two Codex reviews list them all: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-CSE/findings.md and /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-CSE/findings.md; author notes /Users/owner/dev/source/teslatlas-service/.plan/work/CHARGE-SEGMENT-ENERGY/notes.md. The lead parks that branch and changes approach: design first. One outcome: a design note with a single rule table that decides, for a charge record that starts or ends at a window boundary, the baseline and whether the session fee applies, for every case in both reviews plus the real case (new plug-in after a window opens; continuation across a hand-back with and without a restart or an upgrade; counter dips within the existing tolerance; real car resets; coarse and fine odometer movement; Complete then top-up with the cable in; recovered gap charges; known-zero and unknown opening counters; idle vehicles, including ones that never charge), each with the expected rows and fees, and the evidence the Hub actually has for each decision (the stored window-end mark, parked snapshot, cable state, odometer sources, counter history). Then split the work into tasks of one outcome each, with files and tests (each review case becomes a test).
</task>

<rules>
Read hub code with `git -C /Users/owner/dev/source/teslatlas-service/hub show <ref>:<path>` and `git grep` on main and on task/CHARGE-SEGMENT-ENERGY-cse (never check out or build). No Hub, service, network or Keychain access. You may use up to three Haiku Explore subagents. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/design.md. End with the RESULT block, at most 8 lines: the core rule in two sentences, the tasks in order with model and Tier, and any case the Hub cannot decide from its evidence.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DESIGN-CHARGE-CONTINUITY

## RESULT DESIGN-CHARGE-CONTINUITY
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label DESIGN-CHARGE-CONTINUITY -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
