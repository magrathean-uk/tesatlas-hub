# Brief NOW-2 round 2 - serve recovers too, and clippy is clean

<task>
Same worktree and branch as round 1 (task/NOW-2-n2, head cf81f38a; notes /Users/owner/dev/source/teslatlas-service/.plan/work/NOW-2/notes.md). The lead's lane compiled it: `setup_marker` 11, `fresh_install_journey` 6, `upgrade_start_checks` 5 and `credential_vault` 60 pass, but clippy `--all-targets -D warnings` fails on one unused import (`std::os::unix::fs::PermissionsExt` at `src/storage/setup_marker.rs:365`). Lead ruling on your question: serve moves the orphan keyring too, so a launchd start recovers without the app. Two outcomes: clippy is clean, and the serve path (src/application/main/dispatch.rs, about line 1924, where serve already holds the lifetime lock) tells the check that this process holds the lock, so it quarantines an orphan keyring exactly as preflight does.
</task>

<scope>
Files: `src/storage/setup_marker.rs`, `src/application/main/dispatch.rs` (the serve call site only) and their tests. If the outcome needs another file, stop and report `status: blocked` with file and line. No Keychain call of any kind.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/NOW-2-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
A test that the serve path (or the narrowest function it calls with the lock held) quarantines an orphan keyring and continues as a fresh Hub, and keeps today's refusal in every other combination. `setup_marker`, `fresh_install_journey`, `upgrade_start_checks`, `credential_vault` and `service_cli` (or the filter that covers serve's start checks; name it) pass; `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/NOW-2/notes.md. End with the RESULT block, at most 6 lines.
</output>
