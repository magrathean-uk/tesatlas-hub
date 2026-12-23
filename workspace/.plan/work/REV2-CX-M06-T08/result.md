## RESULT REV2-CX-M06-T08
status: done
summary: verdict: changes-required
  reviewed: 543c512
  Findings 1 to 5 closed within scope; finding 6 remains open during terminal-mode activation.
  Sandbox prevents findings.md and progress.md writes; findings returned inline.
changes: none
verification: PASS frozen HEAD, changed-file agreement, diff --check, layout, provenance, strict name-policy and own-code check (zero markers). No builds. PTY probe blocked by sandbox temporary-file restriction.
risks: Signal race established by static analysis, without runtime reproduction; focused suite receipts not independently rerun; full batch suites remain with coordinator.
questions_for_g: none
### Findings

Paths below are relative to hub/.

1. **Closed - previously blocking: scheduled-password recovery.** `src/storage/data_recovery/recovery_password.rs:132` selects bounded password-file mode; `:149` preserves embedded LF, CR and NUL and applies the scheduled file reader's trailing-line-end rule. Dispatcher coverage at `src/application/main/dispatch.rs:1679` verifies and restores a scheduled bundle. A valid password merely beginning with `#pw-file` remains ordinary input. A multiline password whose first line equals that marker can be supplied by prefixing the original password file with an additional header. Default trailing-input refusal does not lock the owner out: file mode carries the original file. Producer validation remains M06-T17.

2. **Closed - previously blocking: destination links and containment.** `src/storage/data_recovery/backup_admission.rs:207` opens the named destination with NOFOLLOW; `:228` checks pathname identity against the held directory. Containment at `:272` walks ancestry from its descriptor, and `src/storage/data_recovery/encrypted_backup.rs:914` invokes it. These protections apply to both the shipped command and the schedule.

3. **Closed - previously blocking: overlong terminal input.** `src/storage/data_recovery/recovery_password.rs:62` disables canonical input; `:259` wipes an overlong password and `:255` discards subsequent ordinary bytes until the line ends. The PTY regressions at `src/storage/data_recovery/tests/m06_t14.rs:348` and `:369` check refusal, queued-byte cleanup and an untruncated 1,024-byte password.

4. **Closed for shipped backup - previously blocking: destination privacy.** `src/application/main/dispatch.rs:1461` selects owner-only admission. `src/storage/data_recovery/backup_admission.rs:247` rejects foreign mode access and ACL allow entries. The schedule and backup-now deliberately retain no-foreign-write admission. Their weaker privacy policy is a schedule/App follow-up, not an outstanding defect in the shipped command.

5. **Closed - previously non-blocking: open-pipe input.** `src/storage/data_recovery/recovery_password.rs:114` returns on the first LF without awaiting EOF. `:138` refuses trailing bytes obtained in that read. The rule is documented and covered with valid, empty, CRLF and trailing-input cases through an open pipe at `src/storage/data_recovery/tests/m06_t14.rs:123`.

6. **Open - blocking acceptance gap: signal restoration races terminal-mode activation.** `src/storage/data_recovery/recovery_password.rs:340` publishes ACTIVE_PROMPT and releases its mutex before `:348` starts the mode-changing stty subprocess. A termination signal can make `restore_after_signal` (`:456`) restore the saved settings while that subprocess is pending; the subprocess can subsequently apply `-echo -icanon -isig`, including after its parent exits. The terminal is then left changed despite the restoration succeeding. Required fix: serialise activation, including completion of the mode-changing child, with signal restoration and termination. Add a deterministic activation-race regression. Normal Ctrl-C, post-activation termination and restoration-error handling are repaired; the current SIGTERM test waits for the prompt (`tests/m06_t14.rs:411`) and therefore misses this window.

The public-interface regressions for findings 1, 2, 3, 5 and ordinary cancellation would fail without their fixes. This is a reasoned assessment, not an executed old-code run. The seam tests cannot compile unchanged at 07c87b9. Their privacy and restoration assertions distinguish the repaired behaviour, but the ancestor test does not constitute an executed reproduction of the original canonicalise-to-open race. The notes disclose that limitation as the acceptance block permits.

No apparent copied or adapted implementation or new third-party attribution marker was identified. Existing tests were not weakened.

For the backlog: scheduled producer validation remains M06-T17; owner-only schedule destinations need the corresponding App folder change. Unchanged-code findings were not reopened.

Verdict: changes-required.
