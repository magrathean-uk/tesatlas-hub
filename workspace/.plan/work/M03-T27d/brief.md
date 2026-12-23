# Brief M03-T27d - keep or supersede active repairs at every import commit

<task>
New hub worktree from task/M03-T27c-t27c (5053bbe5: M03-T27a layer, T27b head binding and T27c apply and undo; the lead's lane passed check, clippy and broken_drive_repair_ 37, handback 58, seam_physical_route_ 16, import_seam 141 and the rest). Fourth of the serial repair tasks (split: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-M03-T27-SPLIT/design.md, section "M03-T27d"; T27c's hand-off: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T27c/notes.md, sections "Transaction boundaries, compensation paths, T27d calls" and "What this means for T27d"). One outcome: an unchanged re-import keeps every repair in Hub reads and publishes no new head beyond what it would anyway; a source-closed or deleted member supersedes its component inside the same commit transaction (T27c's `compensate_drive_repairs_in`).
</task>

<scope>
Files: `src/storage/db/import_finalization/base_publication.rs`, `src/storage/db/import_publication.rs`, `src/import/source_db/importer.rs` (pass the run's candidate capture into the commit), `src/storage/db/drive_repair.rs`, `src/storage/db/drive_repair/apply.rs` if the compensation call needs it, `src/import/source_db/importer/broken_drive_repair_import_tests.rs` (new). If the outcome needs another file, stop and report `status: blocked` with file and line. M03-T27a to c are not yet reviewed (one Codex review covers a to d); keep your change additive.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/M03-T27d-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `broken_drive_repair_import_` (more than zero tests): unchanged direct and staged re-imports keep the repair with the same `L` and no extra head; a closed fragment and a deleted destination supersede and compensate in the commit transaction; a #60 crash between commit and publication resumes to the head with the surviving layer; source digests are unaffected by apply and undo. Still passing: `broken_drive_repair_`, `publication_tests`, `import_seam`, `handback`, `seam_physical_route_`, `design_later_60_`, `kept_archive`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/M03-T27d/notes.md: the commit paths covered and what T27e needs. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M03-T27d

## RESULT M03-T27d
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27d/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27d/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label M03-T27d -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M03-T27d/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
