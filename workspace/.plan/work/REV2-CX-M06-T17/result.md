## RESULT REV2-CX-M06-T17
status: done
summary: verdict: changes-required
reviewed: 4547b4a
New blocking CR-8 permits backups whose password the shipped recovery commands cannot reproduce.
changes: .plan/work/REV2-CX-M06-T17/findings.md; .plan/work/REV2-CX-M06-T17/progress.md
verification: PASS frozen git show/git grep inspection, git diff --check and report read-back; no builds or tests
risks: Supplied guest executable evidence is not bound to the repaired source.
questions_for_g: none

### Findings

- CR-1: signing implementation fixed; required cross-build proof remains incomplete.
- CR-2 to CR-7: original defects fixed in source, with evidence limits recorded.
- CR-8, blocking: `src/runtime/backup_schedule/keychain.rs:84` accepts a 1,024-byte password ending in LF. Recovery requires an extra framing byte but refuses bodies over 1,024 bytes at `src/storage/data_recovery/recovery_password.rs:154`.
- Full dispositions, signing assessment and path:line evidence: `.plan/work/REV2-CX-M06-T17/findings.md`.
