---
id: M05
name: independence
weight: 5
status: planned
---
# M05 independence
> **Historical milestone.** The status columns are out of date. The last check of what was finished is the [open list](../work/PLAN-AUDIT/open.md): its section 3 names tasks that are merged but still read "todo" or "unmerged" here. The [reconciliation of 15 December](../release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) decides what is kept and what is held, and the [plan](../master-plan.md) sets the work. Raw logs were not kept. Some cited receipts, designs and reviews are private. Where a cited file is missing, the commit, the counts and the task's `result.md` are the record. A new check cites a short committed receipt with its command, commit and counts, not a log.

The Hub is the owner's own work (DEC-070 rule 1): no TeslaMate source code is copied, translated or adapted, and the source-project name is gone, except the allow-listed exceptions in ARCHITECTURE.md Conventions (importer read SQL, frozen formats, the deprecated aliases, one approved compatibility sentence).

## Goal
G2-10 is closed under DEC-070: every audit area maps to own code, a landed rewrite or a rule-1 exclusion; an other-vendor own-code check finds no copied code or attribution marker; old CLI verbs and config keys work as allow-listed deprecated aliases for one release; layout, provenance, strict naming and own-code markers pass after the last M05 change.

## Definition of Done
- [x] Name policy passes in strict mode (repo hub): `python3 scripts/verify-name-policy.py --strict` (evidence: .plan/work/PLAN-v2/evidence.md:7)
- [ ] Review: every audit area maps to own code (an accepted rewrite or an own-code check pass), a rewrite landed in hub, or a DEC-070 rule-1 exclusion (`.plan/work/M05-T01/gap-list.md`, DEC-070 column)
- [ ] Review: an other-vendor own-code check at a frozen hub commit finds no TeslaMate code copied, translated or adapted and no attribution marker in the open, residue and excluded areas; flagged items are rewritten and re-checked (`.plan/work/REV-M05-OWN/result.md`)
- [x] Old CLI verbs and config keys still work as hidden, allow-listed deprecated aliases (repo hub): `cargo test --locked --lib deprecated_alias` (evidence: batch 4 on hub `main` 5e9eef4; M02-INT3 ran each suite once, umask 022: library 3359 passed and 0 failed, binary 129 plus the 1 test-side fix re-run, cli_admission 8, delivery_restart 8, AppKit 747 of 747; `.plan/work/M02-INT3/logs/`)
- [ ] Layout, provenance, strict naming and own-code markers pass after the last M05 change (repo hub): `python3 scripts/verify-repository-layout.py && python3 scripts/verify-provenance.py && python3 scripts/verify-name-policy.py --strict && python3 scripts/verify-own-code.py`
- [ ] Review: legal and checksum-lock changes are proposed to G and applied only on G's instruction (`.plan/work/M05-T07/proposal.md`)

## Tasks
| id | title | owner | size | tags | status |
|---|---|---|---|---|---|
| M05-T01 | Map the independence audit to accepted rewrites and list the gaps | luna | M | size:M | done |
| M05-T02 | Write the dirty-side interface sheet per open area | sol | M | size:M | done |
| M05-T03 | Own-code check of areas 8, 11, 13, (d), (e) and the rule-1 exclusions at a frozen hub commit | claude-5 | M | size:M | todo |
| M05-T04 | Admit area 12 and add its carry-over test, then the final residue sweep | claude-4 | M | size:M, cross-cutting | active |
| M05-T05 | Keep old CLI verbs and config keys as allow-listed deprecated aliases | codex | M | size:M | done |
| M05-T06 | Comparison review per rewritten area (dropped by DEC-071) | sol | M | size:M | dropped |
| M05-T07 | Propose the legal and checksum-lock changes to G | terra | S | size:S | done |
| M05-T08 | Write sheet addenda for the comparison findings (C3 and row 12) | sol | S | size:S | done |

## Acceptance criteria
### M05-T01 Map the independence audit to accepted rewrites and list the gaps
- Every audit area has a row: accepted rewrite (receipt path and hub sha), open (with its hub paths), or proposed exclusion; terra spot-checks the list before it drives T02.
- Read-only on the lab and hub.
- repo: workspace
- verify: `test -s .plan/work/M05-T01/gap-list.md`
- files: `.plan/work/M05-T01/**`

### M05-T02 Write the dirty-side interface sheet per open area
- Dirty-side context only: reads the current hub area and the audit; writes one sheet per area (behaviour, inputs, outputs, error cases, equivalence test list) that quotes no code; the sheet passes the fence audit before any clean writer sees it.
- This context never writes clean-side code and never briefs a clean writer beyond handing over the sheet path.
- repo: workspace
- verify: `test -n "$(ls "$TESLATLAS_LAB/v7/independence/cleanroom/sheets/")"`
- files: `$TESLATLAS_LAB/v7/independence/cleanroom/sheets/**`

### M05-T03 Own-code check of areas 8, 11, 13, (d), (e) and the rule-1 exclusions at a frozen hub commit
- Read-only, Opus 5.5 high. Areas 9, 10, 12 (projection) and 14 become exclusions recorded by a DEC under DEC-070 rule 1 (schema, read SQL, documented deployment facts), subject to the check of their Rust. Areas 11 and 13: check, and a rewrite in a hub worktree only if flagged (the area 13 pack column name stays until a later contract revision, because hub-sync-v1@1.4.0 is frozen for App v7). Area 8 closes through M01 and M02-T02 and is re-checked inside the M01-T07 lens. Runs now on 4f98f22 for 11, 13, (d) and the exclusions. Flagged rewrites get the normal other-vendor review.
- After this check passes at the beta commit, apply DEC-158 (the changelog line, G's "Legal: yes") and re-run provenance.
- repo: workspace
- verify: `test -s .plan/work/REV-M05-OWN/result.md`
- files: `.plan/work/REV-M05-OWN/**`

### M05-T04 Admit area 12 and add its carry-over test, then the final residue sweep
- Part 1: the area 12 charger type files (`ind-12/round-1`, 6 files) are admitted on the M01 stack by M01-T06 as its own commit under the base-hash guard. Part 2: a non-ignored direct-import charge test beside `src/import/source_db/direct.rs` asserting kind, type and peak, plus the final residue sweep after M06-T02. Residue (d) and (e) is otherwise fixed inside the tasks that own the files (M01-T13: `legacy_owner_credentials`; M02-T02: `source_db/direct/tests.rs`, `credentials.rs`; M06-T02: `credential_recovery.rs`; M03-T04: `parity.rs`), each with name policy strict in its verify.
- repo: hub
- verify: `python3 scripts/verify-repository-layout.py && python3 scripts/verify-provenance.py && python3 scripts/verify-name-policy.py --strict && cargo check --locked`
- files: the new test module beside `src/import/source_db/direct.rs`, the residue files named in `.plan/work/M05-T01/gap-list.md`, plus `provenance-manifest.json`

### M05-T05 Keep old CLI verbs and config keys as allow-listed deprecated aliases
- Each renamed CLI verb and config key is accepted with a deprecation warning, hidden from help; each alias that carries the old name has an entry in `scripts/name-policy/allow.json` with a dated row; test `deprecated_alias` covers each one; removal is a BACKLOG item for the next release.
- Runs after M02-T02 merges and before M02-T10; serial with M06-T03 (shared CLI files).
- repo: hub
- verify: `cargo test --locked --lib deprecated_alias && python3 scripts/verify-name-policy.py --strict`
- files: `src/application/main/cli.rs`, `src/application/main/dispatch.rs`, `src/runtime/legacy_names.rs`, `scripts/name-policy/allow.json`, `scripts/name-policy/milestones.json`, `src/runtime/config.rs`, `src/runtime/config/tests/n1.rs`, `docs/guides/cli.md`, `docs/guides/configuration.md`, and the test that asserts refusal of the former verb (DEC-032, DEC-034)

### M05-T06 Comparison review per rewritten area
- Dropped by DEC-071: flagged rewrites get the normal other-vendor review.
- repo: workspace
- verify: `test -s .plan/work/REV-M05-OWN/result.md`
- files: `.plan/work/REV-M05-OWN/**`

### M05-T07 Propose the legal and checksum-lock changes to G
- Lists the notice, legal-file and `docs/legal/owner-controlled-files.sha256` changes the rewrite implies, as exact diffs for G; applies them only on G's instruction and then re-runs provenance.
- repo: workspace
- verify: `test -s .plan/work/M05-T07/proposal.md`
- files: `.plan/work/M05-T07/**`

### M05-T08 Write sheet addenda for the comparison findings (C3 and row 12)
- Two dirty-side sheets under `LAB/v7/independence/cleanroom/sheets/`, `5-c3-items.md` and `12-charger-type.md`, in the M05-T02 format (behaviour, inputs and outputs, errors, persisted state, hub paths, overlap, equivalence tests). They cover DEC-047 items C3-T1, C3-12, R12-1 (with the C2 replacement, the R12-2 fallbacks and caller ordering) and R12-3. They pass both no-code checkers (`.plan/work/M05-T02/sheetcheck.py` and `.plan/work/CHK-M05-T02/nocode_check.py`), with 0 real hits after triage. `INDEX.md` gains their rows and hashes.
- repo: workspace
- verify: `test -s /Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/5-c3-items.md && test -s /Volumes/4TB/dev/lab/teslatlas-v7/v7/independence/cleanroom/sheets/12-charger-type.md`
- files: `LAB/v7/independence/cleanroom/sheets/**`, `.plan/work/M05-T08/**`

