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
