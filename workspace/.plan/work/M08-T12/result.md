## RESULT M08-T12
status: done
summary: New Hub head is 1ac8196a. Item 1 kept the second lookup and renamed it to `still_found`, so no identifier, comment, test name or error text calls it a lock check. Item 2 added the two sentences to the window docs. Item 3 put the Tesla-facing User-Agent values back to `Teslatlas-Hub/` with markers and a keep rule. Item 4 corrected the sweep table.
changes: src/platform/name_migration/keychain.rs, src/collection/window/anchor.rs, docs/operations/collection-windows.md, src/auth/credential_sign_in/exchange.rs, src/auth/credential_sign_in/exchange_tests.rs, src/auth/legacy_auth/wire.rs, src/auth/legacy_auth/wire_tests.rs, src/collection/fake_tesla.rs. Workspace repository (0333562): scripts/rename/keep.txt. Sweep table (not committed): .plan/work/M08-T12/literal-sweep.md.
verification: with RUSTUP_TOOLCHAIN=1.98.1 (cargo 1.98.1), all of the following passed.
- `cargo check --locked --tests`
- lib tests: name_migration 67, window 171, credential_sign_in 32, legacy_auth 126, geocoder 43
- `cargo clippy --locked --all-targets -- -D warnings`
- rename tool `--check`: changed=0 unknown=0
- `scripts/verify-name-policy.py --strict`
- `scripts/verify-repository-layout.py`
- Not re-run after the final commit: the lib tests other than credential_sign_in, and the layout check.
risks: The two docs sentences sit in the restore step that mentions the consumption anchor, as the nearest place the docs describe it. The `bounded_output` error kind is still PermissionDenied; only its message changed, and behaviour is otherwise as before. The `still_found` lookup and the unavailable-anchor result are kept as they were.
questions_for_g: none
