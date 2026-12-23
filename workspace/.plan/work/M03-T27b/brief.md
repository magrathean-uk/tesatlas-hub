# Brief M03-T27b - bind raw-stage heads to the repair layer and apply it

<task>
Hub worktree from integ/20261121d (a57b78d5: main 6e81ab76 plus STREAM-PACE, WINDOW-DRIVE-GRACE and M03-T27a; it lands on main after tonight's suite); it holds M03-T27a's `layer_component`/`unlayer_component`. Second of the serial repair tasks (split: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T27-SPLIT/design.md, sections "Composition with the takeover lane and #60" and "M03-T27b"; T27a's interface: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T27a/notes.md). The takeover lane (STORAGE-T3b) is on hold (DEC-254) and is not on main, so this task covers the raw-stage producer only; the lane's half moves to the task that lands with T3b. One outcome: with a component set active (test helper), the raw-stage head carries the repair and is bound to the layer digest it was planned with; a ledger change refuses the old head until a new one is planned.
</task>

<scope>
Files: `src/import/source_db/importer/physical_route.rs`, `src/storage/db/physical_v3_admission.rs`, `src/storage/db/drive_repair.rs`, `src/storage/db/drive_repair/head_layer.rs` (new), `src/import/source_db/importer/broken_drive_repair_publish_tests.rs` (new), `provenance-manifest.json`. Not `physical_takeover.rs`. Mechanism as the Composition section states for the raw path: the layer digest `L` in hub_metadata `drive_repair_layer:<vehicle>`; the head record `physical_v3_repair_layer:<vehicle>` written by the raw record step and pruned like the planned list but never dropping the frozen snapshot's entry; the served check after the #60 revision check and before the seam-present early return; the layer applied in `publish_planned_physical_route_at_revision` after the seam block and before the record step; pre-rows written into `drive_repair_changes.before_json` at the first application and compared by digest later; `handback_plan_inputs` hashes `L` only when non-empty. Nothing sets `active` in production; an empty ledger leaves heads and inputs digests byte-identical to today. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/M03-T27b-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `broken_drive_repair_publish_` (more than zero tests): one active component publishes a raw-stage head with the layered rows and its pre-rows recorded; the served check refuses a head whose recorded `L` differs from the vehicle's and serves a head without a record on an empty ledger; after a ledger change the hand-back's early answer replans instead of answering with the old head; a second application with changed pre-rows is refused by digest; the frozen snapshot's entry survives pruning of expired heads; an empty ledger gives byte-identical heads and inputs digests. Still passing: `broken_drive_repair_plan`, `broken_drive_repair_layer_`, `handback`, `seam_physical_route_`, `design_later_60_`, `kept_archive`, `frozen_base_`, `design_later_98_`, `design_later_109_`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T27b/notes.md: the record shapes, the served-check position, what T27c must call to activate and undo, and what the lane task must add later. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T27b

## RESULT M03-T27b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label M03-T27b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27b/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
