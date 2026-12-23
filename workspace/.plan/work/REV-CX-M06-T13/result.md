## RESULT REV-CX-M06-T13
status: done
summary: verdict: changes-required
  reviewed: 24df53d
  Independent Codex review of Claude-authored commits; no previous review.
  Three blocking and two non-blocking findings.
  Read-only sandbox prevents findings.md and progress.md writes; findings follow inline.
changes: none
verification: PASS frozen HEAD, clean tree, git diff --check, verify-own-code.py (0 hits), verify-provenance.py, verify-repository-layout.py and verify-name-policy.py --strict. In-memory TOML probe confirmed duplicate-key rejection. No builds or product tests run.
risks: Static review only; Linux compilation and app/service journeys were not executed.
questions_for_g: none

### Findings

Paths below are relative to hub/.

1. **Blocking - opening Backups can delete the explicitly configured file source.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:145-147`: loading ignores `password_source` and unconditionally attempts migration. With `"file"` and the app-owned `backup-password` pathname, opening the section stores its contents in Keychain and unlinks the file, while the configuration still tells the service to read that file. Loading reports success; subsequent backups fail.
   **Required fix:** validate the source before any migration. Preserve an explicit file source and its file; refuse unsupported or unknown sources clearly before side effects. Add a load regression proving configuration, file and Keychain remain unchanged.

2. **Blocking - saving silently changes sources without establishing the target password.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:213`: every save replaces the source with `"keychain"`. For a hand-edited `"file"` configuration naming `/custom/password`, saving only the interval with no new password skips migration but changes the source. The service then uses a missing or stale Keychain item under that account. Unknown source values are likewise overwritten rather than refused.
   **Required fix:** reject unsupported source changes before mutation, or complete an explicit, verified transfer before changing the setting. Never select an unestablished target password. Add no-password saves for custom file sources, stale Keychain items and unknown values.

3. **Blocking - valid quoted source keys become invalid duplicate keys.** `macos/TeslatlasHubApp/TeslatlasHubApp/HubMaintenance.swift:241-250`: the writer recognises only bare `password_source`. A valid `[backup]` containing `"password_source" = "file"` receives an additional bare `password_source = "keychain"` entry. These are the same TOML key, so the saved configuration cannot load.
   **Required fix:** recognise TOML-equivalent quoted keys and replace exactly one entry, or refuse unsupported syntax before writing. Test both quoted-key forms and parse the saved configuration with the service loader.

4. **Non-blocking - the app cannot retain a valid pathless Keychain schedule through ordinary editing.** `src/runtime/config.rs:94` and `macos/TeslatlasHubApp/TeslatlasHubApp/HubBackupPresentation.swift:68`: the service now accepts `"keychain"` without `password_file`, using `unattended-backup`. The app discards source information and treats the missing path as a missing password, so saving an enabled schedule demands password re-entry despite its configured Keychain source.
   **Required fix:** carry the resolved source/account through the app model and validation. Test loading and saving a pathless Keychain schedule without replacing its password.

5. **Non-blocking - password-source instructions remain inaccurate.** Every affected user-facing sentence in the two requested files is:
   - `src/runtime/operator/cli.rs:594-595`: “The destination and the password file default to the `[backup]` configuration; the password itself is never an argument.” The default password source can now be Keychain.
   - `src/runtime/operator/cli.rs:601`: “Owned mode-0600 file holding the recovery password (default: `backup.password_file`).” Omitting this option uses the configured source, including Keychain.
   Also inaccurate: the refusal at `src/runtime/backup_schedule.rs:466`, “no backup password file: set backup.password_file or pass --password-file”, omits configuring Keychain. `src/application/main/backup.rs:5-6` says the password stays in the configured file; this is a source comment, not user-facing help.
   **Required fix:** describe the configured password source as the default and `--password-file` as an explicit file override; update the missing-source refusal and source comment.

The legacy mapping matches fba52bd: absent source plus a path means Keychain on macOS and file elsewhere; absent source and path remains unconfigured. Explicit unknown values fail parsing; Keychain is refused off macOS during validation. Scheduled and manual default dispatch have no service-side fallback; explicit `--password-file` remains a file override. No new Linux cfg fault was identified.

No existing test assertion was weakened. New configuration and app-write assertions depend on this change; the runner’s no-fallback invariant pre-existed. The added tests omit findings 1-4.

No apparent copied/adapted implementation or new attribution marker was found. T08/T09 findings are not worsened. T12 migration defects now additionally affect explicit file configurations, as described in findings 1-2; the remaining known findings are not worsened by this diff.
