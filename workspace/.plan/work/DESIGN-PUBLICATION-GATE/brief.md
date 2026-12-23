# Brief DESIGN-PUBLICATION-GATE - the hand-back publication holds the gate only to swap, and holes are recorded

<task>
Read-only design. Diagnosis: /Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/diagnosis.md (fixes F2 and F5). On G's Hub the hand-back publication after a service start or window close holds the publication gate for its whole run, 32 to 52 minutes (resume pending import publications, open or convert the kept base, plan and publish the 1.4 head: `src/runtime/operator/authority.rs:669-720`, `src/import/source_db/importer/physical_kept.rs:548` onwards). A separate change (COLLECT-GATE, branch task/COLLECT-GATE-cg) stops poll ticks from waiting on the gate for their commits, but every other gate user still waits. And the hand-back of a window with a local stall recorded no gap (window seq 20 reported `gaps: []` over a 34-minute stall). One outcome: a design note that (F2) lets the publication do its decoding, conversion and planning without the gate and take it only for a short final step that rechecks what it planned against (stale plan refused and redone, never a mixed head), and (F5) makes a hand-back record a gap for any stretch of the window where a local block meant nothing was committed; each split into serial tasks of one observable outcome, with files, tests, crash points and what the #60 import publication and the drive-repair layer (M03-T27b/c, binding heads to `L`) need from it.
</task>

<rules>
Read hub code with `git -C /Users/owner/dev/source/teslatlas-service/hub show <ref>:<path>` and `git grep` on main and on task/COLLECT-GATE-cg, task/M03-T27b-t27b (never check out or build). No Hub, service, network or Keychain access. You may use up to three Haiku Explore subagents. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/design.md. End with the RESULT block, at most 8 lines: the tasks in order, each with its model (Sonnet or Opus) and whether it is Tier A.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT DESIGN-PUBLICATION-GATE

## RESULT DESIGN-PUBLICATION-GATE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label DESIGN-PUBLICATION-GATE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
