## RESULT FIX-B4
status: done
summary: R2-F1 fixed in 87650a9a. Admitting an older-ordered reply for a newer group no longer rolls vehicle metadata back. The lifecycle merges car_metadata only when the vehicle-group time is not older than the stored metadata's time (new last_car_metadata_fact_ms, falling back to last_vehicle_timestamp_ms). The round 2 current-row rule is unchanged, and the newer charge group still updates battery facts. Notes: .plan/work/FIX-B4/notes.md (Round 3).
changes: src/runtime/lifecycle/projection.rs, src/runtime/lifecycle/models.rs, src/collection/collector/projection.rs (test astra_p06_issue_older_reply_keeps_newer_vehicle_metadata)
verification: before the fix, the new test failed as intended (1 failed: firmware 2026.40.1 and name Original replaced 2026.40.2 and Renamed); on 87650a9a, one lane entry: cargo check --locked --all-targets pass; cargo test --locked --lib with the round 2 filters plus runtime::lifecycle:: pass (1527 passed, 0 failed, 9 ignored); cargo test --bin tesatlas-hub astra_p17_f07 pass (2 passed); cargo clippy --locked --all-targets -D warnings pass; gates layout, provenance, own-code and name-policy --strict all pass
risks: a reply without a vehicle_state timestamp uses its observation time for the metadata freshness check, as the existing vehicle watermark does
questions_for_g: none
