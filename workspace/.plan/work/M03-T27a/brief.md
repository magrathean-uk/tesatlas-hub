# Brief M03-T27a - pure repair layer over one component

<task>
Hub worktree from main 4173bbbd. First of five serial tasks that publish repairs of imported broken drives (split: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T27-SPLIT/design.md, section "M03-T27a"; read also its "Composition" section so the functions fit their later callers). One outcome: two pure functions, `layer_component` and `unlayer_component`, that turn one repair component's pre-rows into the effective physical rows and the materialised after-image, and back.
</task>

<context>
What a component is and which rows are eligible: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T26/design.md (sections "Eligible rows and ownership" and "One repair: one maximal run and one completed destination") and the landed planner, /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T26/notes.md with the code under `src/import/broken_drive_repair/` and `src/storage/db/drive_repair.rs`. Reuse the planner's types for a component and its members; do not redefine them.
</context>

<scope>
Files: `src/import/broken_drive_repair.rs` (the module line only), `src/import/broken_drive_repair/layer.rs` (new), `src/import/broken_drive_repair/layer_tests.rs` (new), `provenance-manifest.json` (entries for the new files). No caller, no store write, no publication: the functions are unreachable in production until the next task. Nothing outside these files.
Behaviour (from the split): the destination drive keeps its id and end and takes the first fragment's start fields, with duration, distance and summaries recomputed; the fragment drives are removed; every fragment sample is reparented to the destination; journey and sample totals stay constant; ids are unchanged. `unlayer_component(layer_component(x)) == x`. A pre-row digest mismatch, a fragment that is not closed and a total that cannot be represented are refusals with their own error variants, never a guess.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/M03-T27a-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `broken_drive_repair_layer_` (more than zero tests): three fragments plus a destination (counts, start fields, reparenting, rounding); the round trip; each refusal; ids unchanged. `broken_drive_repair_plan` still passes. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T27a/notes.md: the two signatures, the error variants and what the next task (T27b) must pass in. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T27a

## RESULT M03-T27a
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27a/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27a/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label M03-T27a -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27a/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
