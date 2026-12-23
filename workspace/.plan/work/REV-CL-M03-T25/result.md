## RESULT REV-CL-M03-T25
status: done
summary: verdict: changes-required
reviewed: 03489619
One blocking defect: if the source has exactly one unclosed drive, its positions are now published twice, once detached by the import and once attached by the Hub when it closes that drive.
The owner's sources cannot show this, because with 31 or 83 unclosed rows no drive is handed over. Other users' sources will.
The upgrade causes no full re-publication: only the next import publishes one small delta with the recovered positions.
changes: .plan/work/REV-CL-M03-T25/findings.md (workspace plan folder), hub .plan/work/REV-CL-M03-T25/progress.md
verification: none (read-only review; no builds, tests, git writes, database or network)
risks: The blocking defect is traced only in Hub code. What the phone ends up with depends on the order it applies the two forms, and no test covers it.
questions_for_g: none
### Findings
B1 (blocking), src/import/source_db/direct.rs:2014-2032, fragments.rs:979-1010, projection.rs:1217-1226:
- The import now detaches the positions of every unprojected drive, including the one open drive it hands over (reader/open_session.rs:67).
- That open drive's positions are also seeded into the Hub's open rows (transaction_helpers.rs:317-328).
- When the Hub closes the drive, it writes the same source position ids attached to it and publishes them (geofences_and_terrain.rs:464-488, :766).
- Result: two published forms per position id. Before this change, the import left them out.
- Fix: keep the handed-over drive's positions out of detachment and count them in parity. Add a test that imports, lets the Hub close the drive, then imports again.

S1, src/import/source_db/importer.rs:2101, 2427-2429: the upgrade fix e9c884ae only changes `publish_history`, which nothing in production calls. The production direct and staged upgrade (importer.rs:1215, 1755) is right by reading, but no test covers it.

S2, projection.rs:975-1022: `brokenDrives` counts only confirmed rows. It leaves out a broken row that is the car's last, rows tied on start time, and the last row of a broken run at the end. So the report undercounts what the source holds. Report the candidates as well, or rename the field.

S3, tests that cannot fail for their named fault:
- The policy test still passes if the end-date check at projection.rs:990 is removed, because its completed drive is the latest one.
- No fixture has a second car, so dropping the car filter passes every test.
- The native test's `detached >= broken` check is weak.

S4, direct.rs:1776-1793: nothing checks the detached-position count against positions under skipped drives. No loss can hide today, but a regression that detaches a completed drive's positions would pass silently.

N1, the upgrade:
- Next start: nothing (migration.rs only adds report fields).
- Next hand-back: nothing, because the physical head comes from the raw stage digest (physical_publication.rs:177).
- Next import: one successor delta of 31 or 83 positions for the owner, no full re-publication. A full rebuild only happens in the existing capacity fallback.

N2, idempotence and the predicate:
- Importing the same source twice is skipped. A broken row later closed or removed gives no duplicate and no orphan.
- The predicate only feeds the counter, so it cannot misattribute data. All five cases you listed follow the code; only the two-car case is untested.

N3, the source and the proposal:
- No source writes, no new SQL, and nothing appears taken from TeslaMate's source code.
- repair-proposal.md: the riskiest step is joining a run to the following drive and widening its bounds before a gap limit is set. A fragment from a parked stretch would stretch the next drive back across the parked time.
