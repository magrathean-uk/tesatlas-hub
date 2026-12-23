## RESULT REV-CX-M08-T12B
status: done
summary: verdict: changes-required
  reviewed: 208e9f0d
  Two blocking defects. Finding 4 fixed; finding 5 remains incomplete.
changes: .plan/work/REV-CX-M08-T12B/{findings,evidence,progress}.md
verification: Read-only Git inspection completed; 85 preserved-literal samples and legal-lock/profile/fixture comparisons pass. No builds or tests run.
risks: Source inspection only; full-suite rerun not adjudicated.
questions_for_g: none

### Findings

- B1: `src/auth/credential_recovery.rs:57` renames the persisted marker and AES-GCM associated data. Existing credential-recovery exports fail decoding at `:518-534`.
- B2: `macos/TesatlasHubApp/TesatlasHubApp/HubDataRemoval.swift:22` renames the deletion guard’s marker. Old recovery exports become ordinary admitted files and can be unlinked at `:906-910`.
- Finding 4: lifetime dual locks close the gap, `src/collection/window/claim.rs:72-101`.
- Finding 5: the no-prompt attributes precheck still leads to a prompt-capable value-reading child, `src/platform/name_migration/keychain.rs:239-243`. Retains its earlier non-blocking classification.
- Full findings and three notes: `.plan/work/REV-CX-M08-T12B/findings.md`. Retained-name inventory and comparisons: `.plan/work/REV-CX-M08-T12B/evidence.md`.
