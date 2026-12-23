## RESULT M02-T25
status: done
summary: Both tests were wrong and the product was right, so I fixed only the tests.
- `credential_vault_production_claims`: M02-T10 made the store's credential connection and the vault admission release when their holder drops. The test still expected a take to stay refused after release. It now checks that a take is refused while held and works again after release.
- `collection_window_operator_observation_is_supervised_for_its_whole_life`: DEC-131 and M02-T23 tolerate a miss of the network time check and close the window only on the third consecutive miss. The test expected one miss to close it. It now asserts the window stays Open after the first miss and drives three misses.
changes: src/runtime/operator/tests.rs, tests/credential_vault_production_claims.rs (commit 04dcee2)
verification:
- Before the fix, the operator test failed with "the observation was stopped by the supervision: Elapsed" on 957a30c.
- After the fix, the operator test passes (`cargo test --locked --lib runtime::operator::tests::collection_window_operator_observation_is_supervised_for_its_whole_life -- --test-threads 3`).
- `cargo test --locked --test credential_vault_production_claims` passed on the first run, with only the test file changed and uncommitted at that point. I did not rerun it on commit 04dcee2.
- The negative case is the unchanged assertion for a concurrent take or admission, which still refuses (those assertions are in the passing test).
- I did not run the repository lint, because I could not find a lint entry in `.plan/ARCHITECTURE.md`.
- `rustfmt --check` flags the import line of the integration test, which I did not touch.
risks: none
questions_for_g: none
