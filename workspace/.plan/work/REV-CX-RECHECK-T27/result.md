## RESULT REV-CX-RECHECK-T27
status: done
summary: Re-checked all eight original findings. Five closed, three remain open and three new P2 defects were identified.
reviewed: d27339a7
verdict: changes required
changes: `.plan/work/REV-CX-RECHECK-T27/findings.md`, `.plan/work/REV-CX-RECHECK-T27/progress.md`
verification: Frozen branch SHA, `git diff --check 2e711060..d27339a7` and report format passed. Static review only.
risks: none beyond the findings
questions_for_g: none

### Findings

- **P1 OPEN** - Pack-only repairs now activate, but Hub readers see the widened drive while its positions page and GPX track omit the samples reparented in the 1.4 head. The test explicitly expects no sample rows. `src/storage/db/drive_repair/apply.rs:632`, `src/storage/db.rs:124`, `src/geo/gpx.rs:54`.
- **P2 OPEN** - The battery test pins that case. A timestamp change within the same millisecond still leaves an active repair whose physical pre-row check withholds the head. `src/import/broken_drive_repair.rs:59`, `src/import/source_db/importer/physical_route.rs:566`.
- **P2 CLOSED** - Supersession preserves the exact source correction in the pinning test. `src/storage/db/drive_repair/apply.rs:314`.
- **P2 CLOSED** - Undo restores the drive and samples after the geofence relabel in the pinning test. `src/storage/db/drive_repair/apply.rs:217`.
- **P2 OPEN** - A failed retry preserves the field but can overwrite a held head’s original pre-rows. The test retries with identical pre-rows. `src/storage/db/drive_repair/apply.rs:622`.
- **P2 CLOSED** - Byte-identical republication preserves the frozen head’s provenance and serves under the new layer. `src/storage/db/drive_repair/head_layer.rs:391`.
- **P2 CLOSED** - The startup handback test verifies compensation and restoration of the prior served head after publication is withheld. `src/import/source_db/importer/physical_kept.rs:556`.
- **P2 CLOSED** - The resumed batch is cancelled when import supersedes every component. `src/storage/db/drive_repair/apply.rs:715`.
- **New P2** - Explicit protection on a pack-only destination sample after the first sample is missed during planning and after activation. `src/storage/db/drive_repair.rs:440`, `src/storage/db/drive_repair.rs:800`.
- **New P2** - Import-time geofence relabelling can cause compensation to overwrite a source-corrected drive with its shorter pre-repair version. `src/storage/db/import_finalization/delta_successors.rs:291`, `src/storage/db/drive_repair/apply.rs:314`.
- **New P2** - Previously stored candidate indexes fail to decode after upgrade, blocking repair planning until a fresh import. `src/import/broken_drive_repair.rs:54`, `src/storage/db/drive_repair.rs:268`.

The author accepted all original findings. Full evidence and test assessments are in `.plan/work/REV-CX-RECHECK-T27/findings.md`.
