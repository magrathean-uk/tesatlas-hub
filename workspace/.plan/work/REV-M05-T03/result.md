# M05-T06 per-area comparison reviews (record of rows)

| Area | Snapshot (tree sha256) | Opus lens | Codex lens | Findings | Upstream copies | Outcome |
|---|---|---|---|---|---|---|
| 12 charger type | `ind-12/round-1` eacd55f1ba8de2f8d6aa8f9ded5c6b940c528090786e969a8dc184189a96edcf | approve (REV-M05-T03-12-O) | approve (REV-M05-T03-12-X, comparison: no DERIVED or VERBATIM) | `.plan/work/REV-M05-T03-12-O/findings.md`, `.plan/work/REV-M05-T03-12-X/findings.md` (preserved from its RESULT; read-only sandbox) | made 10 Nov 00:5x UTC in the coordinator scratch, deleted 10 Nov 01:01 UTC | accepted for admission at M05-T04, after M01-T07 |

Non-blocking carry-over for area 12 (Opus risk T-1): `direct.rs:2120` hands each sample to the new helper, and only the ignored PostgreSQL corpus test covers it. Add a non-ignored test that asserts kind, type and peak on a direct-import charge. Owner: the admission task M05-T04 or a later area 12 test task.
