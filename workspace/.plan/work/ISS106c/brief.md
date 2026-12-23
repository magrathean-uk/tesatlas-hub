# Brief ISS106c - swap to the fresh base and recover end to end

<task>
New hub worktree from task/ISS106b-b (60bdb535: integ/20261121d plus ISS106a, which keeps the collector up and records a rebase request, and ISS106b, which builds a verified fresh base from the fold of the served lineage; notes /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md and /Users/owner/dev/source/teslatlas-service/.plan/work/ISS106b/notes.md). Last of three serial tasks for issue #106 (design /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISS106/design.md: "Decisions", "Mechanism", "Crash table" and the ISS106c entry). One outcome: the issue's proof passes: fill, refuse, restart, rebase, and the reclaimed mutation publishes once as delta 1 on the new base.
</task>

<scope>
Files: `src/storage/db/v2_lineage_rebase.rs`, `src/storage/db/import_finalization/lineage_retirement.rs`, `src/runtime/operator/authority.rs`, their tests. ISS106b's notes say the swap must reserve the sequence number and add the import hold-off. Another writer (M03-T27d) is changing `import_finalization/base_publication.rs` and `import_publication.rs`; stay out of those. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106c-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `design_later_106_c_` (more than zero tests): the issue's scenario end to end; the old lineage retained as a checkpoint until expiry; coverage, seam links, materialised rows and other mutations unchanged; a crash at each crash-table row reopens to a complete old or new lineage and one publication; a head moved between prepare and swap refuses and retries; a pre-takeover import succeeds on the new base and an unchanged import answers unchanged; a pending #60 intent withholds; an import base replacement on this vehicle is still refused by the unplanned-seam guard; an oversized refusal is not retried after restart. Still passing: `compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit`, `live_delta_`, `retired_lineage`, `seam_physical_route_`, `handback`, `design_later_60_`, `import_state_compaction_`, `design_later_106_a_`, `design_later_106_b_`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/ISS106c/notes.md: the swap transaction, the crash points, what the review should check. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ISS106c

## RESULT ISS106c
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106c/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106c/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label ISS106c -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ISS106c/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
