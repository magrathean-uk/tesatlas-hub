# Brief STORAGE-T3b round 2 - bring the takeover lane onto the repaired frozen base

<task>
Same worktree and branch (task/STORAGE-T3b-t3b at 6d4cef5d). The branch was built on the first version of STORAGE-T3a; T3a has since been repaired after review (per-table row ownership, rule `hub-id-range/v2`, an integrity value on the record, raw-bytes value read). Outcome: this branch contains the repaired T3a and uses its one ownership function, and its own tests still pass.
</task>

<instructions>
1. `git merge task/STORAGE-T3a-t3a` (a merge commit; never rebase). Resolve conflicts keeping both sides' intent; T3a's side wins inside `src/storage/db/frozen_physical_base.rs` and `src/storage/db/catalogue_maintenance.rs`.
2. In `src/import/source_db/importer/physical_takeover.rs` delete the local `takeover_row_is_hub_owned` and call `crate::db::frozen_row_is_hub_owned` instead (signature in /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md, the appended round 2 table). Keep the per-table count check. If a test fixture built a frozen record by hand, give it the new integrity value through T3a's constructor rather than hand-writing JSON.
3. Nothing else changes: no new behaviour, no edits to T3a's files beyond the merge.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3b-r2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; no slot: commit and report `status: done-unverified` with the commands not run. Never push, merge into main or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings`, `cargo test --locked --lib` with the filters takeover_lane_, frozen_base_, handback, seam_physical_route_, design_later_60_, kept_archive (each more than zero tests). The four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append two lines to /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3b/notes.md (what changed). End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT STORAGE-T3b

## RESULT STORAGE-T3b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STORAGE-T3b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STORAGE-T3b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label STORAGE-T3b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STORAGE-T3b/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
