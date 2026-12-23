# Brief ISS106b round 2 - clippy clean and the two failing fold tests

<task>
Same worktree and branch (task/ISS106b-b, head ca93afeb; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106b/notes.md). The lead's lane compiled it: check passes; `live_delta_` 5, `kept_archive` 23, `design_later_60_` 12 and `every_reachable_error_display` 27 pass; `design_later_106_b_` 5 pass and 2 fail; clippy `-D warnings` fails twice. One outcome: clippy is clean and all seven `design_later_106_b_` tests pass, each failure fixed where it is wrong (code or test), with the reason in your notes:
1. clippy: fields `vehicle_id` and `binding` are never read (`src/storage/db/v2_lineage_rebase.rs:269`); useless conversion to the same type (`src/storage/db/tests/lineage_rebase_fold.rs:633`).
2. `design_later_106_b_a_schema_2_0_base_folds_with_source_defaults` panics at lineage_rebase_fold.rs:358, "fixture base catalogue: LineageCatalogConflict" (your round-1 risk: the store may not accept a multi-pack 2.0 base as the fixture builds it).
3. `design_later_106_b_upserts_and_tombstones_across_import_and_collector_deltas` panics at lineage_rebase_fold.rs:890, left Number(33) right 44: decide whether the fold or the expectation is wrong from the design's fold rule (base packs then deltas, last mention wins, tombstones remove) and fix that one.
ISS106a's early-request test fix (784129f2 on task/ISS106a-a) is not in your base; `design_later_106_a_` may still show its known failure here; ignore it.
</task>

<scope>
Files as round 1: `src/storage/db/v2_lineage_rebase.rs`, `src/sync/hub_pack/lineage_fold.rs`, `src/sync/hub_pack/validation_helpers.rs`, `src/storage/db/errors.rs`, `src/storage/db/tests/lineage_rebase_fold.rs`. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106b-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`design_later_106_b_` 7 of 7; `live_delta_`, `kept_archive`, `design_later_60_`, `every_reachable_error_display` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106b/notes.md. End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ISS106b

## RESULT ISS106b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label ISS106b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106b/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
