# Brief M08-T12 - the lead's ruling after the second review of the Hub rename (small follow-up, no behaviour change)

## Context
- Repository: the Hub. Your worktree is the working directory, on branch `task/M08-T12-hub-rename` at 9447623d (your repair head). The lead's full gate at that head has finished before this brief was sent; nothing else is using the working tree.
- The second review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T12B/findings.md`. B1, B2 and N2 are accepted as fixed. Its one objection (note 1) and its four classification notes (2 to 5) are ruled on below (DEC-181). There is no further review round: the lead checks this follow-up by its diff and by the gate.
- Export RUSTUP_TOOLCHAIN=1.98.1 in every job script and print `cargo --version`. Heavy commands go through hostload with `--wait 14400`; wait for the slot.

## Task
1. Note 1, the preflight in `src/platform/name_migration/keychain.rs` (`unlocked`, about lines 285 to 295): the reviewer is right that an attributes search does not show that a keychain is unlocked. The lock-state check is withdrawn from the ruling: it cannot be made truthfully in this crate (no binding, no unsafe code), and the hazard it guarded is gone now that a late helper is never killed. Make the code say what it does. Either remove the second attributes lookup, or keep it under a name that says what it shows (the item is still present and can be found without interaction). After this change no identifier, comment, test name, log text or document calls it a lock or unlock check. Keep the five-second bound, the abandonment without kill or signal, the background reaping and the unavailable-anchor result exactly as they are.
2. Say the remaining behaviour where the window anchors are described in `docs/operations/collection-windows.md`, in two sentences: when the login keychain is locked while the Hub reads an anchor, macOS may ask to unlock it; for the read of an anchor saved by an earlier build the Hub waits five seconds, never stops the system helper, and treats the anchor as unavailable until a later load.
3. Note 4, the Tesla-facing User-Agent values keep the bytes that the installed Hub sends today: `EXCHANGE_USER_AGENT` in `src/auth/credential_sign_in/exchange.rs` and `HUB_USER_AGENT` in `src/auth/legacy_auth/wire.rs` go back to main's `Teslatlas-Hub/` prefix, with the keep marker and a keep rule in `scripts/rename/keep.txt` (workspace repository). Adjust any test or test double that pins the value. The geocoder's value stays renamed.
4. Correct the sweep table `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/literal-sweep.md` for notes 2 to 5: the GPX creator is exported text and is renamed on purpose (new exports carry the current name; nothing reads it back); the default pairing label is a stored display default, renamed on purpose, and existing rows are untouched; the User-Agent values are sent to peers, with the Tesla-facing ones kept and the geocoder's renamed on purpose; the executable-identity environment key is `moved`, with its carrier named.

## Verify
- `cargo check --locked --tests`; `cargo test --locked --lib` filtered to name_migration, the window anchor tests, credential_sign_in, legacy_auth and geocoder; Clippy with `-D warnings`; the rename tool's `--check` reporting changed=0 unknown=0; `python3 scripts/verify-name-policy.py --strict`; `python3 scripts/verify-repository-layout.py`.

## Constraints
- Nothing else changes. No new behaviour, no refactoring.
- No real Keychain call of any kind on this Mac (never run `security`). Install nothing; no launchctl for the Hub's labels.
- Commit with conventional messages and pathspecs (the keep rule in the workspace repository as before). Never push, merge or switch branches.

## Done when
- Items 1 to 4 are done, the verify list passes, and the RESULT names the new head.
