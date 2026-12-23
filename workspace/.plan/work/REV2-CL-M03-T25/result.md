## RESULT REV2-CL-M03-T25
status: done
summary: verdict: approve
reviewed: 6f0ba898
B1, S1, S2, S3 and S4 are all fixed at 6f0ba898. The repair adds no blocking defect. The writer is right that the native counts (31 and 83 broken rows, 31 and 83 detached positions, none held) stay the same.
The full findings are in .plan/work/REV2-CL-M03-T25/findings.md in the workspace.
changes: .plan/work/REV2-CL-M03-T25/findings.md (workspace), hub .plan/work/REV2-CL-M03-T25/progress.md
verification: none (review only, by reading with git diff, show and grep)
risks: staged import has no non-test caller, so the S1 test does not run a production path; the direct upgrade is correct only by reading (N1). The staged path finds the held drive from the stage rows, not from the session it hands over; this can lose positions, but only in a test helper (N2). If the source gets a second open drive after a handover, the handed-over positions come out in two forms; this was already true before the repair (N4)
questions_for_g: none
### Findings
- B1 fixed. The handed-over drive is chosen the same way as in the reader: the car's only drive with no end (projection.rs:1021, reader/open_session.rs:67). Its positions are not detached in the direct path (direct.rs:1239, 2010-2014), the staged path (fragments.rs:578, 598-604) or the projection (projection.rs:1531). The direct parity check now counts them as held by the open session (direct.rs:1790-1796). The test at importer/import_seam_pack_tests.rs:1654 runs the import, a real lifecycle close and a second import, and asserts one form per position id in the published packs and in the store.
- S1 fixed to the ruling. The staged test (importer/tests.rs:2691) follows a base that omitted the broken rows' positions and gets exactly one successor holding just those two rows; the base is untouched. The fingerprint versioning from e9c884ae is removed: importer.rs:2426 hashes exactly what it did before the broken-drive change.
- S2 fixed. Broken rows are counted by shape alone: no end, no distance, one position (projection.rs:976-1018). This includes a terminal row, rows tied on start time and the whole run at the end (projection/tests.rs:1062). The report field names say what they count (migration.rs:227, 278, 350).
- S3 fixed. Each of the three tests can now fail for its named fault (projection/tests.rs:1043 and 1089, direct/tests.rs:1107-1109).
- S4 fixed. Every position is checked as it is written, and the detached total is checked in all three paths (direct.rs:2061, fragments.rs:624, projection.rs:1549). The test at fragments/tests.rs:1464 breaks it on purpose and gets the accounting error.
- S4 walk-through:
  - A drive in progress with many positions is held, never detached, so the check does not trip.
  - No completed drive is skipped for any other reason: a missing end is the only skip; anything else is an error.
  - A car with no drives and a source with two cars both pass.
  - The check cannot be bypassed: a completed drive missing from the projection fails row by row. The legacy bridge skips such rows rather than detaching them, as it did before.
- Native counts: in the receipts all 31 and 83 unclosed rows already matched the old, stricter shape and none was terminal, so the new count is the same. With several open drives none is handed over, so detached stays 31 and 83.
- Notes:
  - N1: the staged path has no production caller.
  - N2: the staged path should take the held drive from the open session it hands over, or check that the two agree.
  - N3: the held count is not checked against the open session's positions, and the B1 test's second import publishes no packs.
  - N4: besides the two-forms case, a position that points at another car's drive now fails the import.
  - N5: rustfmt was not applied to the changed files.
