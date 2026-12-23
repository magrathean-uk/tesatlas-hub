# Brief T27-R2 - second repair round after REV-CX-RECHECK-T27 (lead-ruled, no further review round)

<task>
New hub worktree from task/T28-FIX-t28fix (a03cffcc). The bounded Codex re-check left items open: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-T27/findings.md (read it whole). Fix every item marked OPEN under "Original findings" and every P1 or P2 under the new-findings heading, each proved by a test that fails on a03cffcc and passes after (prefix t27_r2_ and name each after its finding), or, where you show an item is wrong, a test pinning the correct behaviour and a reasoned line in your notes. Earlier round notes: /Users/owner/dev/source/teslatlas-service/.plan/work/T27-FIX/notes.md. The base carries the T28 repair round (task/T28-FIX-t28fix) on top of the T27 round, because both touch the repair runtime; keep every t28_fix_ test passing. On the P1 (first-import history repairs): the Hub's materialised rows and the published 1.4 head must agree after activation and after undo; if one side cannot be made to follow, refuse such a repair with a recorded reason instead.
</task>

<scope>
Files: the files the findings name and their tests. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR, rules 19 to 22 for machine load and lane checks). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Each lane check as `run-job --timeout 3600 /Volumes/4TB/dev/work/jobs/tesatlas/T27-R2-check-N -- <lane command>` with an `expect` file, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 3700 <folder>`, naming only the changed tests plus the acceptance filters; after one timeout do not retry: commit and report `status: done-unverified` with the commands not run. Never push, merge or switch branches.
</instructions>

<acceptance>
The new tests pass; still passing: broken_drive_repair_, t28_fix, import_seam, handback, seam_physical_route_, design_later_60_, kept_archive, frozen_base_, catalogue_maintenance, storage_reclaim, data_recovery, runtime::operator, the journey tests/broken_drive_repair_journey.rs. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/T27-R2/notes.md: each item, its fix or reason, its test. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT T27-R2

## RESULT T27-R2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T27-R2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T27-R2/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label T27-R2 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T27-R2/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
