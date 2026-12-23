## RESULT REV-CX-M03-T16
status: done
summary: verdict: changes-required
  reviewed: 761dc26
  Independent Codex review of Opus risk:high work completed.
  Four blocking findings remain at efd3c48.
  Report supplied below because the sandbox prohibits writing findings.md.
changes: none
verification: read-only git diff/show inspection completed; git diff --check passed; frozen worktree clean at 761dc26; no builds or tests run
risks: zero-session failure window; persistent position ownership errors; negotiated profile bypass
questions_for_g: none
### Findings

Paths below are relative to the Hub repository; line numbers refer to 761dc26.

1. **Blocking: negotiated 1.4 publication bypasses the seam.** `src/import/source_db/importer.rs:1300` returns the unchanged `physical_stage` after publishing the planned legacy successor. `hub-sync-v1@1.4.0` reads the separate PhysicalV3 admission, whose publisher consumes the raw source stage without these decisions or kept Hub rows. Consequently its clients receive source-only history inconsistent with the seam; another sync does not repair it. **Fix:** apply the same seam to the PhysicalV3 target before publication, including surviving Hub rows; refuse that route while it remains unplanned. **Test:** negotiate 1.4 for fresh and existing clients after a window and verify the winning sessions and children through the actual served packs. **Still open at efd3c48.**

2. **Blocking: previously packed positions are never reconciled against changed seam decisions.** `src/import/source_db/importer.rs:2486` processes source-changed rows, while `:2496` restates only drives. An unchanged position retains its deleted source drive as parent when that drive becomes skipped. At `:2646`, skipping a formerly packed position also emits no tombstone, leaving an obsolete covered position on clients. Persisting the raw source digest prevents later replay from repairing either case. **Fix:** emit position remaps and tombstones whenever their planned published representation changes, independently of raw source changes. **Test:** pre-pack positions, change their parent’s seam outcome or correct their timestamp into coverage, then verify fresh/existing clients and an unchanged replay. **Still open at efd3c48.**

3. **Blocking: source tombstones override a drive retained by the seam.** `src/import/source_db/importer.rs:2553` appends source-deletion tombstones without consulting the plan. If the source deletes an imported drive that still owns Hub-range positions, the store’s stale rule keeps that drive, but the pack deletes it from clients. Subsequent unchanged imports do not restore it. **Fix:** suppress drive tombstones for sessions retained by the seam and ensure their surviving representation remains deliverable. **Test:** delete a previously imported drive while retaining its Hub child; compare client and store drives after publication and replay. **Still open at efd3c48.**

4. **Blocking: an unsuccessful import can leave its replacement session permanently absent from sync.** `src/import/source_db/importer/seam_ahead.rs:68` commits the tombstone head before the replacement pack is written at `:201`. A pack-write failure, crash or finalisation refusal leaves that head published; generation cleanup does not restore the removed session. Ordinary subsequent sync cannot heal it without another successful import. **Fix:** stage the seam mutations and replacement packs, then expose their lineage together in the final publication transaction; failed work must not leave independently publishable deletions. **Test:** inject a replacement-pack write failure after seam application and verify that the next client sync retains the previous complete session. **Still open at efd3c48.** M03-T05 closes the capacity-refusal variant, but not these later failures.

The author’s zero-session interval is acceptable on the successful path because subsequent sync reaches the replacement. Its failure variant is finding 4. The already-packed position retaining its old parent is a persistent correctness fault, finding 2. These legacy-lineage assessments do not establish negotiated 1.4 correctness, which is separately blocked by finding 1.

Rule 1: no suspicious copying, adaptation or foreign attribution markers found in the scoped additions. TeslaMate source was not opened.
