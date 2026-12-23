# Brief M09-T19b - second run: finish the library repair (answer to your question, and the commit hook)

## Context
- Your first run wrote the repair and its tests in `/Volumes/4TB/dev/worktrees/hub/M09-T19b` (branch `task/M09-T19b-fleet-repair-library`) and stopped on a boundary question. Nothing is committed: your changes to `src/api/fleet_api/partner.rs` and `src/auth/fleet_keys.rs` are staged in that worktree. Continue there. The first brief still holds: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T19b-fleet-repair-library.md`. Your notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19b/interface.md`, `notes.md`, `evidence.md`, `progress.md`.

## The lead's answers
1. Yes. In `src/auth/fleet_credentials.rs` you may change exactly two kinds of line: the arms of the exhaustive matches that map your new refusal variants (`FleetKeyError::BackupExclusion`, `PartnerError::Response1xx` to `Response5xx`) to their fixed codes and messages, and the assertions in `fleet_partner_service_tests` that still expect the guessed "already registered" success and the provider-text causes your repair removes. Nothing else in that file: another writer is repairing the rest of it on a sibling branch, and the two branches are merged afterwards, so keep your edits there as few and as local as you can and list each one with its line in the RESULT.
2. The lead tried to save your work as a commit and the repository's commit hook refused it: the secrets scan flags `src/auth/fleet_keys.rs` near line 251, rule `private-key`, because the code that builds the PEM text has the begin and end markers of a private key close together. There is no key in the source; it is the scanner's pattern. Do not add an ignore entry and do not bypass the hook. Write the two markers so the pattern no longer matches (for example as constants assembled from parts, defined apart from each other), keep the bytes written to disk exactly the same, and pin those bytes in a test. Check with `gitleaks git --pre-commit --staged --redact --no-banner` before each commit.

## Task
- Make the tree compile, commit, then run the whole verify list of the first brief and repair what fails, committing after every state that builds.
- The heavy command, in this shape: `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M09-T19b -- /bin/bash -c 'export RUSTUP_TOOLCHAIN=1.98.1; cd /Volumes/4TB/dev/worktrees/hub/M09-T19b && /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh "$PWD" cargo check --locked --all-targets 2>&1 | grep -E "^(error|warning: unused)" -A6 | head -60'`, and the same shape for the tests and Clippy. Let it block until it has its slot: a busy slot is normal. If your runner cannot block that long, use `run-job <folder> -- ...` and `~/.agents/skills/plan/scripts/wait.sh --timeout 14400 <folder>`.

## Constraints
- As in the first brief, with answer 1 as the only widening. No Keychain call on this Mac; no Tesla traffic; no request to a real domain; no `tmutil` against real folders outside a test's own temporary directory. Never push, merge, rebase or squash.

## Done when
- Every item of the review is closed with path:line, the verify list passes at your final commit, `interface.md` matches the code, and the RESULT names that commit and lists your lines in `fleet_credentials.rs`.
