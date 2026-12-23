## RESULT REV2-CX-M04-T05
status: done
summary:
verdict: changes-required
reviewed: b8e132e
Finding 1 remains blocking; findings 2 and 3 are fixed.
changes: .plan/work/REV2-CX-M04-T05/findings.md, .plan/work/REV2-CX-M04-T05/progress.md
verification: PASS frozen-source inspection, git diff --check, report read-back; no builds or tests run
risks: Credential startup can begin later transactions after window expiry.
questions_for_g: none

### Findings
1. Not fixed: delayed keyring sync failure reaches an unfenced diagnostic transaction (`src/auth/credential_vault.rs:405`, `src/storage/db/credential_pairs.rs:2259`).
2. Fixed: snapshot publication uses identities committed within the tick (`src/collection/collector/tick.rs:1071`).
3. Fixed: all three publishers handle post-install writer errors through guarded cleanup (`src/collection/collector/projection.rs:1107`).
4. No new blocking regression identified. Full evidence: `.plan/work/REV2-CX-M04-T05/findings.md`.
