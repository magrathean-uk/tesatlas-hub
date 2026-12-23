## RESULT REV2-CX-M08-T12B
status: done
summary:
verdict: changes-required
reviewed: 9447623d
B1, B2 and N2 are fixed. The ruled unlock-state check remains unimplemented.
No remaining defect meeting the supplied blocking-harm threshold was established.
changes: .plan/work/REV2-CX-M08-T12B/findings.md, evidence.md, progress.md
verification: PASS static Git-object byte comparisons, digest checks and worklist regeneration; no builds, tests, network or Keychain access
risks: Attributes lookup does not establish an unlocked keychain; five non-blocking notes recorded
questions_for_g: none

### Findings

- `src/platform/name_migration/keychain.rs:285` repeats an attributes-only lookup instead of checking lock state. This fails the explicit ruling.
- Late children are abandoned without an explicit kill or signal. Unavailable reads preserve anchors.
- No new deletion escape or recovery-export bypass was found.
- All table values classed `bytes` match main. Named migration carriers exist.
- Sweep misclassifications cover GPX creator text, stored pairing labels, outbound User-Agent tokens and the installed executable-identity environment key.
- Full evidence and path:line references: `.plan/work/REV2-CX-M08-T12B/findings.md`.
