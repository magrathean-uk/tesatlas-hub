# Brief FOLLOWUPS-F1 - two small Hub follow-ups

<task>
Hub worktree /Volumes/4TB/dev/worktrees/hub/FOLLOWUPS-F1 on branch task/FOLLOWUPS-F1 from main 4173bbbd. Two outcomes, one commit each:
1. Compaction wording. After the v81 cut-over (`src/storage/db/migrations.rs`, the import state compaction around line 480-520 and the resumable rebuild it belongs to), a refusal that happens once the cut-over has committed still says "nothing was changed", which is untrue then. Make each refusal say what is true at that point (before the cut-over: nothing was changed; after it: the cut-over is kept and the step resumes at the next start, or whatever the code actually does; read it, do not guess). Update the tests that assert the text (`src/storage/db/tests/database_and_migrations.rs` near line 1413).
2. Serving wait. The Mac app waits 45 s for the service to confirm it is serving (`macos/TesatlasHubApp/TesatlasHubApp/HubController.swift`, `servingCheckArguments`, default `waitSeconds: 45`, used at about line 4465). A schema upgrade at the first start after an install can take longer: the 20 Nov install needed 105 s. Make the wait after a start long enough for a measured upgrade (use 300 s) while keeping the short 5 s probe at about line 5007 unchanged, and make sure the app shows that it is still starting rather than a failure while it waits. Update or add the AppKit test for the argument list.
</task>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 6 for AppKit tests, rule 12: no window on the large monitor, no focus taken). No subagents. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/FOLLOWUPS-F1-check-N -- <lane command>` awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; if no slot, commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
`cargo check --locked --all-targets`, clippy `-D warnings`, `cargo test --locked --lib database_and_migrations` pass; the AppKit class you touched passes through `scripts/test-macos-appkit-focused.sh`; the four repository gates pass.
</acceptance>

<output>
Finish with this block and nothing after it:
## RESULT FOLLOWUPS-F1
status: done | done-unverified | partial | blocked
summary: at most 4 lines
changes: files
verification: commands with pass or fail
