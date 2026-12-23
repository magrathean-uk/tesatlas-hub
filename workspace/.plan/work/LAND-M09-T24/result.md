## RESULT LAND-M09-T24
status: done
summary: Merged main into task/LAND-M09-T24-t24 as b61e1608. The `fleet_cli_tests.rs` conflict is resolved with both sides' tests kept, with no T24 code adaptation. The four gates pass, and `cargo check --locked --all-targets` and both test commands passed with non-zero test counts.
changes: src/application/main/fleet_cli_tests.rs (conflict resolution only)
verification: layout, provenance, own-code and name-policy gates pass; cargo check --locked --all-targets pass; cargo test --locked fleet_cli pass (2 lib + 5 tests); cargo test --locked --test cli_admission setup_fleet pass (4 tests). The Swift App tests were not run, as briefed.
risks: `../scripts/dev/run.sh hub` is not reachable from this worktree, because the path does not exist and the runner changes into the main checkout. I ran plain cargo with CARGO_TARGET_DIR under $CLEAN_DEV_BUILDS instead.
questions_for_g: none
