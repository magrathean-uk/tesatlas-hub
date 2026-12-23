## RESULT REV-CX-M08-T12A
status: done
summary: verdict: changes-required
  reviewed: a58ae00
  Three blocking findings, five should-fix findings and one note.
changes: .plan/work/REV-CX-M08-T12A/findings.md, .plan/work/REV-CX-M08-T12A/progress.md
verification: Frozen git diff/show/grep inspection and artefact read-back pass; no builds or tests run.
risks: Runtime and Keychain behaviour assessed from source only.
questions_for_g: none
### Findings
1. blocking: Escaped or multiline TOML paths can leave the moved Hub unable to start.
2. blocking: Failed rollback deletes the saved service restart intent.
3. blocking: A stopped old installation disables an already working current installation.
4. should-fix: Window-claim deferrals are ignored.
5. should-fix: Anchor migration adds unbounded, prompt-capable Keychain operations.
6. should-fix: Preferences retirement lacks durable value verification.
7. should-fix: CORS preflight accepts only one header spelling.
8. should-fix: Part A already changes behaviour before the swap.
9. note: Crypto bytes remain unchanged; part B still needs the remaining protections.

Full scenarios, path:line evidence, smallest fixes and migration coverage: .plan/work/REV-CX-M08-T12A/findings.md
