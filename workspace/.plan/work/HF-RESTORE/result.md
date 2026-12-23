## RESULT HF-RESTORE
status: done
summary: I fixed all three findings, one commit each: #187 is 20a9b8e6; <unpublished security finding>.
#187: the restore seal and the handback check now also look at the Hub's own charge samples recorded under an inherited charge.
<unpublished security finding>
<unpublished security finding>
changes: src/storage/db/collection_coverage.rs, src/storage/db/tests/collector_state.rs, <unpublished security finding>
verification: the #187 test failed with its fix reverted and passes with it; cargo check, clippy and the repository gates passed. <unpublished security finding>
risks: <unpublished security finding> These commits need the other-provider correctness review and the lead's full suite.
questions_for_g: none
### Findings
- #187 (inherited charge samples outside restored coverage): fixed, 20a9b8e6, test issue_187_restore_seal_covers_inherited_charge_samples
- <unpublished security finding>
- <unpublished security finding>
- Quick gate: green on the final commit; no Swift changes, so there are no hosted selectors for G to run
