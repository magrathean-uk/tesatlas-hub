## RESULT REV-CX-M03-T19
status: done
summary: verdict: changes-required
  reviewed: 13833e7
  Earlier findings 1 and 2 remain open; findings 3 and 4 are closed.
  Findings supplied inline because the sandbox prohibits writing findings.md or progress.md.
changes: none
verification: PASS - frozen HEAD and clean tree confirmed; git diff --check c46b9ec...13833e7; read-only inspection completed. No builds or tests run.
risks: incomplete physical-route refusal; stale client ownership after transitive seam decisions; finalisation journal guard lacks direct regression coverage
questions_for_g: none
### Findings

1. **Blocking - earlier finding 1 not closed: physical pack downloads bypass refusal.** `src/storage/db/physical_v3_admission.rs:697` hides the control head, but the snapshot-pack resolver at `:896` calls the underlying admission reader directly. The changed-set resolver at `:1231` likewise checks `public_first` without checking the seam. Withholding subsequent stages leaves the previous physical admission public. By inspection, a client holding its manifest or receipt can therefore still download source-only physical packs after the vehicle acquires the seam.

   **Smallest fix:** apply the same vehicle seam eligibility check to both physical pack resolvers, preserving vehicle-scope checks and existing behaviour for vehicles without the seam.

   **Regression:** extend `seam_repair_packs_1_4_route_refuses_while_unplanned` to fetch previously advertised snapshot and changed-set objects before and after collection. Require refusal afterwards and unchanged successful downloads for a vehicle without the seam. The existing control-route and stage-withholding tests would fail if their fixes were reverted, but neither covers this bypass.

2. **Blocking - earlier finding 2 not closed: the capture lens misses transitive losers.** `src/import/source_db/seam.rs:1033` and `:1040` retain candidates only near Hub sessions or coverage, or through prior loser links. However, the planner forms transitive overlap groups. An unchanged child outside that lens is absent from both inputs scanned at `src/import/source_db/projection_state/seam_forms.rs:173`, so its changed published form is never reconciled.

   **Concrete case:** first pack source drive B spanning minutes -15 to +5, with a position at -10. Then add coverage and Hub drive H spanning +10 to +60, and source drive A spanning 0 to +20. B overlaps A, and A overlaps H. The planner selects H because its 50-minute extent exceeds the source union’s 35 minutes. B lies beyond the lens’s one-minute margin, so its unchanged position is not retained. Publication removes B while the client position still names B. The charge/sample path has the same omission.

   This makes the author’s stated limit a correctness fault within the acceptance block. A forced successor replay can publish the delayed repair once the new loser link makes B a candidate; the production fingerprint shortcut can instead skip that replay and preserve the stale row.

   **Smallest fix:** determine the complete candidate-parent set from all source sessions and the seam plan before discarding unchanged child payloads, including transitive overlap members.

   **Regression:** use the sequence above for drives/positions and charges/samples. Assert correct parents and session removal immediately on fresh and existing clients, then no delayed changes on an unchanged replay through the fingerprint path. The existing direct-overlap remap and coverage tests would fail if their fixes were reverted, but miss this case.

Earlier finding 3 is **closed**. `src/import/source_db/importer.rs:2536` filters session tombstones using the plan’s retained IDs, for both drives and charges. The retained-drive and retained-charge regression tests compare client and store state and would fail if that filter were reverted.

Earlier finding 4 is **closed by inspection**. Staging rolls back; publication applies the seam and compares journal revisions and typed rows at `src/storage/db/import_seam_publication.rs:297`. Changed journal contents refuse publication. A changed pack plan also refuses finalisation. These operations, catalogue changes and head movement share the finalisation transaction, so refusal or a crash before commit retains the previous publication. Pack-write failures leave no published seam; sequence gaps do not expose partial history. Retained-pack checks protect committed files during error cleanup.

The pack-write failure test would fail if eager seam application returned. However, `seam_repair_packs_refused_finalisation_keeps_the_previous_session` changes coverage before capture and exits at `src/import/source_db/importer/seam_publication.rs:96`. It does not exercise the journal comparison inside finalisation. This limits the claimed evidence; I found no additional transaction fault.

The three adjusted T16 tests retain their exact row, parity, tombstone and ownership assertions. Partitioning live spans replaces the former planning-time boundary, and the sync test additionally asserts that planning publishes nothing. The stage-directory correction retains the requirement that no stage files remain.

The `live_sync.rs` diff extracts the existing mutation-to-delta body into a connection-taking function. Entity handling, ordering, coalescing and payload loading remain equivalent. Charges and samples share the repaired publication, digest and tombstone mechanisms, including finding 2’s remaining defect.

The migration tombstones are harmless for delta-v2 and 1.3/schema-2.1 mirrors when the named row is absent. Snapshot-only consumers do not apply those deltas. Clients using 1.3/schema-2.2 or 1.4 receive refusal rather than these tombstones; 1.5 remains unsupported. Thus “clients ignore these” is accurate only for consumers that receive the typed deltas.

Rule 1: no suspicious copying, adaptation or foreign attribution markers found in the scoped changes. TeslaMate source was not opened.
