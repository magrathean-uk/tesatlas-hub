# Brief M03-T27c round 3 - apply and undo a repair batch end to end

<task>
New hub worktree from task/M03-T27b-t27b (ed589f64: integ/20261121d plus M03-T27a's layer and M03-T27b's head binding on the raw stage). Third of the serial repair tasks (split: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T27-SPLIT/design.md, section "M03-T27c", with "Composition with the takeover lane and #60"; T27b's hand-off: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T27b/notes.md, sections "What T27c calls" and "Risk for T27c"). One outcome: `apply_drive_repairs(gate, vehicle, now)` revalidates the planned components and commits activation (component state, the materialised after-image, one `sync_mutations` row per changed row as `geofence_relabel.rs:188-271` does, and `L`) in one transaction, then publishes once through `publish_physical_after_handback`; undo of a component or a batch, and supersession of an active component, compensate the same way; Hub reads and fresh and incremental 1.4 clients agree after each.
</task>

<scope>
Round 3, same worktree and branch. Rounds 1 and 2 stopped on file scope one file at a time (notes: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T27c/notes.md). The lead changes the fence: you may change any file under `src/storage/db/` and `src/import/` that the outcome needs, except `physical_takeover.rs`, and you list each file and why in your notes. That covers the kept-copy pre-rows helper in `physical_kept.rs` with a non-committing seam dry run, the seam comparison in `import_seam_ahead.rs` (about lines 782-808: an active repair's destination whose source copy equals its recorded pre-repair row is not a restatement), and the test include in `physical_route.rs`. With an empty repair ledger, the seam comparison, the window rebind (`window_rebind.rs:325`) and the import dry run must behave byte for byte as today; write down in the notes what this change means for T27d (imports versus active repairs). Stop only for a file outside those two directories.
The original list, for orientation: `src/storage/db/drive_repair.rs`, `src/storage/db/drive_repair/apply.rs` (new), `src/import/broken_drive_repair.rs`, `src/import/source_db/importer/broken_drive_repair_apply_tests.rs` (new), `src/storage/db/tests/drive_repair.rs`, `provenance-manifest.json` if the existing globs do not cover the new files. Keep the planned destination pure, as T27b's notes require, so a later application does not refuse by digest. No scheduler or operator caller (T28a). If the outcome needs another file (for example passing `L` through `physical_kept.rs` for the early answer), stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17: make a /private/tmp TMPDIR with `chgrp staff`). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/M03-T27c-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches. M03-T27a and T27b are not yet reviewed (one Codex review covers a, b and c); keep your change additive so review repairs to b stay easy to take.
</instructions>

<acceptance>
New filter `broken_drive_repair_apply_` (more than zero tests): totals constant and samples joined; one head per batch, bounded by the changed-set limit (the rest waits); undo restores the fragments and keeps newer protection; Withheld or stale pre-rows compensate and the old head is served again; a protection during planning refuses; a crash after the activation commit and after publication converges on restart; replay never attaches twice; a pending import intent refuses. Still passing: `broken_drive_repair_publish_`, `broken_drive_repair_layer_`, `broken_drive_repair_plan`, `handback`, `seam_physical_route_`, `design_later_60_`, `kept_archive`, `frozen_base_`, `design_later_98_`, `design_later_109_`, `geofence_relabel`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T27c/notes.md: the transaction boundaries, the compensation paths, what T27d must call. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T27c

## RESULT M03-T27c
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27c/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27c/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label M03-T27c -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27c/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
