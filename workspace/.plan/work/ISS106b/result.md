## RESULT ISS106b
status: done
summary: Clippy clean and design_later_106_b_ 7/7 at 89c000d1; the code was right in both cases, so all fixes are in the test.
Schema-2.0: the store only writes 2.1 bases, so the fixture now writes the catalogue rows of a store upgraded from a 2.0 Hub directly.
33 vs 44: a delta car row carries its settings, so the rename replaces the earlier patch; the expectation was fixed and the test now checks 44, then 55.
Clippy: the test now reads the candidate's vehicle_id and binding; removed a redundant into_iter. Reasons in .plan/work/ISS106b/notes.md (Round 2).
changes: src/storage/db/tests/lineage_rebase_fold.rs
verification: lane ISS106b-check-3: cargo check --locked --all-targets pass; design_later_106_b_ 7/7 pass; live_delta_ 5, kept_archive 23, design_later_60_ 12, every_reachable_error_display 27 pass; clippy --all-targets -D warnings pass; design_later_106_a_ 4/5 (known failure, fix not in base); layout, provenance, own-code, name-policy gates pass
risks: none
questions_for_g: none
