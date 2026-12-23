# Brief HUB-PRIORITY - collection and the listener run at normal priority; the heavy hand-back stays in the background

<task>
Hub worktree from main (836529ed). Diagnosis: /Users/owner/dev/source/teslatlas-service/.plan/work/LISTENER-WEDGE/diagnosis.md (read "Verdict", "Recurrence" and "Smallest fix"). On G's Mac the Hub's LaunchAgent sets `ProcessType = Background` (`macos/TesatlasHubApp/TesatlasHubApp/HubLaunchAgent.swift:69`, `DevelopmentHubRuntime.swift:1110`), so every thread runs at priority 4 on efficiency cores; under heavy load its listener stopped answering, intake fell 5 to 13 s behind, and hand-back publications took 32 to 52 minutes. That setting was chosen so the Hub's publication bursts would not slow G's foreground work (DEC-227). Lead ruling: keep that intent per thread instead of per process. Two outcomes:
1. The LaunchAgent the app writes sets `ProcessType = Standard`, and a reinstall or app start rewrites an existing plist that still says Background (as it does for other plist drift).
2. On macOS the hand-back publication thread lowers its own QoS to background (`lower_handback_thread_priority`, `src/import/source_db/importer/physical_kept.rs:855`, today Linux-only), so collection, the listener and the window supervisor keep normal priority while the heavy publication stays out of G's way.
</task>

<scope>
Files: `macos/TesatlasHubApp/TesatlasHubApp/HubLaunchAgent.swift`, `macos/TesatlasHubApp/TesatlasHubApp/DevelopmentHubRuntime.swift`, the HubLaunchAgent tests in the app's test target, `src/import/source_db/importer/physical_kept.rs` (the priority function only) and a Rust test for it. If the outcome needs another file, stop and report `status: blocked` with file and line. Never touch the Hub installed on this Mac or its LaunchAgent.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR; rules 6, 10 and 12 for the app). No subagents, lean reads. Rust: build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh. App: build the app target in the lane (xcodebuild build, no test run): <owner unavailable> and an app test host would wait for them; leave the HubLaunchAgent test run to the lead and name the class. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/HUB-PRIORITY-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Rust: a macOS test that the hand-back thread's QoS is background after the call (and Linux unchanged); `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings`, `handback` pass. App: the app target builds; the HubLaunchAgent tests are updated to expect Standard and the rewrite of a Background plist (run later by the lead). The four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/HUB-PRIORITY/notes.md: what changed, the app test class to run. End with the RESULT block, at most 6 lines.
</output>


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT HUB-PRIORITY

## RESULT HUB-PRIORITY
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HUB-PRIORITY/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HUB-PRIORITY/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --label HUB-PRIORITY -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot in time, or an unusable lock directory), report status blocked with `blocked: slot` in the summary; do not wait or retry in a loop, and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Delete any simulator, VM or container you created before you return your result. Bulky output goes under `$CLEAN_DEV_WORK/jobs`; `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/HUB-PRIORITY/` keeps text only. Build output stays out of the main checkout (/Users/owner/dev/source/teslatlas-service/hub); any project you add a build folder to (new or existing) declares it in that project's `.clean-development.json`.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
