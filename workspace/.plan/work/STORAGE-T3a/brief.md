# Brief STORAGE-T3a fix - make the repair pass clippy and one test

<task>
Same worktree and branch (task/STORAGE-T3a-t3a at 43bd04e3). The lead's verification log is /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-r2-lead/job/log.txt with details in /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-r2-lead/out/clippy.log and t-frozen_base_.log. Outcome: the six clippy errors are gone (needless borrows in src/storage/db/physical_v3_admission.rs near line 769 and the others the log lists) and the test `frozen_base_census_json_has_no_frozen_class_until_a_record_exists` passes. It fails with `reclaim: PublicationGateBusy` at src/storage/db/tests/frozen_base.rs:682: find whether the test holds the gate itself (fix the test) or the product code leaks a gate (fix the code and say so). No behaviour change beyond that.
</task>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-fix-check-N -- <lane command>` awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`. If no slot: commit and report `status: done-unverified`.
</instructions>

<acceptance>
`cargo clippy --locked --all-targets -- -D warnings` passes and `cargo test --locked --lib frozen_base_` passes with 14 or more tests. One commit with pathspecs. End with the RESULT block, at most 8 lines.
</acceptance>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT STORAGE-T3a

## RESULT STORAGE-T3a
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STORAGE-T3a/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STORAGE-T3a/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label STORAGE-T3a -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/STORAGE-T3a/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
