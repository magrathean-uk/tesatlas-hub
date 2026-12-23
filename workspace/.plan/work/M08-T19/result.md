## RESULT M08-T19
status: done
summary: Merged main 7a6e17b5 as a true merge (de141bb9). The R1 test fixes are in commit 181c7d0a, which is the final commit.
Point 1: the comparison and context-copy assertions now count every pack authentication in their phase: the decode, the reader check and all three file digests. A test-only end marker now closes the context-copy phase. Each pack must be checked exactly once, by its decode.
Point 2: the damaged-pack test now shows the refusal comes from the first state lookup. The first hash of that pack is the one that fails, it is the last event, and no emission, comparison or pack read comes before it. The test no longer depends on whether the damaged bytes decompress.
Scratch runs (all removed afterwards; without them the targeted tests pass):
- Scratch A, a reader check before the decode in the shared reader: the comparison assertion fails (test file line 1860).
- Scratch B, a reader check in the context copy only: the context assertion fails (line 1880, "pack-reader" where "pack-decode" was expected).
- Scratch C, the first lookup without file digests: the damaged-pack test fails (line 2263). It recorded only one failed check, so the old assertions would have passed, as the reviewer said.
changes: src/import/source_db/importer/seam_physical_route_handback_tests.rs, src/import/source_db/physical_delta_pack.rs (test-only context-copy-end marker), src/sync/hub_pack/physical_row_scan.rs (comment listing the marker)
verification: day lane at 181c7d0a: `cargo test --locked --lib -- handback physical_ seam stage:: prepared_map` pass (276 passed, 0 failed, 5 ignored); `cargo clippy --locked --all-targets -- -D warnings` pass; layout, provenance, own-code and name-policy --strict gates all pass. Scratch run log: /Volumes/4TB/dev/jobs/teslatlas-service/m08-t19-r1-scratch/log.txt
risks: none
questions_for_g: none
