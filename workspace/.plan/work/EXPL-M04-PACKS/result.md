## RESULT EXPL-M04-PACKS
status: done
summary: updates_delivery.rs is mostly guarded, with three small unguarded exits after the pack write. The terrain writer has the orphan shape (random ids, no cleanup) but no production caller. No other production pack writer was found outside src/collection and the importer.
changes: none (notes in .plan/work/EXPL-M04-PACKS/notes.md)
verification: rg and sed reads only, 9 commands, no builds
risks: Orphans are reclaimed only by the manual CLI repair (src/application/main/dispatch.rs:1421); store open sweeps staging only (src/storage/db/store_opening.rs:102).
questions_for_g: none
### Findings
Verdict: write_full_snapshot_2_2 (updates_delivery): orphan possible but narrow. write_full_snapshot_with_states_and_updates (terrain): orphan shape present, but dead code in production.
1. updates_delivery.rs (write at :1336-1338, inside write_verified_production_pack)
- Callers: importer.rs:764 (post-commit publish) and importer.rs:1283 (initial prepare), both under the publication gate. The unguarded write_updates_schema_22_pack (:622) is only called from the deliver_pinned fixture (:1936), outside the store.
- Cleanup exists: discard_unpublished_production_pack (:1382) calls remove_unretained_pack, and only for a newly linked pack (compression.rs:164, manifest.rs:198). It covers reopen failure (:1354), the sign-manifest and sign-noop failures and the noop serialisation (:1546-1569), a publish failure (:1866), the superseded current pack (:1826), and the importer's finalisation failure (importer.rs:1361).
- Leaks, all on `?` after a successful write:
  - :1851-1861: sign manifest, sign noop and noop serialisation, on the new-snapshot path.
  - :1772-1782: the same signing steps on the successor path, plus the stored-noop and validate_schema_22_pair `?`.
  - :1568: production_publication_report in prepare.
- These need a signing, serde or catalogue-read error. I judged them unlikely in practice (inferred, not exercised).
- Retry reuse: only the successor path reuses an id. It rebuilds from the current manifest's pack_id and snapshot_id (:1759-1763). If the digest is unchanged the file is ReusedExisting and is never removed (manifest.rs:198), so that leak is harmless. The new-snapshot paths use random pack_id and snapshot_id (:1520-1521, :1826-1829). The digest embeds them (writer.rs:261-262), so a retry writes a different file and the first one stays orphaned.
- Smallest fix: in the new-snapshot path (:1851-1861) and the prepare path (:1568), wrap those `?` calls with discard_unpublished_production_pack, as the arms at :1546-1569 already do. Optionally do the same at :1772-1782 for a Created file.
2. geofences_and_terrain.rs:1028 (publish_terrain_revision_guarded, :949)
- Callers: none. rg finds only the definition and the wrapper at :930/:936, in src and tests. The :1002 comment about the collector is stale. It runs under the publication gate (inferred from that comment).
- After the write (:1028-1034): signing `?` (:1035-1041), the refused("terrain-publish-finalize") check (:1042) and finalize_import_snapshot_with_binding (:1046). No removal on any of them.
- Retry: random ids (:1012-1013) mean a different digest each time, so the orphan is not reused.
- Smallest fix: on those three exits call remove_unretained_pack(gate, built.metadata.sha256, &built.path) when may_remove_unpublished_file(), skipping an ambiguous catalogue commit as importer.rs:1361 does. The gate is not passed in, so either add a gate parameter or take it as the function's caller does.
3. Other writers
- importer.rs and fragments.rs:899 are the importer's own staged publication, excluded by the brief.
- TransportPackWriter (api/transport.rs:107) has only test callers.
- physical_v3_admission.rs:78,192 already removes.
Unknown: whether any live path reaches publish_terrain_revision. `rg publish_terrain_revision .` would show a new caller.
