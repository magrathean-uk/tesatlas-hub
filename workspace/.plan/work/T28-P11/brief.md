# Brief T28-P11 - real-binary repair and undo journey (REV-CX-T28 finding 11)

<task>
New hub worktree from task/T27-R2-t27r2 (the T27 second repair round, on top of the T28 round). Close REV-CX-T28 finding 11 (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-T28/findings.md, last P2): tests/broken_drive_repair_journey.rs must prove, through the real binary, a successful Check now that repairs a served 1.4 head and a successful Undo that restores it, and must fail if either is deferred or refused. Background and the blocker: /Users/owner/dev/source/teslatlas-service/.plan/work/T28-FIX/notes.md item 11.
Lead ruling: you may add a seeding hook to src/application/main/journey_doubles.rs and its call site (dispatch.rs near line 2094), and a fixture builder in the library, on one condition: all of it compiles only with the test-only `journey-doubles` feature (cfg-gated), so the production binary and library are unchanged. Reuse the existing test builders (seed_roots, SourceDbStage, publish_physical_route) by moving or re-exporting them under that feature, not by copying.
</task>

<scope>
Files: src/application/main/journey_doubles.rs, src/application/main/dispatch.rs (the call site only), the module that holds the moved builders and its `mod` line, tests/broken_drive_repair_journey.rs. Anything else: stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR, rules 19 to 22). No subagents, lean reads. Build and test only in the lane shape of rule 2 with /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Each lane check as `run-job --timeout 3600 /Volumes/4TB/dev/work/jobs/tesatlas/T28-P11-check-N -- <lane command>` with an `expect` file, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 3700 <folder>`; after one timeout commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
`--test broken_drive_repair_journey` passes and fails when the Check now outcome is forced to deferred (show that once, then revert). Still passing: broken_drive_repair_, t28_fix, t27_r2_, runtime::operator and the bin test service_cli. `cargo check --locked --all-targets` with and without the `journey-doubles` feature, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/T28-P11/notes.md. End with the RESULT block, at most 8 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT T28-P11

## RESULT T28-P11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T28-P11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T28-P11/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label T28-P11 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/T28-P11/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
