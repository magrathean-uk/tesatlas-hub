# Brief FIX-UPGRADE-RO - an updated Hub starts on the previous schema

<task>
New branch task/FIX-UPGRADE-RO-ro from hub main fca169df. Real defect on G's Hub: its catalogue is at schema 82; the build at 4173bbbd (head 83, same on main) refused to start with "this Hub was set up before (hub-setup.json), but its catalogue hub.sqlite is empty or unreadable", every 30 s, before the migrations phase. Cause: `setup_marker::check_catalogue` (src/storage/setup_marker.rs:141) opens the catalogue with `HubStore::open_read_only`, whose admitted versions (src/storage/db/store_opening.rs:597-603) are 83, 78, 79 and 80 only; 82 gives `UnsupportedSchema(82)`, mapped to `CatalogueUnreadable`. Any update across a rung from a store outside that set fails the same way. Outcome: a set-up Hub at any supported older schema passes the start-up checks and migrates to the head.
</task>

<instructions>
1. The checks that run before migrations on the start path (`check_catalogue`, `check_unmarked_catalogue`, and any other read-only open between the lifetime lock and the migrations phase) open the catalogue in the migration-candidate mode (`preflight_standalone_schema_read_only` semantics: any version from MIN_STORE_VERSION to SCHEMA_VERSION, still refusing a wrong application id, a newer schema and an unreadable file). They read only the installation id. Keep the explicit set of the other read-only routes as it is.
2. Tests: (a) for every version from MIN_STORE_VERSION to SCHEMA_VERSION - 1 that the existing migration fixtures can build, a catalogue with a matching setup marker passes `check_catalogue`, and the real start path (or the narrowest function that runs the setup check then the migrations) brings it to the head with its installation id unchanged; at least 82 and 81 must be covered, and the 82 case must fail on fca169df; (b) a wrong installation id, an empty file, a newer schema and a missing catalogue still refuse with their existing errors.
3. If the fix needs anything beyond the setup-marker module, the store-opening module and their tests, stop and report `status: blocked` with file and line.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, with a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/ur$$; mkdir -p "$TMPDIR"`). Lane entries as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/FIX-UPGRADE-RO-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters setup_marker, fresh_install_journey, store_opening and migration (each more than zero tests, all pass). Four repository gates pass. Commits with a pathspec; one line in /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-UPGRADE-RO/notes.md naming the new tests.
</acceptance>

<output>
End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT FIX-UPGRADE-RO

## RESULT FIX-UPGRADE-RO
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label FIX-UPGRADE-RO -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/FIX-UPGRADE-RO/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
