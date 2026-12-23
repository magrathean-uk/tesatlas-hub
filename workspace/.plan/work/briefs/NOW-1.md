# Brief NOW-1 - an unreadable catalogue beside a keyring refuses the start

<task>
Hub worktree from the base the dispatch names. Defect (BACKLOG "Now", from REV5-CX-M02-T21): in `src/storage/setup_marker.rs` (about line 192, `Err(_) => Ok(())`), a catalogue that SQLite cannot open or query read-only, for example one with a hot rollback journal, counts as "no set-up evidence", so beside a surviving keyring the start may recover and initialise it. One outcome: a catalogue in an unresolved state beside a keyring refuses the start with its own error that says what was found and what the owner can do; with no keyring the behaviour is unchanged.
</task>

<scope>
Files: `src/storage/setup_marker.rs` and its tests. If the outcome needs another file, stop and report `status: blocked` with file and line. The orphan-keyring recovery (BACKLOG "Now", the M02-T21 limit) is the next task, not this one.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/NOW-1-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches. No Keychain call of any kind.
</instructions>

<acceptance>
Tests in the `setup_marker` filter: beside a keyring, a catalogue with a hot rollback journal, an unreadable catalogue and a catalogue with a damaged header each refuse with the new error; the same three without a keyring behave as before; a readable set-up catalogue and a fresh install pass as before. Still passing: `setup_marker`, `fresh_install_journey`, `upgrade_start_checks`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/NOW-1/notes.md: the new error, where it is raised, the tests. End with the RESULT block, at most 6 lines.
</output>
