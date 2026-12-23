## RESULT REV-CX-M06-T08
status: done
summary: verdict: changes-required
  reviewed: 21edb34
  Independent Codex review of the Claude-authored commit completed.
  Sandbox prevents findings.md and progress.md writes; findings returned inline.
changes: none
verification: PASS frozen HEAD, clean worktree, diff --check, layout, provenance, strict name-policy and own-code scan (zero markers). No builds. Disposable PTY probe blocked by sandbox temporary-file restriction.
risks: Static review; production password input was not executed.
questions_for_g: none
### Findings

Code paths below are relative to hub/.

1. **Blocking - scheduled backups can use passwords the recovery commands cannot accept.** `src/storage/data_recovery/recovery_password.rs:68` rejects embedded CR, LF and NUL. The scheduled reader (`src/runtime/backup_schedule/password.rs:99`) accepts these UTF-8 characters, and its runner encrypts with them. Consequently, a valid scheduled bundle can be unrecoverable through both new commands even with the correct password. **Required fix:** provide an explicitly selected, bounded, lossless stdin recovery mode for previously accepted passwords; align future producer validation. Test actual scheduled bundles through shipped verification and restore with these characters.

2. **Blocking - destination admission follows links and can validate a different location from the opened directory.** `src/application/main/dispatch.rs:1457` introduces the call to `create_encrypted_backup`; its destination resolver (`src/storage/data_recovery/encrypted_backup.rs:745`) follows links and canonicalises before admission. A stable destination symlink is accepted. An ancestor swapped after canonicalisation can also redirect the subsequent open into live data while the containment check at `:845` still uses the earlier pathname. Descriptor-relative writes protect the directory only after that open. **Required fix:** reject destination links and bind traversal and containment checks to the actual opened directory, protecting against ancestor substitution. Add stable-link and ancestor-swap command regressions.

3. **Blocking - an overlong terminal password leaves its unread suffix queued.** `src/storage/data_recovery/recovery_password.rs:157` stops after 1,026 bytes without consuming the line ending. On a terminal that queues the longer line, refusal restores echo and exits with password bytes still available to subsequent terminal readers, potentially the invoking shell. **Required fix:** discard the rejected line securely while echo remains disabled, and ensure terminal input cannot silently truncate an accepted password. Add PTY coverage for oversized input and queued-byte cleanup.

4. **Blocking - the advertised private destination need not be private.** The new default at `src/application/main/dispatch.rs:1457` uses admission that checks only foreign write bits (`src/storage/data_recovery/backup_admission.rs:170`). An owned mode-0755 directory passes, contrary to the command's existing-private-folder requirement. **Required fix:** require owner-only directory access on ownership-enforcing volumes, including applicable ACL access; test refusal of readable or searchable foreign access.

5. **Non-blocking - stdin waits for EOF rather than one line.** `src/storage/data_recovery/recovery_password.rs:48` uses `read_to_end`. A producer that sends a complete password line but keeps the pipe open leaves the command waiting, including for an empty line; backup holds its instance lock meanwhile. **Required fix:** implement bounded line-oriented reading with a defined trailing-input policy. Test valid and empty lines through a pipe whose writer remains open.

6. **Non-blocking - cancellation leaves terminal settings changed.** `src/storage/data_recovery/recovery_password.rs:103` restores echo only through `Drop`; ordinary SIGINT/SIGTERM termination bypasses it. Restoration failures are also discarded at `:105`. The author's notes confirm the Ctrl-C failure. **Required fix:** restore saved settings on handled cancellation signals and report ordinary restoration failures; cover cancellation using a PTY.

The diff correctly connects encrypted creation, verification and restore, and requires explicit plaintext selection. Existing tests were not weakened. No apparent copied implementation or new third-party attribution marker was identified. Existing milestone faults allocated to M06-T09 through M06-T12 are outside this diff review.
