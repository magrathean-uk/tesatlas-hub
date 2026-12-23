# Brief ISS106a round 4 - at the trigger the delta still publishes

<task>
Same worktree and branch (task/ISS106a-a, head 784129f2; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md). Round 3's test fix works: the helper now queues a real change. The lead's lane at 784129f2: check and clippy pass; `design_later_106_a_` 4 pass, 1 fails, now on the behaviour itself: `design_later_106_a_the_slots_before_full_request_at_the_trigger_and_still_publish` panics at `src/storage/db/tests/lineage_rebase.rs:344`, "the delta published", left 505 right 506: at the trigger the replay records the rebase request but the pack count does not grow. The design (/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISS106/design.md, Mechanism 1) and the lead's ruling (DECISIONS 21 Nov: request at the trigger) say each replay from the trigger on asks for a rebase and still publishes into the slots left, until the lineage is full. One outcome: from 504 to 511 packs a replay with a queued change records or keeps the request and publishes its delta (pack count plus one); at 512 it refuses with `lineage_capacity_exhausted` and the old head serves. Find why the delta is not published (for example the request path returning before publication, or a compaction attempt using the slot) and fix the production code; the test stays as the design states it.
</task>

<scope>
Files as round 1: `src/collection/collector/owner_supervision.rs`, `src/storage/db/v2_lineage_rebase.rs`, `src/storage/db.rs`, `src/runtime/operator/authority.rs`, `src/collection/window/controller.rs`, `src/storage/db/tests/lineage_rebase.rs`, plus the publication function the replay calls if the cause is there (name it in your notes). If the fix needs a file outside those, stop and report `status: blocked` with file, line and evidence.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106a-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
`design_later_106_a_` 5 of 5; `live_delta_`, `compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit` and `handback` pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md: the cause and the fix. End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ISS106a

## RESULT ISS106a
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106a/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106a/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label ISS106a -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106a/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
