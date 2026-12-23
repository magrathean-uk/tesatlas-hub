## RESULT PREP-M01-T04
status: done
summary: Every file of both V2 deltas applies to the round-1 V1 snapshot with 0 textual conflicts; the only API conflicts are 2 stale-premise seams in V2a (vault bridge and sign-in functions now landed in V1), fixed by comment updates.
None of the 68 checklist V2 test names exists in either mirror, so M01-T04's acceptance cannot be met by the re-base; the analysis recommends confirming the bindings and adding a V2 completion task.
Phase 2: `phase2-build.py` and `phase2-config.json` (old mirrors moved to `part-V2/vX/carry-mirror`, pristines at `part-V2/vX/rebase-pristine`); dry run into TMPDIR passed. Writer brief written for Codex sol high through the shim.
changes: .plan/work/PREP-M01-T04/{analysis.md, phase2-build.py, phase2-config.json, delta-map.json, filemap.json, merge3.json, tools/filemap.py, tools/merge3.py, tools/deltamap.py}; .plan/work/briefs/M01-T04.md
verification: tools/filemap.py pass; tools/merge3.py pass (5 merges, 0 conflicts); tools/deltamap.py pass (11 files pinned); phase2-build.py dry run into $TMPDIR pass (mirror and pristine differ in exactly 7 and 4 files); fence-scan.py on dry mirrors pass (identity hits only, 7 and 4; 0 path, symlink or content), pristines 0 hits; regex fence check of the brief's 50 command and path strings pass (0 hits)
risks: (1) M01-T04 acceptance needs the 68 frozen V2 tests, which do not exist; without a binding decision and a V2 completion task, part-check V2 fails and M01-T06 would admit an unfinished V2. (2) The writer must be dispatched with cwd and -C in the m2v2a mirror; an in-place dispatch makes every exec record a workspace-path hit, and V2 has no ruling for it. (3) The V1 base is provisional (M01-T03 running); phase 2 stops on any hash mismatch and the analysis tools re-run via V1_SNAPSHOT_HUB.
questions_for_g: none
### Findings
| Mirror | Delta files | Clean | Textual conflict | API conflict |
|---|---|---|---|---|
| m2v2a | 7 (3 added, 4 modified) | 5 | 0 | 2 (REB-API-01 dispatch.rs `run` refusal comments, new lines 247-271; REB-API-02 credential_sign_in_tests.rs premise) |
| m2v2b | 4 (3 added, 1 modified) | 4 | 0 | 0 |
Writable roots (PLAN_CODEX_EXTRA_WRITABLE, 7): /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2a:/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2v2b:/Volumes/4TB/machine/cache/builds:/Users/owner/dev/machine/toolchains/rust/cargo:/Volumes/4TB/dev/lab/teslatlas-v7/locks:/Volumes/4TB/dev/lab/teslatlas-v7/tmp:/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/rebase
Writer focused tests: m2v2a bin 8, zeroise 2, custody 3, V1 43, C5 4; m2v2b r78 18, doc 4; the checklist's 4 frozen selections are run and recorded (0 expected, PENDING L08/B04).
