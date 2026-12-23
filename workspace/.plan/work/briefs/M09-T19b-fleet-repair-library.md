# Brief M09-T19b - the Fleet repair, library part (partner registration and key storage)

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Make your own worktree and branch and work only there: `git -C /Users/owner/dev/source/teslatlas-service/hub worktree add -b task/M09-T19b-fleet-repair-library /Volumes/4TB/dev/worktrees/hub/M09-T19b int/M09`. `int/M09` holds the take-over line, the Mac app screens, the docs, Fleet admission, your partner library (M09-T10), the Fleet sign-in route, the partner verbs (M09-T18) and main, merged cleanly as text.
- You wrote this library; an independent Claude reviewer judged it: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M09-T10/findings.md` (changes required: B1, B2, S1 to S8). This is the one repair; that reviewer gives one yes or no afterwards. Close every item or say exactly why not.
- The lead's rulings for the whole Fleet repair are in `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T19-fleet-repair.md`. Yours is ruling 9 there, and the library's share of ruling 8 (wiping of what the library holds: the form, the request body, the header, the key's DER).
- Another writer (Claude) repairs the rest of the Fleet service at the same time on another branch cut from the same commit: admission, the sign-in route, the verbs, the collector and the configuration. The boundary: yours are `src/api/fleet_api/partner.rs` and `src/auth/fleet_keys.rs` with their tests, and in `src/application/main/dispatch.rs` only the lines of the register verb that call the library's registration and key read-back. Touch nothing else. Keep the library's public signatures unless ruling 9 needs a change; write every signature you add or change, with the refusal codes, into `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19b/interface.md` so the other writer and the lead can merge.

## Task
1. B1: the secrets folder is excluded from Time Machine by the same barrier the credential vault uses (see the review's references) before the private key is written, also on a fresh data directory where the vault has never been opened for writing.
2. B2, S1, S3: a registration counts as done only when the key Tesla holds for the domain has been read back and equals the Hub's. Put that confirmation in the library (the register verb added by M09-T18 does a read-back of its own in `dispatch.rs`: move it, and leave the verb calling the one confirmed function). An answer whose shape you do not know is a plain failure that names the status class; it is never a guessed success and never a guessed cause.
3. S2: the key file is written safely against a crash: never a torn or empty file under its final name; a torn or empty file from an earlier build is recognised and either recovered or refused with a clear, fixed code. The reuse path has the same barrier as the create path.
4. S4: a server error or a timeout at the token endpoint is reported as that, not as wrong credentials.
5. S5: the partner token is asked with the ordinary request permit, with no grace past the window.
6. S7: the copies of the secret, the token and the key that the review lists are wiped, on success and on every failure; buffers that will hold a secret are allocated at their full bounded size first.
7. S8: two first-time callers get "busy", not a storage error.
8. S6: the tests the reviewer lists: the barrier order, the per-region endpoints without overwriting the addresses, redaction asserts that can fail, torn keys, a window cut between two sends, a refusing exclusion, a key mismatch.

## Verify
- Build and test in a heavy slot, with the command in this shape: `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M09-T19b -- /bin/bash -c 'export RUSTUP_TOOLCHAIN=1.98.1; cd /Volumes/4TB/dev/worktrees/hub/M09-T19b && /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh "$PWD" cargo test --locked --lib fleet_partner 2>&1 | grep -E "^test result|FAILED|panicked|^error" | head -40'`. Let it block until it has its slot: a busy slot is normal and a wait shorter than 14400 is not acceptable. If your runner cannot block that long, start it under `run-job <folder> -- ...` and wait with `~/.agents/skills/plan/scripts/wait.sh --timeout 14400 <folder>`.
- `cargo check --locked --all-targets`; `cargo test --locked --lib` filtered to fleet_partner and fleet_keys; `cargo test --locked --test cli_admission`; Clippy with `-D warnings`; `python3 scripts/verify-repository-layout.py`; `python3 scripts/verify-name-policy.py --strict`.

## Constraints
- No Keychain call of any kind on this Mac (never run `security`). No Tesla traffic and no request to any real domain: tests use the stub. No `tmutil` call against real folders outside a test's own temporary directory.
- Commit after every step that compiles, with conventional messages and pathspecs. Never push, merge, rebase or squash; never switch another worktree's branch.
- UK English, no em dashes, no time estimates. Do not open TeslaMate's source code.

## Done when
- Every item is closed with path:line, `interface.md` is written, the verify list passes at your final commit, and the RESULT names that commit.
