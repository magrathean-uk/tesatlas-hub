# Brief NOW-2 - a fresh Hub recovers from an orphan keyring by itself

<task>
New hub worktree from task/NOW-1-n1 (0577f8ef: integ/20261121d plus NOW-1, which refuses an unresolved catalogue beside a keyring; notes /Users/owner/dev/source/teslatlas-service/.plan/work/NOW-1/notes.md). Recorded limit of M02-T21 (DEC-121; BACKLOG "Now"): a sign-in that crashes after the credential key is written but before the pair is stored leaves a fresh Hub refusing to start, because the keyring counts as evidence of an earlier set-up. Today's hand recovery: stop the service, keep every file, confirm the catalogue was never configured and holds no credential pair, move `secrets/credential-keys` aside, sign in again. One outcome: the start does that itself, safely: when there is no set-up marker, the catalogue is readable and never configured (no credential pair, no configured vehicle), and a keyring is present that no stored pair uses, the start moves the keyring into a dated quarantine folder beside it (never deletes it), writes one log line saying so, and continues as a fresh Hub. In every other combination the behaviour is as today (NOW-1's refusal included).
</task>

<scope>
Files: `src/storage/setup_marker.rs`, the credential keyring's own module for a quarantine helper if one is needed, and their tests. If the start path needs a change outside these, stop and report `status: blocked` with file and line. No Keychain call of any kind.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/NOW-2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Tests in the `setup_marker` filter: the orphan case quarantines the keyring (its bytes kept, folder owner-only) and the start proceeds as fresh; a keyring with a stored pair, a configured catalogue, a present marker and an unresolved catalogue each keep today's behaviour; a crash between the move and the log line leaves a state the next start handles. Still passing: `setup_marker`, `fresh_install_journey`, `upgrade_start_checks`, `credential_vault`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/NOW-2/notes.md: the conditions checked, the quarantine path, the tests. End with the RESULT block, at most 6 lines.
</output>
