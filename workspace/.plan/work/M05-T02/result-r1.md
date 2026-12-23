## RESULT M05-T02
status: done
summary: Five dirty-side sheets are written in `$TESLATLAS_LAB/v7/independence/cleanroom/sheets/` (b, d, e, 11, 13), plus INDEX.md. The checker finds 0 shared runs of 8 or more code tokens and 0 fence-word hits outside Kept names on every sheet. Areas 11 and 13 were drafted by Sonnet subagents under the same rules and checker, then reviewed and corrected here: three private helper names were removed from 11 and one list was reworded in 13. Method, counts and per-area hub file lists are in `.plan/work/M05-T02/evidence.md`; hub contradictions are in `notes.md`.
changes: lab `sheets/b-cli-config.md`, `d-rust-residue.md`, `e-stored-names.md`, `11-latest-position.md`, `13-sync-pack.md`, `INDEX.md`; workspace `.plan/work/M05-T02/sheetcheck.py`, `make_evidence.py`, `areas.json`, `sheet-conventions.md`, `evidence.md`, `notes.md`. No git writes, no builds.
verification: `python3 -I -B make_evidence.py` (runs sheetcheck on all five, TOTAL 0, exit 0) pass; fence scan of INDEX.md 0 hits pass; `test -n "$(ls .../sheets/)"` and `test -s .../sheets/INDEX.md` pass; code-syntax grep on the sheets (code fences, arrows, fn, SELECT, generics) 0 hits pass.
risks: Two sheets come from subagent drafts I reviewed by sections, not line by line; M05-T06's comparison review is the backstop. The rename and migration rules in sheet (e) and the alias behaviour in sheet (b) are my design choices within the current contract (proposed neutral names, a refusal when both names exist, rollback by recovery bundle). The checker only proves no copied token runs, not that the sheets are complete.
questions_for_g: none
### Findings
- Sheets, sha256 and shared runs:
  - d-rust-residue.md 922e379aec0d0f36c13a1ceb1866695c570961714674bf317cca02b2fae3938b, 0 runs
  - 11-latest-position.md ccab4200b587bd7893be0420c8f403fbaff9eb4068732634b34a78c13f7d53a7, 0 runs
  - b-cli-config.md 8d44b7e27bbfeeb4bd7f68bb442126984080235a03689be6d403631b77bb59a8, 0 runs
  - e-stored-names.md 431fbed3941c749cc65cbbe060dc7584ceaf855a2a1fbc565cecf2f62f05dbcd, 0 runs
  - 13-sync-pack.md 8e7155cea7178ccf7fd181358d4b29435fb9e5b406a87814fb9284a8c4de6518, 0 runs
- Recommended M05-T03 order: d, then 11, then b (done through M05-T05; it enables the alias class that e needs), then e (after C10 is admitted and the macOS suite is unheld), then 13. All overlapping M02 to M07 tasks are todo.
- Where the hub contradicts the gap list:
  - (b) The former schema flag is already a hidden alias with a warning, which the gap list omits.
  - (b) M05-T05's file list misses `scripts/name-policy/milestones.json`. The `deprecated-alias` class is not enabled, and expiry G2-9 requires that class, so the change counts as policy growth.
  - (b) Hub test `unknown_subcommand_names_source_check` asserts the former verb is refused, so the alias breaks it.
  - (d) The parity report has no production caller, so no install holds a stored copy. The fake vehicle API file is owner-protected as a whole until G2-5, so its comment edit needs owner consent.
  - (e) `examples/interop_fixture.rs:198` also names the key file. No Rust code reads the macOS handover marker.
  - 11 The schema is now a single floor at version 78, so pre-floor stores holding the former position literal are refused, not migrated. The C11-interface paths, names and summary signature are out of date. All five C11-SR3 findings target the redesign and do not apply to the current contract; the sheet records a carry-over constraint for each.
  - 13 The hub SQL copy is not byte-identical to the protocol file: it has two extra comment lines, one of which names the source. The real 1.4.0 writer, `IMP/physical_delta_pack.rs`, is not in the gap list. The dashboard-named column is `global_settings.grafana_url`; the published 1.4.0 contract is frozen, so the sheet keeps that column name.
