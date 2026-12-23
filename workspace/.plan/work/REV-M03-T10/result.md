## RESULT REV-M03-T10
status: done
summary: verdict: changes-required
reviewed: f73f835 (hub repo). This is a same-vendor review on another account: the authors were Opus on claude-3 (M03-T04) and Opus on claude-1 (M03-T10), and the reviewer is Opus on claude-5 in a fresh context. The other-family review M03-T06 still follows after 14 November. 7 findings are blocking and 5 are not. The worst: a replay deletes Hub drives whose ids were translated; a Hub drive that started before its window opened is stored twice; a restore loses the cutoff; packs keep source ids while Hub rows already sync under Hub ids. Full detail is in .plan/work/REV-M03-T10/findings.md.
changes: .plan/work/REV-M03-T10/findings.md, .plan/work/REV-M03-T10/progress.md
verification: none (read-only review; git show and git grep on the frozen commit only)
risks: Fixes 4 to 7 need files outside the T10 list (importer.rs, geofences_and_terrain.rs, collector/projection.rs). Fix 3 may need a schema change, which must be reported to G first.
questions_for_g: Backups and restores never carry the window directory, so a restored Hub loses the import cutoff (finding 3). Should the handback intervals live in the store or in the backup (a schema change), or should publication be refused after a restore until windows are re-recorded?
### Findings
1. BLOCKING src/storage/db/transaction_helpers.rs:453-479,530-544: a non-translated Hub row X outside coverage, whose source X was translated, is classed as the import's on the next publication and deleted as stale, with no tombstone. The renamed projection_state test scenario does exactly this on a second publication. Fix: if 2^50+X is stored, row X is the Hub's; only delete rows the import provably wrote; add a replay step to that test.
2. BLOCKING transaction_helpers.rs:489: only Hub rows that start inside coverage are weighed. A drive the Hub inherited from an open import session starts before the window, so it is stored twice, and later deleted by finding 1. Fix: weigh every Hub row whose span touches coverage.
3. BLOCKING src/collection/window/state.rs:7-8: restores drop the window ledger, so coverage is empty and Hub drives are lost or duplicated. Fix: keep the cutoff durable (schema change: report first), or refuse publication when Hub rows exist but no handback does.
4. BLOCKING (risk 2b, a defect now): Hub drives and charges already sync under Hub ids (geofences_and_terrain.rs:445), while packs carry source ids. The store test journals a `drive 5` tombstone while the pack carries source drive 5. Fix: translate in the importer and packs, or refuse translating publications until then.
5. BLOCKING (risk 2a): charges and charge samples are not planned or superseded in the store, so a crossing imported charge sits beside the Hub's own charge. Fix: pass the charging processes into publication and apply the plan with tombstones.
6. BLOCKING (risk 1): the cost fill at geofences_and_terrain.rs:1343 uses charge_import_bound and disagrees with the efficiency bound. Fix: use seam_charge_import_bound.
7. BLOCKING src/collection/collector/projection.rs:1152: the id cursor seeding reads MAX over translated ids, so the Hub can allocate ids above 2^50, which are then deleted as stale or overwritten. Fix: bound the query to TRANSLATED_ID_BASE.
8. Non-blocking (risk 3): the ownership check relies on a digest that geofence_relabel.rs:226 and projection_helpers.rs:656 invalidate. A source rewrite or deletion can then double, keep a stale copy or leave a ghost row. Fix: base ownership on a stable signal.
9. Non-blocking: import_finalization.rs:2285 and :472, and observations_and_lifecycle.rs:1943, publish or seed without the refusal. They have no production caller, so the risk is latent. Fix: gate them or retire them.
10. Non-blocking: terrain_selection.rs:31 treats translated positions as Hub-collected because of the id boundary.
11. Non-blocking: projection_helpers.rs:285-292 falls back to the id rule with only a warning.
12. Non-blocking (item 6): the 11 tests go through the real store path and assert what their names say. Missing: replay after a translation, a Hub row that straddles a window edge, publishing between two windows, restore, charge supersession, and sync ids compared with pack ids.
Rule 1: clean; no attribution markers, nothing copied.
