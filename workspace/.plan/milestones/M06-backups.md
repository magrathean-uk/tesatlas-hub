---
id: M06
name: backups
weight: 10
status: planned
---
# M06 backups
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

G2-8 subset for the beta, per the frozen Backups row of the MASTER_PLAN Decisions table, plus the GUI device list and revoke carried from G2-3.

## Goal
Manual and scheduled encrypted backups to a user-selected folder run through the real user flows (the Mac app's "Back up now" and the service schedule), keep the last good generation in every failure case, authenticate every generation, never stage plaintext, exclude owner refresh tokens and Fleet private keys, restore on a replacement host from the bundle and password only, and never resurrect revoked access; the Mac app lists paired devices and revokes one.

## Definition of Done
- [x] Interruption, wrong password, corruption, unavailable or full destination, cancellation, concurrent compaction and rotation failure keep the last good generation (repo hub): `cargo test --locked --lib data_recovery` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] Every generation is authenticated; rotation deletes only generations whose authenticated manifest this Hub wrote; a substituted or foreign file in the destination is never deleted, trusted or restored (<open security finding>) (repo hub): `cargo test --locked --lib backup_path_substitution` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] The archive streams encrypted straight to the destination with no plaintext staging copy (repo hub): `cargo test --locked --lib backup_no_plaintext_staging` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] Owner refresh tokens and Fleet virtual-key private keys are absent from every bundle (repo hub): `cargo test --locked --lib backup_secret_exclusion` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] A pre-revocation backup does not resurrect access after restore; restore regenerates TLS identity, cursor key and bearers (repo hub): `cargo test --locked --lib restore_revocation` (evidence: batch 3 on the stack and local hub `main` at 4faacea; M02-INT2 ran each suite once, umask 022: library 3306 passed with the 1 test-side failure fixed and re-run, binary 130, cli_admission 7, AppKit 730 run and 729 passed; `.plan/work/M02-INT2/logs/`)
- [x] The service runs scheduled backups from its configuration (interval, keep count, destination) and "Back up now" triggers the same operation (repo hub): `cargo test --locked --lib backup_schedule` (evidence: batch 4 on hub `main` 5e9eef4; M02-INT3 ran each suite once, umask 022: library 3359 passed and 0 failed, binary 129 plus the 1 test-side fix re-run, cli_admission 8, delivery_restart 8, AppKit 747 of 747; `.plan/work/M02-INT3/logs/`)
- [x] The Mac app offers "Back up now", the schedule settings and the device list with revoke (repo hub): `scripts/test-macos-appkit-focused.sh BackupSettingsTests DeviceListTests` (evidence: batch 4 on hub `main` 5e9eef4; M02-INT3 ran each suite once, umask 022: library 3359 passed and 0 failed, binary 129 plus the 1 test-side fix re-run, cli_admission 8, delivery_restart 8, AppKit 747 of 747; `.plan/work/M02-INT3/logs/`)
- [x] Review: other-family review approves the backup, restore, schedule and device-list changes (`.plan/work/REV-M06-T01/result.md`; final yes `.plan/work/REV3-CX-M06-T06/result.md` at 26bcb94, landed 11a530a)
- [ ] Review: journey 5 through the real user flows: a manual backup from the Mac app and a scheduled backup from the service during a G-approved collection window; restore on a fresh guest with bundle and password plus a fresh Hub login and re-pairing, with the Mac Hub's collector stopped (redacted attestation `.plan/work/M06-T05/receipt.md`; raw evidence in `~/dev/machine/records/teslatlas/hub-evidence/M06-T05/`)

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M06-T01 | Implement the service-owned encrypted backup operation and failure handling | codex | L | size:L, cross-cutting | done |
| M06-T02 | Authenticate generations, exclude secrets and bar restore from resurrecting access | codex | L | size:L, cross-cutting, hard | done |
| M06-T03 | Add backup scheduling, configuration and the CLI trigger to the service | codex | M | size:M | done |
| M06-T04 | Add Back up now, schedule settings and the device list to the Mac app | codex | M | size:M | done |
| M06-T05 | Run the backup and replacement-host restore journey | terra | M | size:M, gate | todo |
| M06-T06 | Review the backup, restore, schedule and device-list changes | sol | M | size:M | done |
| M06-T07 | Back up catalogues above the in-memory cap and move the pin table into the schema | sol | M | size:M, hard | done |
| M06-T08 | Ship encrypted verify and restore commands and make backups encrypted by default | sol | L | size:L, risk:high | done |
| M06-T09 | Restore regenerates the cursor key and re-signs sync state without the old host's key export | sol | L | size:L, risk:high | done |
| M06-T10 | Remove the fixed member cap from backup and restore | sol | L | size:L, risk:high | done |
| M06-T11 | Authenticate every published generation before reporting success, and close the admission and staging gaps | sol | M | size:M, risk:high | done |
| M06-T12 | Keep the unattended backup password in the Mac Keychain | sol | M | size:M, risk:high | done |
| M06-T13 | Name the backup password source in the configuration | sol | S | size:S, risk:high | done |
| M06-T14 | Recovery commands: password input and destination admission repaired | sol | L | size:L, risk:high | done |
| M06-T15 | Large catalogues, staging and retention repaired | sol | L | size:L, risk:high | done |
| M06-T16 | Restore re-keys the physical sync state too | sol | L | size:L, risk:high | done |
| M06-T17 | Keychain password and password source: access, migration and refusals repaired | sol | L | size:L, risk:high | done |
| M06-T18 | Backup verify and restore ignore macOS Finder metadata | codex | S | size:S | done |
| M06-T19 | Close the REV2-CX-M06-T06 findings: truthful backup completion, Finder metadata outside the entry bound | sol | M | size:M, risk:high | done |
| M06-T20 | The Hub app build signs the embedded service binary with the stable Apple Development identity | terra | S | size:S, risk:high | done |
| M06-T21 | A backup states its space needs and stops before it exceeds a scratch budget (design M08-T20) | sol | S | size:S, risk:high | todo (DEC-237) |

## Acceptance criteria
### M06-T01 Implement the service-owned encrypted backup operation and failure handling
- Online catalogue copy under the publication gate, packs under a pin row that GC and compaction respect, one stream-encrypted archive per generation with the reviewed password-based AEAD format, user-kept recovery password; each failure case in the first DoD item has a test under `data_recovery`.
- Starts after M01-T06 (DEC-071); secret exclusion stays in M06-T02. Merges `main` back after M01-T07.
- repo: hub
- verify: `cargo test --locked --lib data_recovery && cargo test --locked --lib backup_no_plaintext_staging`
- files: `src/storage/data_recovery.rs`, `src/storage/data_recovery/**`

### M06-T02 Authenticate generations, exclude secrets and bar restore from resurrecting access
- Authenticated manifest per generation; rotation acts only on own authenticated manifests; POSIX admission on local volumes only, network and removable destinations rely on the authenticated encryption; owner refresh tokens and Fleet private keys are excluded and restore re-requires a fresh Hub login and a new virtual key; revoked devices stay revoked; tests `backup_path_substitution`, `backup_secret_exclusion`, `restore_revocation`.
- Serial after T01 (shares `data_recovery`).
- repo: hub
- verify: `cargo test --locked --lib backup_path_substitution && cargo test --locked --lib backup_secret_exclusion && cargo test --locked --lib restore_revocation`
- files: `src/storage/data_recovery.rs`, `src/storage/data_recovery/**`, `src/auth/credential_recovery.rs`, `src/auth/credential_recovery/**`

### M06-T03 Add backup scheduling, configuration and the CLI trigger to the service
- Configuration section (destination, interval, keep count, enabled), a service timer that runs the T01 operation, and a CLI verb that the Mac app calls for "Back up now"; test `backup_schedule` covers schedule, manual trigger, overlap refusal and restart.
- Serial with M02-T02, M02-T03 and M05-T05 (shared config and CLI files).
- repo: hub
- verify: `cargo test --locked --lib backup_schedule`
- files: `src/runtime/backup_schedule.rs`, `src/runtime/backup_schedule/**`, `src/runtime/config.rs`, `src/application/main/backup.rs`, `src/application/main/cli.rs`, `src/application/main/dispatch.rs`

### M06-T04 Add Back up now, schedule settings and the device list to the Mac app
- "Back up now" with progress and the last good generation shown; schedule settings bound to the T03 configuration; paired devices with their car grants and revoke through the existing route; AppKit tests run with no window activation, on the built-in screen only.
- Serial with M04-T03 (same module); runs after T03 and M07-T01.
- repo: hub
- verify: `scripts/test-macos-appkit-focused.sh BackupSettingsTests DeviceListTests`
- files: `macos/**`

### M06-T05 Run the backup and replacement-host restore journey
- G gate: inside a G-approved collection window, one manual backup from the Mac app and one scheduled backup from the service; then, with the Mac Hub's collector stopped, restore on a fresh guest through the `vm-tart` wrapper with bundle and password only, a fresh Hub login and re-pairing; binaries copied in over SSH, no toolchain in the guest.
- Raw evidence stays in `~/dev/machine/records/teslatlas/hub-evidence/M06-T05/` (internal drive, mode 0700); the receipt is a redacted attestation with the sha256 and path of each raw file (ARCHITECTURE.md Conventions, private evidence).
- repo: workspace
- verify: `test -s .plan/work/M06-T05/receipt.md && test -d ~/dev/machine/records/teslatlas/hub-evidence/M06-T05 && test "$(stat -f %Lp ~/dev/machine/records/teslatlas/hub-evidence)" = 700`
- files: `.plan/work/M06-T05/**`, `~/dev/machine/records/teslatlas/hub-evidence/M06-T05/**`

### M06-T06 Review the backup, restore, schedule and device-list changes
- Other-family review (Tier A: secrets and crypto) of T01 to T04 at a frozen hub commit against the MASTER_PLAN Backups decision; verdict approve or numbered gaps.
- repo: workspace
- verify: `test -s .plan/work/REV-M06-T01/result.md`
- files: `.plan/work/REV-M06-T01/**`

### M06-T07 Back up catalogues above the in-memory cap and move the pin table into the schema
- Follow-up to M06-T01 round 2 (DEC-079). A catalogue larger than the in-memory cap (256 MiB) is backed up through an encrypted temporary copy, so no plaintext page ever reaches disk and the 1 GiB peak holds; a test backs up and restores a catalogue above the cap under a memory limit and scans scratch while it runs. The refusal for large catalogues is removed.
- `backup_pack_pins` is created by a schema migration instead of on first use; sealed copies and restored catalogues carry no pin rows.
- Runs after M06-T02.
- repo: hub
- verify: `cargo test --locked --lib data_recovery && cargo test --locked --lib backup_no_plaintext_staging && cargo test --locked --lib backup_large_catalogue`
- files: `src/storage/data_recovery.rs`, `src/storage/data_recovery/**`, the schema migration files for `backup_pack_pins`

### M06-T08 Ship encrypted verify and restore commands and make backups encrypted by default
- From the milestone review REV-M06-T06 (`.plan/work/REV-M06-T06/result.md`, finding 2, at cf4b2e6; DEC-095) against the frozen Backups decision ("encrypted by default with a user-kept recovery password"): first confirm the finding with a failing test or refute it with evidence. Then the shipped `verify` and `restore` commands accept an encrypted bundle with the recovery password read securely (never an argument, never logged or echoed), the shipped `backup` command produces the encrypted bundle by default, and this recovery flow refuses an unauthenticated plaintext directory backup unless the operator names that older format explicitly.
- Tests: an encrypted backup made by the shipped command verifies and restores through the shipped commands; a wrong password and a plaintext directory offered without the explicit flag are refused before anything is written.
- repo: hub
- verify: `cargo test --locked --lib data_recovery && cargo test --locked --bin teslatlas-hub backup`
- files: `src/application/main/dispatch.rs` (the backup, verify and restore commands only), `src/runtime/operator/cli.rs`, `src/storage/data_recovery.rs`, `src/storage/data_recovery/**`, `src/application/main/*backup*tests.rs`, `docs/operations/**` (backup and restore pages), `provenance-manifest.json`

### M06-T09 Restore regenerates the cursor key and re-signs sync state without the old host's key export
- REV-M06-T06 finding 3 against the frozen decision ("TLS identity, cursor key and all bearers are regenerated and every client re-pairs"): confirm or refute first. A Hub restored from bundle and password alone, on a fresh host, starts its API after a fresh login and re-pairing: restore regenerates the cursor key and rebuilds or re-signs the affected sync state, history is preserved, every old bearer and cursor is invalid, and no `restore-recovery-credentials` step with material from the old host is needed.
- Tests: restore of a store with signed sync history onto a fresh data directory reaches a serving API; a pre-restore client credential and cursor are refused; history rows and pack hashes are unchanged.
- Runs after M06-T08 and after M03-T10 has landed (both touch its files).
- repo: hub
- verify: `cargo test --locked --lib restore_revocation && cargo test --locked --lib data_recovery`
- files: `src/storage/data_recovery.rs`, `src/storage/data_recovery/**`, `src/runtime/operator/authority.rs`, `src/application/main/dispatch.rs` (the restore and start-up path only), `src/sync/**` (re-signing only), `docs/operations/**`, `provenance-manifest.json`

### M06-T10 Remove the fixed member cap from backup and restore
- REV-M06-T06 finding 5 against the frozen decision ("no fixed member cap"; the History row notes 4,096 members is already exceeded after a rotation): confirm first. Backup and restore handle any number of members with bounded memory; no count or manifest limit that grows with history refuses a backup. If this needs a bundle format change, write the change and its compatibility rule (older bundles still verify and restore) in the notes before coding.
- Tests: backup, verify and restore of a store above the old ceiling (5,000 or more members, small ones), with the peak footprint recorded; an older-format bundle still restores.
- repo: hub
- verify: `cargo test --locked --lib data_recovery`
- files: `src/storage/data_recovery.rs`, `src/storage/data_recovery/encrypted_backup.rs`, `src/storage/data_recovery/encrypted_backup/**` except `retention.rs`, `src/storage/data_recovery/tests/**`, `docs/operations/**`, `provenance-manifest.json`

### M06-T11 Authenticate every published generation before reporting success, and close the admission and staging gaps
- REV-M06-T06 findings 7, 1 and 4: confirm each first. (7) A backup reports success, and the schedule records a last good generation, only after the complete published file has been authenticated and its written-object identity established, on every destination including those without ownership (the frozen decision: such destinations "rely on the authenticated encryption"); an invalid publication is an error distinct from a pruning failure. (1) The destination's ACL is inspected on the held object, not through a pathname that can be swapped; an ancestor-swap test covers it. (4) A restore that fails authentication at any point leaves no plaintext staging behind, including after an interruption (cleaned at the next start), and nothing from an unauthenticated bundle is ever adopted.
- repo: hub
- verify: `cargo test --locked --lib data_recovery && cargo test --locked --lib backup_schedule`
- files: `src/storage/data_recovery/encrypted_backup/retention.rs`, `src/storage/data_recovery/backup_admission.rs`, `src/runtime/backup_schedule.rs`, `src/storage/data_recovery/encrypted_backup.rs` (the publication result and restore staging cleanup only; coordinate with M06-T10, which runs first), `src/storage/data_recovery/tests/**`, `provenance-manifest.json`

### M06-T12 Keep the unattended backup password in the Mac Keychain
- REV-M06-T06 finding 6 against the frozen decision ("Unattended unlock: Mac Keychain; Linux `systemd-creds` or a root-owned 0600 credential; Docker a mounted secret"): confirm first. On the Mac the app stores the unattended backup password in the Keychain and the service reads it from there; no plaintext `backup-password` file is written, and an existing one is migrated into the Keychain and removed. The file path that remains for Linux and Docker refuses a file another account can read or write through its mode or an ACL.
- Write the design in the notes first (which keychain and access group the service can read when it runs without a logged-in user, and what happens when it cannot); if the service cannot read any Keychain item in its run context, stop and return the options instead of weakening the rule.
- Tests use a disposable test keychain or an injected store, never the login keychain; AppKit tests do not steal focus.
- repo: hub
- verify: `cargo test --locked --lib backup_schedule && scripts/test-macos-appkit-focused.sh BackupSettingsTests`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/**` (Keychain access for the backup password only), `macos/TeslatlasHubApp/TeslatlasHubAppTests/BackupSettingsTests.swift`, `src/runtime/backup_schedule.rs`, `src/runtime/backup_schedule/**`, `docs/operations/**`, `provenance-manifest.json`

### M06-T13 Name the backup password source in the configuration
- Follow-up of M06-T12 (fba52bd, `hub/.plan/work/M06-T12/result.md`): `src/runtime/config.rs` still requires `backup.password_file` whenever backups are enabled, and on the Mac that path is now only the Keychain item's account name. Add an explicit `backup.password_source` with the values `keychain` (Mac only; refused with a clear error elsewhere) and `file` (the path rules M06-T12 kept for Linux and Docker). With `keychain`, `password_file` is not required and no file is read; with `file`, it is required as today. A configuration written before this change keeps working and means what it meant (state the mapping in the RESULT); nothing weakens the frozen rule (unattended unlock: Mac Keychain; Linux `systemd-creds` or a root-owned 0600 credential; Docker a mounted secret).
- The Mac app writes `password_source = "keychain"` when it configures scheduled backups; the Keychain item itself does not change. Docs under `docs/operations/**` name the setting.
- Tests named with the prefix `backup_password_source`: each value accepted where valid; `keychain` refused off the Mac; `file` without a path refused; an old configuration still loads with the same behaviour; the schedule reads the password from the named source only.
- repo: hub
- verify: `cargo check --locked --tests && cargo test --locked --lib backup_password_source && cargo test --locked --lib backup_schedule`
- files: `src/runtime/config.rs`, `src/runtime/config/**`, `src/runtime/backup_schedule.rs`, `src/runtime/backup_schedule/**`, `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/BackupSettingsTests.swift`, `docs/operations/**`

### M06-T14 Recovery commands: password input and destination admission repaired
- DEC-122. Repair round of M06-T08 on top of M06-T11 (`task/M06-T11-authenticate-published-generation`, 07c87b9). Closes the six findings of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T08/result.md`: read it first; keep what the reviewer accepted.
- Finding 1, recovery side only: a bundle the scheduled backup wrote with any password it accepts today verifies and restores through the shipped commands, by an explicitly selected, bounded, lossless stdin mode; the scheduled producer's own validation belongs to M06-T17 and is not touched here.
- Findings 2 and 4: the destination is refused when it is a link or not owner-only (ACL grants included) on volumes that enforce ownership, and the checks are bound to the directory actually opened, so an ancestor swapped after the check cannot redirect the write.
- Findings 3, 5 and 6: an overlong terminal line is discarded with echo still off and never truncated into an accepted password; piped input is read as one bounded line with a stated rule for trailing input; echo is restored on Ctrl-C and on termination, and a failed restoration is reported.
- Each finding gets a test that fails on 07c87b9; the reviewer's named regressions (stable link, ancestor swap, PTY oversize, open pipe) are covered or the notes say plainly why one cannot run here. No existing test weakened.
- repo: hub
- verify: `cargo test --locked --lib data_recovery && cargo test --locked --bin teslatlas-hub backup`
- files: `src/storage/data_recovery/recovery_password.rs`, `src/storage/data_recovery/backup_admission.rs`, `src/storage/data_recovery/encrypted_backup.rs` (destination resolution only), `src/storage/data_recovery/tests/**`, `src/storage/data_recovery/tests.rs`, `src/application/main/dispatch.rs`, `src/application/main/backup.rs` (only lines for a new switch), `docs/operations/**`, `provenance-manifest.json`

### M06-T15 Large catalogues, staging and retention repaired
- DEC-122. Repair round of M06-T10 and M06-T11, on top of M06-T14 (`task/M06-T14-recovery-commands-repair`, 543c512). Closes the four findings of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T10/result.md` and the six of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T11/result.md`: read both first.
- M06-T10: backup and restore hold no history-sized collection in memory; capacity admission counts the per-member overhead; any bundle the producer accepts is one restore accepts (no fixed no-op directory ceiling left on the restore side); new plaintext backups have no history-dependent cap either.
- M06-T11: success is never reported for a publication replaced after it was opened, on ownership-free destinations too; staging work stays bound to the locked directory and not to its pathname; retention authenticates the newest kept generation before it removes anything, so the last good generation always survives; a failed clean-up of an interrupted run is reported, not counted as done; interrupted restores left by the earlier naming are cleaned too; the added authentication pass observes cancellation.
- Carried from M06-T14 (DEC-124): finding 6 of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M06-T08/result.md`: in `recovery_password.rs` the activation of the hidden-typing terminal mode, including the completion of the mode-changing child, is serialised with signal restoration and termination, so a signal in that instant cannot leave the terminal changed; with a deterministic activation-race regression. Only that in this file.
- Each finding gets a test that fails before the change. No existing test weakened.
- repo: hub
- verify: `cargo test --locked --lib data_recovery`
- files: `src/storage/data_recovery.rs`, `src/storage/data_recovery/**` (except `backup_admission.rs`, `cursor_reissue.rs` and its tests; in `recovery_password.rs` only the carried finding 6), `docs/operations/**`, `provenance-manifest.json`

### M06-T16 Restore re-keys the physical sync state too
- DEC-122. Repair round of M06-T09 on its own branch from M06-T11 (07c87b9), beside M06-T14 and M06-T15. Closes the three findings of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T09/result.md`: read it first.
- After a restore no stored signature made with the old key remains: the pending and retained physical admissions, the 1.4 delta transitions and the prepared-map receipts are re-signed with their claims and pack bytes kept, or invalidated where a signed fallback already gives the App a clear answer; the notes say which and why. A catalogue holding only physical signed state gets its key at restore.
- A re-paired App gets a usable answer at once: an adjacent retained base gets a delta or a signed restart, never a 503; prepared map receipts and packs are served without another import.
- Tests: a physical-only restore, the stored adjacent transition with its HTTP answer, and receipt and pack retrieval straight after re-pairing; each fails on 07c87b9.
- The import seam stack (not landed) changes `physical_v3_admission.rs`, the 1.4 route and the planner: outside `src/storage/data_recovery/**` add new functions only and edit no existing one; list in the notes every table with signed state that this restore now covers, for the integration to compare against the seam.
- repo: hub
- verify: `cargo test --locked --lib restore_revocation && cargo test --locked --lib data_recovery`
- files: `src/storage/data_recovery/cursor_reissue.rs`, `src/storage/data_recovery/cursor_reissue/**`, `src/storage/data_recovery/tests/m06_t09.rs`, `src/storage/data_recovery/tests/**` (new files), `src/storage/data_recovery/tests.rs` (module line), additive helpers in `src/storage/db/physical_v3_admission.rs`, `src/sync/prepared_map.rs` and `src/api/server/hub_sync_v1.rs`, `docs/operations/**`, `provenance-manifest.json`

### M06-T17 Keychain password and password source: access, migration and refusals repaired
- DEC-122. Repair round of M06-T12 and M06-T13 on top of M06-T13 (`task/M06-T13-backup-password-source`, 24df53d). Closes the ten findings of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T12/result.md`, the five of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T13/result.md`, and the producer side of finding 1 of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M06-T08/result.md` (the scheduled reader accepts only passwords the recovery commands can take; one already in use keeps working). Read all three first.
- Hold released by DEC-156 (manager, 15 November): sign the service binary with the stable Apple Development identity so a rebuilt binary keeps Keychain access with no prompt (if not, stop and report before building on option A); prove everything on a throwaway keychain file or in a guest, never G's login keychain; one dialog on G's Mac or a securityd incident stops the task. Read `.plan/work/M06-T17/incident-2026-11-14.md` first; its keychain rules bind every run.
- Access (PROPOSED in DEC-123, not accepted; after the first run's probes, `hub/.plan/work/M06-T17/notes.md` sections 1 to 3): an item the app creates cannot be opened to the service without a prompt, so the bundled service binary creates and owns the item; the app hands it the password over stdin through one new service verb and never stores it itself. Proved by the first run: the service reads it; the app, other programs and a rebuilt binary are refused; replacement in place works. Follow the replace and migration order of notes section 3. No further probe may raise a macOS or Keychain dialog: no partition edits, no access-list edits after creation; the locked-keychain case is covered with an injected store.
- The stored password is never lost: a replacement commits before the old item goes; a migration validates, reads back through the service's access and only then removes the verified source file; the ACL refusal applies in the app as in the service; an existing item wins over a file that reappears and the conflict is reported; failed or half-done migrations are shown, not hidden; the file's identity is held through the migration; the Rust ACL check inspects the opened file.
- Source: the app honours `password_source` (never migrates or rewrites a configured file source unasked), writes one key whatever the quoting, and keeps a valid Keychain schedule through ordinary editing; a short altered item is refused as `backup_password_unavailable`; the Linux ACL test is right on Linux; every user-facing sentence the T13 review lists is corrected.
- Each finding gets a test that fails before the change; tests use a disposable keychain or an injected store, never the login keychain; AppKit tests do not steal focus. No existing test weakened.
- repo: hub
- verify: `cargo check --locked --tests && cargo test --locked --lib backup_password_source && cargo test --locked --lib backup_schedule && scripts/test-macos-appkit-focused.sh BackupSettingsTests`
- files: `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/HubBackupPresentation.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/**` (backup password and source only), `macos/TeslatlasHubApp/TeslatlasHubAppTests/BackupSettingsTests.swift`, `src/runtime/backup_schedule.rs`, `src/runtime/backup_schedule/**`, `src/runtime/config.rs`, `src/runtime/config/**`, `src/application/main/backup.rs` and `src/runtime/operator/cli.rs` (help text, and the registration lines of the one new verb), `src/application/main/dispatch.rs` (the one dispatch arm of that verb only; M06-T14 is changing this file: touch nothing else in it), `docs/operations/**`, `provenance-manifest.json`

### M06-T18 Backup verify and restore ignore macOS Finder metadata
- DEC-139. On the owner's Mac a `.DS_Store` file appears in backup roots and restored data roots (Finder writes it when a folder is viewed), and verify and restore then refuse a good backup ("unknown or missing members"); four m06_t15 tests fail this way on main 957a30c and c753737.
- Backup verify, restore and the restored data root check ignore `.DS_Store` and AppleDouble `._*` files at the roots they check (never copy or restore them); any other unknown member is still refused. The producer never writes them.
- Tests: a backup root and a restored data root holding `.DS_Store` and a `._x` file verify and restore; an unknown `extra.txt` is still refused; the four m06_t15 tests pass.
- repo: hub
- verify: `cargo test --locked --lib storage::data_recovery -- --test-threads 3`
- files: `src/storage/data_recovery/**`

### M06-T19 Close the REV2-CX-M06-T06 findings: truthful backup completion, Finder metadata outside the entry bound
- Repair round (DEC-131) for the two blocking findings of `.plan/work/REV2-CX-M06-T06/findings.md` at f0d1703: (1) the Mac app shows "Backup finished" only with evidence of the requested run's own successful generation; an absent or stale outcome after a timeout and restart is shown as interrupted or unconfirmed, the last good generation still shown; (2) verified regular Finder metadata is filtered while enumerating, before the real-member bound, for listed packs and restored data; unknown names and metadata-shaped directories or symlinks are still refused.
- Each finding gets the regression the findings file names, failing before the change. `src/storage/data_recovery.rs` is split into submodules below 3000 lines with no behaviour change, so `scripts/verify-repository-layout.py` passes for it.
- repo: hub
- verify: `cargo check --locked --tests && cargo test --locked --lib data_recovery -- --test-threads 3 && cargo test --locked --lib backup_schedule -- --test-threads 3 && scripts/test-macos-appkit-focused.sh BackupSettingsTests`
- files: `src/storage/data_recovery.rs` and a new `src/storage/data_recovery/**`, `src/runtime/backup_schedule.rs`, `src/runtime/backup_schedule/**`, `macos/TeslatlasHubApp/TeslatlasHubApp/BackupSettingsView.swift`, `macos/TeslatlasHubApp/TeslatlasHubApp/HubBackupPresentation.swift`, `macos/TeslatlasHubApp/TeslatlasHubAppTests/BackupSettingsTests.swift`, and their tests

### M06-T20 The Hub app build signs the embedded service binary with the stable Apple Development identity
- `scripts/build-macos-app.sh` (and `project.yml` where `CODE_SIGNING_ALLOWED: NO` blocks it) signs the embedded `teslatlas-hub` with the Apple Development identity of team <apple-team-id> and `--identifier uk.magrathean.teslatlas.hub.service` (DEC-156 condition 1, proven in the guest by M06-T17), so an updated Hub keeps reading its backup password with no prompt and no re-save. Signing only; no keychain write or probe on G's Mac; if signing raises any dialog, stop and report.
- repo: hub
- verify: `scripts/build-macos-app.sh` then `codesign -dvv` on the embedded binary shows the team and identifier
- files: `scripts/build-macos-app.sh`, `macos/TeslatlasHubApp/project.yml`

- 15 Nov: folded into the M06-T17 repair round (REV-CX-M06-T17 CR-1).

### M06-T21 A backup states its space needs and stops before it exceeds a scratch budget
- From the design note `.plan/work/M08-T20/design.md` (backups section, recommendation 3) and the guest runs (a scheduled backup of a 2.28 GB store failed for want of about 6.3 GB in the temp folder). The encrypted backup needs about 2.6 times the catalogue's size plus 277 MiB of scratch in the temp folder; the packs need room at the destination, not in scratch.
- A configured scratch budget and an approved scratch location; the app and the command line show the three needs separately (catalogue, scratch, destination) before a backup starts; a backup whose need exceeds the budget, or whose catalogue grows past it under the snapshot gate, refuses before it attaches or copies. No unencrypted spill; an interrupted backup keeps the last good archive; a restore on another Mac holds every dependency.
- repo: hub
- verify: `cargo test --locked --lib backup_` (lane)
- files: `src/storage/data_recovery/encrypted_backup.rs`, `src/storage/data_recovery.rs`, their tests, the app's backup settings text
