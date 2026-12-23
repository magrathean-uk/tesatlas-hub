# Brief BATCH-A1 round 2 - repair issue #60 after its review

<task>
Same worktree and branch (task/BATCH-A1-a1 at 4c6c8754). Outcome: every finding in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ISS60/findings.md (two P1, four P2, one P3) is closed with a regression test that fails before the fix. Issue #106 stays out of scope. Opus because the faults are crash and recovery orderings across durable boundaries.
</task>

<context>
Author notes for the code under repair: /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md ("#60 - what was built"). Finding 2 is about the reclaim that lands just before this work, so first run `git merge task/STORAGE-T2-st2` (5c30476e; it merges cleanly; a merge commit, never a rebase).
</context>

<instructions>
Lead rulings, so you do not have to choose:
1. Finding 1: take the reviewer's smallest fix. Both backup formats refuse under the shared gate at `begin_backup_snapshot` while a committed or unreadable import-publication intent exists, before any kept conversion, with a clear operator line (finish publication locally, then retry). Do not carry intent members through backup and restore.
2. Findings 2, 5, 6 and the P3: one rule. Files named by a pending intent (capture, adopted generation, source sessions, schema-2.2 facts, the capture `.staging` candidate of a live run) are protected in every sweep: `storage-census --reclaim`, the legacy conversion sweep, kept-base pruning in hand-back (`forget_physical_kept`) and the staging sweep. An abandoned capture candidate with no intent is swept. A failed adoption never discards the capture and never reports publication success.
3. Finding 4: a committed intent stays live until its publication finishes or a successor import commits. A new run does not overwrite it with a staging intent; refuse the new run clearly, or keep both, whichever is the smaller change.
4. Finding 3: every history-changing import commit path records the stale revision in its transaction, compatibility-only paths included; with no recovery capture the physical head is refused until the next full import.
Stores with no revision recorded keep today's behaviour. No schema rung unless a finding cannot be closed without one. No protocol or App change.

Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2, with the runner at its absolute path /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Rules 13 and 14 apply: one lane entry per verification, started as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/ISS60-r2-check-N -- <lane command>` and awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; never wait for a slot in your session.
</instructions>

<acceptance>
In one lane entry: `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked --lib` with the filters design_later_60_, kept_archive, handback, catalogue_maintenance, storage_reclaim, seam_physical_route_ and the backup tests you touched (each filter runs more than zero tests; design_later_60_ gains at least one test per finding). The four repository gates of rule 11 pass. One commit per finding or per rule above, with pathspecs. If the lane gave no slot, commit and report `status: done-unverified` with the commands not run.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/BATCH-A1/notes.md a table: finding, fix (file and function), test name. End with the RESULT block, at most 10 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT BATCH-A1

## RESULT BATCH-A1
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/BATCH-A1/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/BATCH-A1/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label BATCH-A1 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/BATCH-A1/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
