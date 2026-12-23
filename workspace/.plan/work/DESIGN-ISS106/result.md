## RESULT DESIGN-ISS106
status: done
summary: The design is written at ../.plan/work/DESIGN-ISS106/design.md (110 lines). Recovery folds the served compatibility (V2) lineage into a new base. That lineage is the same before and after the takeover, so it is the single row source. It does not use the kept capture or the frozen 2.2 base, which hold physical rows that have no V2 projection. It does not use the read model either, because that has no imported positions or charges.
The fold runs on the hand-back thread while it holds the publication gate. Live streams keep draining because the collector waits for the gate asynchronously. The recovery consumes no pending mutations; the existing delta path publishes them afterwards as delta 1.
Tasks: ISS106a (Sonnet), ISS106b (Opus), ISS106c (Opus). None is Tier A, and none has to wait for STORAGE-T3c, T3a or T3b.
changes: ../.plan/work/DESIGN-ISS106/design.md (new); progress.md in the hub .plan/work/DESIGN-ISS106 folder. No code changed.
verification: none. Read-only source reading at 4173bbbd and the T3a/T3b branches; no build or test was run.
risks: Today a capacity refusal ends the collector run: the V2 branch returns Err at owner_supervision.rs:1931-1938 and the loop passes it up with `??` at :993-1001. ISS106a must prove the run keeps going.
Folding up to 512 packs on the hand-back thread needs a stop flag between packs so the thread can still be joined within the shutdown budget (issue #38).
Clients holding the old V2 lineage must fetch the new base in full, exactly as after today's import-base replacement. The old lineage is kept for 24 hours as a checkpoint.
questions_for_g: none
### Findings
- Swap: a single IMMEDIATE transaction. It checks the expected head and binding, retires the old lineage into the existing expiring checkpoint (the import variant, minus its live-span refusal), publishes the new manifest, and re-keys the import projection state and the fingerprint (these cascade from sync_bases). It also makes the export outbox row due now and clears the rebase request.
- The unplanned-seam refusal (import_seam_ahead.rs:833) is unchanged; the rebase never goes through the import base publication. The new capacity refusal is `LineageRebaseOversized`, and the outbox records `lineage_capacity_exhausted`.
- A rebase request is recorded once the compaction trigger is reached with no plan (504 packs), so recovery normally finishes inside the last 8 slots, before any refusal.
- Crash safety: the lineage is either the old one or the new one, complete, at every point. Scratch files and unreferenced candidate packs are cleaned up by the existing sweeps.
