# Brief M08-T12 - the one repair after the part B review of the Hub rename

## Context
- Repository: the Hub. Your worktree is the working directory, on branch `task/M08-T12-hub-rename` at 208e9f0d (your own part B head). Continue on it.
- The review to address: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T12B/findings.md` (verdict changes-required: blocking B1 and B2, finding 5 still open, notes N1 to N3), with `evidence.md` beside it.
- The Keychain incident of 14 November: `/Users/owner/dev/source/teslatlas-service/.plan/work/M06-T17/incident-2026-11-14.md`. Read it before item 3.
- The worklist for item 5: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/changed-literals.tsv`, 1,247 rows, every literal whose bytes differ between 17b4e5d9 and 208e9f0d in non-test, non-doc files (columns: path, line, shape, hint, old, new). It was made by `changed-literals.py` beside it; run that again at your new head to see what is left.
- Rulings that stand (DEC-169): crypto and stored-format strings keep their bytes; the service's signing identifier keeps its value; the Hub keeps emitting the older wire names and accepts both spellings.
- The tree is the renamed one. Export RUSTUP_TOOLCHAIN=1.98.1 in every job script and print `cargo --version`. Heavy commands go through hostload with `--wait 14400`: wait for the slot, never give up on it, never build outside it. Anything long runs under run-job.

## Task
1. B1, `src/auth/credential_recovery.rs`: the export marker keeps main's exact bytes for writing and for reading, including the zero byte. It is also the authenticated data and it fixes the offsets, so nothing else about the format moves. Add a test that pins the marker's exact bytes and one that decodes an export built with those bytes.
2. B2, `HubDataRemoval.swift`: the deletion guard recognises the exact earlier export marker (the one export format that exists). Add an AppKit test: a file under a managed folder that starts with that marker is protected from Delete Hub and Data.
3. Finding 5, as ruled by the lead:
   a. Immediately before any `/usr/bin/security` child in the rename path, check in process, with interaction disabled, that the keychain the child would use is unlocked. When it is locked, or its state cannot be read, skip the step and return what the existing unavailable-anchor policy returns.
   b. A child that outlives its bound is never killed or signalled. The wait is abandoned, the child is left to end by itself and is reaped in the background, and the step counts as not done: the earlier item stays and a later load tries again. The reason is in the incident note: killing a client that waits in a Keychain dialog crashed the security daemon and locked the owner's login keychain. If the bound in `src/platform/name_migration/keychain.rs` kills the child today, that is a defect this repair removes.
   c. Say in the RESULT whether any other Keychain child process in the tree, outside the rename path, is killed or signalled on a timeout, with path:line. Do not change those here.
   d. Tests stay injected. No real Keychain call of any kind on this Mac (never run `security`).
4. N2: the issuer fallback decides by where the ledger actually is: the current ledger when it is present, otherwise the earlier location when its ledger is present. Add a test. N3: no change.
5. The sweep, so that no third marker is waiting. Classify every row of the worklist whose shape is `ident` or `config-line`, and a `prose` row only when its text is compared, parsed or stored and not just shown. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/literal-sweep.md`: one line per distinct old value (or per group that is plainly one case, such as the packaging lines), with its places and exactly one class:
   - `shown`: text for a person or a log;
   - `build`: build, packaging or test tooling, with the old-name fallback where one exists;
   - `moved`: a name an install holds (folder, launchd label, bundle or defaults domain, defaults key, Keychain service or account, environment variable, Linux unit or path). Name the code that carries the earlier value over, path:line. Where no code carries it, that is a finding: fix it, or say why no install can hold the earlier value;
   - `bytes`: stored in a file, database, backup or export; hashed, signed or authenticated; compared with bytes an earlier build wrote; or sent to a peer that has not switched. These must be the earlier bytes. Restore each one that is not, add its keep rule to `scripts/rename/keep.txt` in the workspace repository and the keep marker the name policy needs.
   Do not paste the worklist into the table; cite rows by path:line.
6. Delete Hub and Data: check that it also removes what an install under the earlier name can leave behind after the hand-over (earlier folders kept by the both-kept case, the earlier LaunchAgent file, the earlier defaults domain, earlier Keychain items whose no-prompt removal was refused). State what it does today. Fix a gap when the fix is small and inside the removal code; otherwise list it in the RESULT.
7. The full test run at 208e9f0d: its result is in `/Volumes/4TB/dev/jobs/teslatlas-service/t12b-fulltest-out/` (`failure-detail.txt`, `full.log`); the job's own `t12b-fulltest/log.txt` ends with the exit line and may still be running when you start. If `interop_fixture` or anything else fails there, find out whether the rename caused it and fix what the rename caused. Say which failures are not the rename's, with the evidence.

## Verify
- `cargo check --locked --tests`; Clippy with `-D warnings`; `cargo test --locked --lib` filtered to credential_recovery, name_migration, the window claim, anchor and issuer tests, browser_cors and hub_sync_v1; `scripts/test-macos-appkit-focused.sh` for the data-removal tests and `HubRenameMigrationTests`; the rename tool's `--check` reporting changed=0 unknown=0; `python3 scripts/verify-name-policy.py --strict`; `python3 scripts/verify-repository-layout.py`.
- The lead runs the full gate afterwards; do not run it yourself.

## Constraints
- This is the one repair round. After it the reviewer gives one yes or no on this diff and on the sweep table. Close every item, or say exactly why not.
- Files: the Hub tree as before, plus `scripts/rename/keep.txt` in the workspace repository at `/Users/owner/dev/source/teslatlas-service` (commit it there with a pathspec, as you did for b7e4e1c), plus notes under `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/`.
- The installed Hub on this Mac is collecting for the owner: install nothing, and run no launchctl command against `com.teslatlas.hub` or `com.tesatlas.hub`.
- Commit after every step that compiles, with conventional messages, so a stop loses nothing. Never push, merge or switch branches.
- The project's own-code rule: no TeslaMate source is opened, copied, translated or adapted.

## Done when
- Items 1 to 7 are closed or answered, the verify list passes at your new head, and the RESULT names that head and lists the keep rules added.
